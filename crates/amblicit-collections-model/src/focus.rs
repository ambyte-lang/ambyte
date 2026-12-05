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
/// name the same observation, [`PayloadFocus::observation`]. A replace is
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

    /// The observation that the get and put laws name: the focused slot.
    #[must_use]
    pub fn observation(&self) -> Support {
        Support::Slot(self.place.clone())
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
