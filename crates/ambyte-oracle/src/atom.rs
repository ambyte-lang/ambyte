//! This module owns typed atom addresses: the structured identity of one stored `Bytes` atom.
//!
//! An address is three 32-byte identities (warp, node, atom type). It is never a rendered string, so no
//! spelling of one address can collide with another. Two addresses are equal when all three parts are equal.
//! They order by warp, then node, then type, each compared as unsigned bytes; the observation uses that order
//! for its read dependencies.

/// The identity of a warp: the graph instance a node lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpId(pub [u8; 32]);

/// The identity of a node within its warp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub [u8; 32]);

/// The identity of an atom type: what the bytes stored at a node are declared to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AtomTypeId(pub [u8; 32]);

/// A typed address: which node, in which warp, read as which atom type.
///
/// The derived order is the canonical one: warp, then node, then type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypedAddress {
    /// The warp.
    pub warp: WarpId,
    /// The node within the warp.
    pub node: NodeId,
    /// The atom type the read asks for.
    pub ty: AtomTypeId,
}
