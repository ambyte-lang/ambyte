//! This module owns the typed-atom side of the in-memory adapters: the atoms a `MemoryBasis` snapshot stores
//! and how the host model treats an atom dependency.
//!
//! The host model's conflict keys name slots only. It does not model settlement of typed-atom plans: an
//! atom dependency is reported under a text no slot key covers, so a proposal that has one is refused as
//! outside its keys instead of being settled unchecked.

use std::collections::BTreeMap;

use super::MemoryBasis;
use crate::atom::{AtomTypeId, NodeId, TypedAddress, WarpId};
use crate::observation::ReadDep;
use crate::ports::AtomRead;

/// The atoms of one snapshot: at most one per node of a warp, with its type.
pub(super) type Stored = BTreeMap<(WarpId, NodeId), (AtomTypeId, Vec<u8>)>;

impl MemoryBasis {
    /// This snapshot with these typed atoms, one per node: the address's type and the payload.
    #[must_use]
    pub fn with_atoms(mut self, atoms: impl IntoIterator<Item = (TypedAddress, Vec<u8>)>) -> Self {
        self.atoms = atoms
            .into_iter()
            .map(|(a, payload)| ((a.warp, a.node), (a.ty, payload)))
            .collect();
        self
    }

    /// Answer one bounded typed atom read. The length is compared before any copy, so a payload longer than
    /// the bound is never materialised.
    pub(super) fn atom(&self, address: &TypedAddress, max_bytes: u64) -> AtomRead {
        match self.atoms.get(&(address.warp, address.node)) {
            None => AtomRead::Absent,
            Some((ty, _)) if *ty != address.ty => AtomRead::OtherType,
            Some((_, payload)) if u64::try_from(payload.len()).is_ok_and(|n| n <= max_bytes) => {
                AtomRead::Payload(payload.clone())
            }
            Some(_) => AtomRead::Exceeds,
        }
    }
}

/// The text the host's key check uses for a read dependency: the slot, or for an atom dependency its debug
/// form, which has no `/` and equals no slot key.
pub(super) fn key_text(dep: &ReadDep) -> String {
    dep.slot().map_or_else(|| format!("{dep:?}"), str::to_owned)
}
