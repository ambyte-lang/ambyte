//! Structural checks and whole-proposal invariants in canonical identity order.
use super::{
    encode_canonical_cbor, Action, Aggregate, BTreeMap, Builder, CanonicalValue, Collection,
    Contract, Extent, Place, Request, Result, Snapshot, Subject, TypedValue, F, K, MAX_ENTRIES,
    MAX_FIELD, MAX_KEY, MAX_MEMBERS, MAX_OWNER, MAX_PAYLOAD,
};
use crate::collections_artifact::order::{collection_key, place_key};

impl Snapshot {
    pub(super) fn extent(&self, collection: &Collection) -> Option<&Extent> {
        self.extents.iter().find(|e| &e.collection == collection)
    }

    pub(super) fn lookup(&self, p: &Place) -> Option<&Vec<u8>> {
        let CanonicalValue::Bytes(key) = &p.key.value else {
            return None;
        };
        self.extent(&p.collection)?
            .entries
            .iter()
            .find(|entry| entry.key == *key)
            .map(|e| &e.value)
    }
}

fn valid_key(k: &TypedValue, c: &Contract) -> bool {
    k.ty == c.ty("Key") && matches!(&k.value,CanonicalValue::Bytes(bytes) if bytes.len()<=MAX_KEY)
}

impl Builder<'_> {
    pub(super) fn target<'r>(&self, r: &'r Request) -> Result<&'r Place> {
        match r {
            Request::Get(p) | Request::Remove(p) | Request::Add(p, _) | Request::Replace(p, _) => {
                Ok(p)
            }
            Request::Group(_) => Err(self.invalid(K::SourceLaw)),
        }
    }

    fn check_depth(&self, col: &Collection) -> Result<()> {
        if col.owner.len() > MAX_OWNER || col.owner.len() as u64 > self.binding.limits.owner_depth {
            return Err(self.bound());
        }
        Ok(())
    }

    fn check_identity(&self, col: &Collection, c: &Contract) -> Result<()> {
        let field = |s: &str| !s.is_empty() && s.len() <= MAX_FIELD;
        if col.namespace != c.namespace
            || col.root != self.binding.basis.root
            || !field(&col.field)
            || col
                .owner
                .iter()
                .any(|o| !field(&o.field) || !valid_key(&o.key, c))
        {
            return Err(self.invalid(K::InputMismatch));
        }
        Ok(())
    }

    fn check_snapshot(&self, c: &Contract) -> Result<()> {
        let w = self.snapshot;
        if w.extents.len() > MAX_MEMBERS {
            return Err(self.bound());
        }
        let mut total = 0;
        // Extents have no authored order. Finish each class of refusal
        // across the snapshot before testing the next one.
        for e in &w.extents {
            self.check_depth(&e.collection)?;
            if e.entries.len() > MAX_ENTRIES || e.capacity > MAX_ENTRIES as u64 {
                return Err(self.bound());
            }
            total += e.entries.len();
            if total > MAX_MEMBERS {
                return Err(self.bound());
            }
        }
        for e in &w.extents {
            self.check_identity(&e.collection, c)?;
        }
        for (i, e) in w.extents.iter().enumerate() {
            if e.entries.len() as u64 > e.capacity
                || w.extents[..i]
                    .iter()
                    .any(|other| other.collection == e.collection)
                || e.entries
                    .iter()
                    .any(|entry| entry.key.len() > MAX_KEY || entry.value.len() > MAX_PAYLOAD)
                || e.entries.windows(2).any(|pair| {
                    let (a, b) = (&pair[0].key, &pair[1].key);
                    (a.len(), a) >= (b.len(), b)
                })
                || (!e.entries.is_empty()
                    && e.collection
                        .owner_place()
                        .is_some_and(|p| w.lookup(&p).is_none()))
            {
                return Err(self.invalid(K::InvalidTraversalEvidence));
            }
        }
        Ok(())
    }

    pub(super) fn preflight(&self, requests: &[Action], c: &Contract) -> Result<()> {
        let b = &self.binding.basis;
        if b != &self.snapshot.basis {
            return Err(self.invalid(K::BasisMismatch));
        }
        if b.snapshot.is_empty()
            || b.root.world.is_empty()
            || b.root.root.is_empty()
            || b.root.target_profile.id.is_empty()
            || b.evidence.ty.id.is_empty()
            || !matches!(&b.evidence.value,CanonicalValue::Bytes(anchor) if anchor.len()==32)
            || encode_canonical_cbor(self.binding.input).is_err()
        {
            return Err(self.invalid(K::InputMismatch));
        }
        self.check_snapshot(c)?;
        for action in requests {
            let collection = match action {
                Action::Iter(col) => col.as_ref(),
                Action::Point(r) => {
                    let p = self.target(r)?;
                    if !valid_key(&p.key, c) {
                        return Err(self.invalid(K::InputMismatch));
                    }
                    if let Request::Add(_, v) | Request::Replace(_, v) = r.as_ref() {
                        if !matches!(&v.value,CanonicalValue::Bytes(bytes) if bytes.len()<=MAX_PAYLOAD)
                        {
                            return Err(self.invalid(K::InputMismatch));
                        }
                    }
                    &p.collection
                }
            };
            self.check_depth(collection)?;
            self.check_identity(collection, c)?;
        }
        Ok(())
    }

    pub(super) fn normalize(&mut self, actions: &[Action]) -> Result<Vec<Request>> {
        let mut sorted = Vec::new();
        for action in actions {
            if let Action::Point(point) = action {
                let r = point.as_ref();
                if matches!(r, Request::Get(_)) {
                    continue;
                }
                self.charge()?;
                let p = self.target(r)?;
                sorted.push((place_key(p).map_err(|_| self.invalid(K::InputMismatch))?, r));
            }
        }
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some(pair) = sorted.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            let place = self.target(pair[0].1)?;
            return Err(self.failure(F::DuplicateMutation, Subject::Place(place.clone())));
        }
        Ok(sorted.into_iter().map(|(_, r)| r.clone()).collect())
    }

    fn domain(&self, r: &Request, p: &Place) -> Result<()> {
        let present = self.snapshot.lookup(p).is_some();
        let refusal = match r {
            Request::Add(..) if present => F::AlreadyPresent,
            Request::Remove(_) | Request::Replace(..) if !present => F::NotFound,
            Request::Remove(_)
                if self.snapshot.extents.iter().any(|e| {
                    !e.entries.is_empty() && e.collection.owner_place().as_ref() == Some(p)
                }) =>
            {
                F::NotEmpty
            }
            _ => return Ok(()),
        };
        Err(self.failure(refusal, Subject::Place(p.clone())))
    }

    pub(super) fn aggregate(&self, mutations: &[Request]) -> Result<Vec<Aggregate>> {
        let mut counts = BTreeMap::new();
        let mut total = self
            .snapshot
            .extents
            .iter()
            .map(|e| e.entries.len())
            .sum::<usize>();
        for r in mutations {
            let p = self.target(r)?;
            self.domain(r, p)?;
            if matches!(r, Request::Replace(..)) {
                continue;
            }
            let key = collection_key(&p.collection).map_err(|_| self.invalid(K::InputMismatch))?;
            let extent = self
                .snapshot
                .extent(&p.collection)
                .ok_or_else(|| self.invalid(K::InputMismatch))?;
            let before = extent.entries.len() as u64;
            let count = counts.entry(key).or_insert_with(|| Aggregate {
                collection: p.collection.clone(),
                before,
                added: 0,
                removed: 0,
                after: before,
                capacity: extent.capacity,
            });
            if matches!(r, Request::Add(..)) {
                count.added += 1;
                count.after += 1;
                total += 1;
            } else {
                count.removed += 1;
                count.after -= 1;
                total -= 1;
            }
        }
        if total > MAX_MEMBERS {
            return Err(self.bound());
        }
        for r in mutations {
            if let Request::Add(p, _) = r {
                if let Some(owner) = p.collection.owner_place() {
                    if mutations
                        .iter()
                        .any(|m| matches!(m,Request::Remove(q) if q==&owner))
                    {
                        return Err(self.failure(F::OwnerSurvival, Subject::Place(p.clone())));
                    }
                }
            }
        }
        if let Some(count) = counts.values().find(|v| v.after > v.capacity) {
            return Err(self.failure(F::Capacity, Subject::Collection(count.collection.clone())));
        }
        Ok(counts.into_values().collect())
    }
}
