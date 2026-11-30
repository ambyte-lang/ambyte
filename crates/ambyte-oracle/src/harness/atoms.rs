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

/// What one node of a snapshot holds: a typed atom, or an attachment that is not an atom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Attachment {
    /// A typed atom: its type and payload.
    Atom(AtomTypeId, Vec<u8>),
    /// An attachment that is not an atom. Its content is not modelled.
    NotAtom,
}

/// The attachments of one snapshot: at most one per node of a warp.
pub(super) type Stored = BTreeMap<(WarpId, NodeId), Attachment>;

impl MemoryBasis {
    /// This snapshot with these typed atoms, one per node: the address's type and the payload.
    #[must_use]
    pub fn with_atoms(mut self, atoms: impl IntoIterator<Item = (TypedAddress, Vec<u8>)>) -> Self {
        self.atoms = atoms
            .into_iter()
            .map(|(a, payload)| ((a.warp, a.node), Attachment::Atom(a.ty, payload)))
            .collect();
        self
    }

    /// This snapshot with an attachment that is not an atom at each of these nodes, replacing what they
    /// held.
    #[must_use]
    pub fn with_non_atom_attachments(
        mut self,
        nodes: impl IntoIterator<Item = (WarpId, NodeId)>,
    ) -> Self {
        self.atoms
            .extend(nodes.into_iter().map(|node| (node, Attachment::NotAtom)));
        self
    }

    /// Answer one bounded typed atom read, checking in order: missing, not an atom, wrong type, too large.
    /// The length is compared before any copy, so a payload longer than the bound is never materialised.
    pub(super) fn atom(&self, address: &TypedAddress, max_bytes: u64) -> AtomRead {
        match self.atoms.get(&(address.warp, address.node)) {
            None => AtomRead::Absent,
            Some(Attachment::NotAtom) => AtomRead::NotAtom,
            Some(Attachment::Atom(ty, _)) if *ty != address.ty => AtomRead::OtherType,
            Some(Attachment::Atom(_, payload))
                if u64::try_from(payload.len()).is_ok_and(|n| n <= max_bytes) =>
            {
                AtomRead::Payload(payload.clone())
            }
            Some(Attachment::Atom(..)) => AtomRead::Exceeds,
        }
    }
}

/// The text the host reports for a read dependency: the slot, or for an atom dependency its debug form. The
/// key checks refuse an atom dependency by its variant, never by comparing this text with a key.
pub(super) fn key_text(dep: &ReadDep) -> String {
    dep.slot().map_or_else(|| format!("{dep:?}"), str::to_owned)
}
