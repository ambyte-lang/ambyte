//! A payload focus description is inert: building or copying it observes
//! nothing and grants nothing; only `prepare` and `admit` act (#292).
//!
//! Expectations come from the contract's payload focus section
//! (`docs/design/collections-reference-v1.md`), not from a run of the model.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use amblicit_collections_model::{
    prepare, Action, FailureKind, Limits, Payload, PayloadFocus, Place, Reading, Support, World,
};

fn world_with(place: &Place, payload: Payload) -> World {
    World::new(4, [(place.clone(), payload)]).unwrap()
}

/// The description holds no world, snapshot or lifetime: it is plain data.
fn assert_plain_data<T: Clone + Send + Sync + 'static>() {}

#[test]
fn building_and_copying_a_description_observes_and_grants_nothing() {
    assert_plain_data::<PayloadFocus>();
    let place = Place::root(0, 3);
    let world = world_with(&place, Payload(5));
    let before = world.snapshot();

    let focus = PayloadFocus::new(place.clone());
    let copy = focus.clone();
    let _get = copy.get();
    let _replace = copy.replace(Payload(9));

    assert_eq!(focus, copy);
    assert_eq!(focus.place(), &place);
    assert_eq!(world.snapshot(), before, "describing changed no state");
}

#[test]
fn a_description_is_not_bound_to_the_world_it_was_built_beside() {
    let place = Place::root(0, 3);
    let first = world_with(&place, Payload(5));
    let second = world_with(&place, Payload(6));
    let focus = PayloadFocus::new(place);
    let _ = first.snapshot();

    let reading = prepare(&second.snapshot(), &[focus.get()], Limits::default()).unwrap();
    assert_eq!(reading.readings(), &[Reading::Get(Some(Payload(6)))]);
}

#[test]
fn get_records_exactly_the_named_observation_and_no_other_read() {
    let place = Place::root(0, 3);
    let world = world_with(&place, Payload(5));
    let focus = PayloadFocus::new(place.clone());

    let candidate = prepare(&world.snapshot(), &[focus.get()], Limits::default()).unwrap();

    assert_eq!(focus.observations(), vec![Support::Slot(place.clone())]);
    let facts: Vec<Support> = candidate.support().keys().cloned().collect();
    assert_eq!(facts, focus.observations());
    // Request visit, slot observation and copied payload (contract, "Reference
    // work units"): exactly the cost of the plain request, so the description
    // adds no work.
    assert_eq!(candidate.work_used(), 3);
    let plain = prepare(&world.snapshot(), &[Action::Get(place)], Limits::default()).unwrap();
    assert_eq!(candidate.work_used(), plain.work_used());
}

#[test]
fn replace_names_the_same_observation_as_get() {
    let place = Place::root(0, 3);
    let world = world_with(&place, Payload(5));
    let focus = PayloadFocus::new(place);

    let candidate = prepare(
        &world.snapshot(),
        &[focus.replace(Payload(7))],
        Limits::default(),
    )
    .unwrap();

    let facts: Vec<Support> = candidate.support().keys().cloned().collect();
    assert_eq!(facts, focus.observations());
}

#[test]
fn a_nested_replace_records_exactly_the_named_observations() {
    let owner = Place::root(0, 1);
    let place = owner.child(0, 2).unwrap();
    let world = World::new(
        4,
        [(owner.clone(), Payload(1)), (place.clone(), Payload(5))],
    )
    .unwrap();
    let focus = PayloadFocus::new(place.clone());

    let candidate = prepare(
        &world.snapshot(),
        &[focus.replace(Payload(7))],
        Limits::default(),
    )
    .unwrap();

    let facts: Vec<Support> = candidate.support().keys().cloned().collect();
    assert_eq!(facts, vec![Support::Slot(place), Support::Owner(owner)]);
    assert_eq!(facts, focus.observations());
}

#[test]
fn put_then_get_reads_the_put_value_in_the_next_snapshot_only() {
    let place = Place::root(0, 3);
    let mut world = world_with(&place, Payload(5));
    let focus = PayloadFocus::new(place);

    let candidate = prepare(
        &world.snapshot(),
        &[focus.replace(Payload(7)), focus.get()],
        Limits::default(),
    )
    .unwrap();
    // Within one operation the read sees the basis, not the buffered write.
    assert_eq!(candidate.readings(), &[Reading::Get(Some(Payload(5)))]);
    world.admit(candidate).unwrap();

    let next = prepare(&world.snapshot(), &[focus.get()], Limits::default()).unwrap();
    assert_eq!(next.readings(), &[Reading::Get(Some(Payload(7)))]);
}

#[test]
fn a_same_value_put_is_still_a_write() {
    let place = Place::root(0, 3);
    let mut world = world_with(&place, Payload(5));
    let focus = PayloadFocus::new(place);

    // A reading taken before the write.
    let stale = prepare(&world.snapshot(), &[focus.get()], Limits::default()).unwrap();

    // get-put: writing back the value just read is not elided.
    let put = prepare(
        &world.snapshot(),
        &[focus.replace(Payload(5))],
        Limits::default(),
    )
    .unwrap();
    let receipt = world.admit(put).unwrap();
    assert!(receipt.work_used > 0);
    assert_eq!(
        world.snapshot().entries().get(focus.place()),
        Some(&Payload(5))
    );

    // Payload equality holds, but the write's evidence makes the old reading stale.
    let failure = world.admit(stale).unwrap_err();
    assert_eq!(failure.kind, FailureKind::Conflict);
}

#[test]
fn two_puts_through_one_description_are_two_exclusive_mutations() {
    let place = Place::root(0, 3);
    let world = world_with(&place, Payload(5));
    let focus = PayloadFocus::new(place);

    let failure = prepare(
        &world.snapshot(),
        &[focus.replace(Payload(5)), focus.clone().replace(Payload(5))],
        Limits::default(),
    )
    .unwrap_err();
    assert_eq!(failure.kind, FailureKind::DuplicateMutation);
}

#[test]
fn a_nested_focus_names_its_owner_and_slot_observations() {
    // Root context is part of the observation: a nested get also observes
    // its owner's liveness, and the description names both facts.
    let owner = Place::root(0, 1);
    let place = owner.child(0, 2).unwrap();
    let world = World::new(
        4,
        [(owner.clone(), Payload(1)), (place.clone(), Payload(5))],
    )
    .unwrap();
    let focus = PayloadFocus::new(place.clone());

    let candidate = prepare(&world.snapshot(), &[focus.get()], Limits::default()).unwrap();

    let expected = vec![Support::Slot(place), Support::Owner(owner)];
    assert_eq!(focus.observations(), expected);
    let facts: Vec<Support> = candidate.support().keys().cloned().collect();
    assert_eq!(facts, expected);
}
