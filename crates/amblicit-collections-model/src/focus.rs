//! An inert description of one member's payload (#292).

use crate::{Action, Payload, Place, Support};

/// Names one member's payload and the operations permitted on it.
///
/// A description is plain data. Building, copying or comparing it performs no
/// read, proposes no change and carries no world origin, so it grants no
/// authority. Only [`crate::prepare`] interprets its requests against a
/// snapshot, and only [`crate::World::admit`] applies them.
///
/// Its `get` and `replace` are the model's existing [`Action::Get`] and
/// [`Action::Replace`]; the description adds no observation or work. Both
/// name the same observations, [`PayloadFocus::observations`]. A replace is
/// always a write, even when it stores the value already present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayloadFocus {
    place: Place,
}

impl PayloadFocus {
    /// Describe the payload of the member at `place`.
    #[must_use]
    pub const fn new(place: Place) -> Self {
        Self { place }
    }

    /// The focused member's place.
    #[must_use]
    pub const fn place(&self) -> &Place {
        &self.place
    }

    /// The observations the get and put laws name, in support order: the
    /// focused slot, then, for a nested place, its owner's liveness. The
    /// owner fact keeps the focus's root context in the observation.
    #[must_use]
    pub fn observations(&self) -> Vec<Support> {
        let mut facts = vec![Support::Slot(self.place.clone())];
        if let Some(owner) = self.place.collection.owner_place() {
            facts.push(Support::Owner(owner));
        }
        facts
    }

    /// The request that reads the focused payload from the basis snapshot.
    #[must_use]
    pub fn get(&self) -> Action {
        Action::Get(self.place.clone())
    }

    /// The request that writes `payload` to the focused member.
    #[must_use]
    pub fn replace(&self, payload: Payload) -> Action {
        Action::Replace(self.place.clone(), payload)
    }
}
