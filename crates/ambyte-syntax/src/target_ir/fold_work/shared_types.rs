//! Shared type definitions in the Core work meter (#565): one analysis sizes
//! each definition once, while every occurrence still counts.
//!
//! Oracles: `declared` and `bounded`, the traversals that walk a definition
//! again at every reference, plus sizes computed by hand from the cell and
//! byte formula in `docs/topics/core-cost-schedules/README.md`.
use super::reachable::Reach;
use super::{intent_work, Meter, Value, MAX_CORE_TYPE_DEPTH, SHARED_READS_CAPABILITY};
use crate::core_ir::resolved_core_type;
use crate::{CoreBlock, CoreBudget, CoreExpr, CoreIntent, CoreModule, CoreType, CoreValue};
use std::cell::Cell;
use std::collections::BTreeMap;

thread_local! {
    static COMPUTATIONS: Cell<usize> = const { Cell::new(0) };
    static EDGES: Cell<usize> = const { Cell::new(0) };
}

/// Count one size worked out from its definition.
pub(super) fn computation() {
    COMPUTATIONS.with(|count| count.set(count.get() + 1));
}

/// Count one child reference followed.
pub(super) fn edge() {
    EDGES.with(|count| count.set(count.get() + 1));
}

/// The (size computations, edge visits) since the last call.
fn take_work() -> (usize, usize) {
    (
        COMPUTATIONS.with(|count| count.replace(0)),
        EDGES.with(|count| count.replace(0)),
    )
}

/// A size as (cells, bytes).
type Size = (u64, u64);

const CELL: Size = (1, 64);

fn plus(left: Size, right: Size) -> Option<Size> {
    Some((left.0.checked_add(right.0)?, left.1.checked_add(right.1)?))
}

fn keyed(key: &str, value: Size) -> Option<Size> {
    plus(value, (1, 64 + u64::try_from(key.len()).ok()?))
}

fn items(item: Size, count: u64) -> Option<Size> {
    plus(
        CELL,
        (item.0.checked_mul(count)?, item.1.checked_mul(count)?),
    )
}

/// The uncached declared size: no result is reused, so a definition reached
/// twice is walked twice, each time at its own depth.
fn declared(core: &CoreModule, name: &str, depth: usize) -> Option<Size> {
    if depth > MAX_CORE_TYPE_DEPTH {
        return None;
    }
    let child = |ty: &str| declared(core, ty, depth + 1);
    match resolved_core_type(core, name)? {
        CoreType::Bool | CoreType::Unit | CoreType::Int { .. } => Some(CELL),
        CoreType::Bytes { max, .. } => plus(CELL, (0, max)),
        CoreType::String { max, .. } => plus(CELL, (0, max.checked_mul(4)?)),
        CoreType::Nominal { representation, .. } => child(&representation),
        CoreType::Record { fields } => fields.iter().try_fold(CELL, |total, (key, ty)| {
            plus(total, keyed(key, child(ty)?)?)
        }),
        CoreType::List { item, max } => items(child(&item)?, max),
        CoreType::Variant { cases } => {
            let mut payload = CELL;
            let mut label = 0;
            for (case, ty) in &cases {
                label = label.max(u64::try_from(case.len()).ok()?);
                if let Some(ty) = ty {
                    let ty = child(ty)?;
                    payload = (payload.0.max(ty.0), payload.1.max(ty.1));
                }
            }
            let name = u64::try_from(name.len()).ok()?;
            plus(payload, (6, 399 + name + label))
        }
        CoreType::Option { item } => plus(CELL, child(&item)?),
        CoreType::Map { .. }
        | CoreType::CapabilityRef { .. }
        | CoreType::ExternalActionRequest { .. } => None,
    }
}

/// The uncached size under proven list bounds.
fn bounded(core: &CoreModule, name: &str, reach: &Reach, depth: usize) -> Option<Size> {
    if depth > MAX_CORE_TYPE_DEPTH {
        return None;
    }
    match resolved_core_type(core, name)? {
        CoreType::List { item, max } => {
            let count = reach.get(&Vec::new()).map_or(max, |bound| max.min(*bound));
            items(declared(core, &item, depth + 1)?, count)
        }
        CoreType::Record { fields } => fields.iter().try_fold(CELL, |total, (key, ty)| {
            let inner = reach
                .iter()
                .filter(|(path, _)| path.first() == Some(key))
                .map(|(path, bound)| (path[1..].to_vec(), *bound))
                .collect();
            plus(total, keyed(key, bounded(core, ty, &inner, depth + 1)?)?)
        }),
        CoreType::Nominal { representation, .. } => {
            bounded(core, &representation, reach, depth + 1)
        }
        _ => declared(core, name, depth),
    }
}

fn size(value: Option<Value>) -> Option<Size> {
    value.map(|value| (value.cells, value.bytes))
}

fn meter(core: &CoreModule) -> Meter<'_> {
    Meter::new(core, &[], &[])
}

/// The declared size of `name`, required to equal the uncached traversal, and
/// to equal the bounded size when nothing is proven.
fn agreed(core: &CoreModule, name: &str) -> Option<Size> {
    let expected = declared(core, name, 0);
    let meter = meter(core);
    assert_eq!(size(meter.value_type(name, 0)), expected, "{name}");
    // The second reading comes from what the first one kept.
    assert_eq!(size(meter.value_type(name, 0)), expected, "{name}");
    assert_eq!(size(meter.sized_type(name, &Reach::new(), 0)), expected);
    expected
}

fn proven(bounds: &[(&[&str], u64)]) -> Reach {
    bounds
        .iter()
        .map(|(path, bound)| (path.iter().map(|&field| field.to_owned()).collect(), *bound))
        .collect()
}

fn record(fields: &[(&str, &str)]) -> CoreType {
    CoreType::Record {
        fields: fields
            .iter()
            .map(|(name, ty)| ((*name).to_owned(), (*ty).to_owned()))
            .collect(),
    }
}

fn variant(cases: &[(&str, Option<&str>)]) -> CoreType {
    CoreType::Variant {
        cases: cases
            .iter()
            .map(|(name, ty)| ((*name).to_owned(), ty.map(str::to_owned)))
            .collect(),
    }
}

fn option(item: &str) -> CoreType {
    CoreType::Option {
        item: item.to_owned(),
    }
}

fn list(item: &str, max: u64) -> CoreType {
    CoreType::List {
        item: item.to_owned(),
        max,
    }
}

fn nominal(representation: &str) -> CoreType {
    CoreType::Nominal {
        contract: "shared.types@1.Alias".to_owned(),
        representation: representation.to_owned(),
    }
}

type Types = Vec<(String, CoreType)>;

fn named(types: Vec<(&str, CoreType)>) -> Types {
    types
        .into_iter()
        .map(|(name, ty)| (name.to_owned(), ty))
        .collect()
}

fn module(types: Types) -> CoreModule {
    CoreModule {
        api_version: crate::core_ir::CORE_API_VERSION.to_owned(),
        coordinate: "shared.types@1".to_owned(),
        imports: Vec::new(),
        types: types.into_iter().collect(),
        functions: BTreeMap::new(),
        intents: BTreeMap::new(),
        required_core_capabilities: vec![SHARED_READS_CAPABILITY.to_owned()],
    }
}

/// `levels` records, each holding the next one twice; the last holds `leaf`s.
fn ladder(levels: usize, leaf: &str) -> Types {
    (0..levels)
        .map(|level| {
            let next = if level + 1 == levels {
                leaf.to_owned()
            } else {
                format!("Level{}", level + 1)
            };
            (
                format!("Level{level}"),
                record(&[("left", &next), ("right", &next)]),
            )
        })
        .collect()
}

fn intent(input: &str, output: &str) -> CoreIntent {
    CoreIntent {
        input: input.to_owned(),
        output: output.to_owned(),
        required_operation_profile: "p.read".to_owned(),
        basis: None,
        input_constraints: Vec::new(),
        core_evaluation_budget: CoreBudget {
            max_steps: u64::MAX,
            max_allocated_bytes: u64::MAX,
            max_output_bytes: u64::MAX,
        },
        body: CoreBlock {
            locals: Vec::new(),
            nodes: Vec::new(),
            result: CoreExpr::Const(CoreValue::Null),
        },
    }
}

/// The size of a ladder over `U64`: twice the next level plus (3, 201), from
/// one cell.
fn ladder_size(levels: u32) -> Size {
    let occurrences = 1_u64 << levels;
    (4 * occurrences - 3, 265 * occurrences - 201)
}

#[test]
fn one_analysis_sizes_each_shared_definition_once() {
    let core = module(ladder(16, "U64"));
    let work = |input: &str, output: &str| {
        intent_work(&core, &[], &[], &intent(input, output)).expect("established work")
    };
    let plain = work("U64", "U64");
    take_work();
    let both = work("Level0", "Level0");
    let measured = take_work();
    // Input and output each pay the full size: cells twice, bytes once.
    let (cells, bytes) = ladder_size(16);
    assert_eq!(both.0 - plain.0, 4 * (cells - 1));
    assert_eq!(both.1 - plain.1, 2 * (bytes - 64));
    // 16 records and `U64`, with two references from each record.
    assert_eq!(measured, (17, 32));
}

#[test]
fn bounded_sizing_follows_only_the_paths_that_carry_a_bound() {
    let mut types = ladder(16, "U64");
    types.extend(named(vec![
        ("Root", record(&[("deep", "Level0"), ("items", "Items")])),
        ("Items", list("U64", 8)),
    ]));
    let core = module(types);
    let reach = proven(&[(&["items"], 3)]);
    take_work();
    let sized = size(meter(&core).sized_type("Root", &reach, 0));
    let work = take_work();
    assert_eq!(sized, bounded(&core, "Root", &reach, 0));
    // The ladder's 17 and 32, `Root` with two references, `Items` with one.
    assert_eq!(work, (19, 35));
}

#[test]
fn a_shared_definition_is_sized_like_its_expanded_equivalent() {
    let leaf = || record(&[("x", "Atoms"), ("y", "U64")]);
    let atoms = || ("Atoms", list("Bytes<max=10>", 3));
    let shared = module(named(vec![
        ("Root", record(&[("left", "MidS"), ("right", "MidS")])),
        ("MidS", variant(&[("A", Some("LeafS")), ("B", None)])),
        ("LeafS", leaf()),
        atoms(),
    ]));
    let explicit = module(named(vec![
        ("Root", record(&[("left", "MidL"), ("right", "MidR")])),
        ("MidL", variant(&[("A", Some("LeafL")), ("B", None)])),
        ("MidR", variant(&[("A", Some("LeafR")), ("B", None)])),
        ("LeafL", leaf()),
        ("LeafR", leaf()),
        atoms(),
    ]));
    // Atoms: (1+3, 64+3*74) = (4, 286). Leaf: (1+5+2, 64+351+129) = (8, 544).
    // Mid: (8+6, 544+399+4+1) = (14, 948). Root: (1+15+15, 64+1016+1017).
    assert_eq!(agreed(&shared, "Root"), Some((31, 2097)));
    assert_eq!(agreed(&explicit, "Root"), Some((31, 2097)));
}

#[test]
fn every_occurrence_of_a_shared_definition_is_counted() {
    let core = module(ladder(8, "U64"));
    assert_eq!(agreed(&core, "Level0"), Some(ladder_size(8)));
}

#[test]
fn aliases_spellings_and_every_leaf_keep_their_size() {
    // A variant's size counts the name it was reached by.
    let core = module(named(vec![
        (
            "Root",
            record(&[
                ("alias", "Alias"),
                ("again", "Alias"),
                ("full", "shared.types@1.Choice"),
                ("short", "Choice"),
            ]),
        ),
        ("Alias", nominal("Choice")),
        ("Choice", variant(&[("One", Some("Item")), ("Two", None)])),
        (
            "Item",
            record(&[
                ("bool", "Bool"),
                ("bytes", "Bytes<max=7>"),
                ("maybe", "Maybe"),
                ("text", "String<max=5,canonical=raw-utf8>"),
                ("unit", "Unit"),
            ]),
        ),
        ("Maybe", option("U64")),
    ]));
    let short = agreed(&core, "Choice").unwrap();
    let full = agreed(&core, "shared.types@1.Choice").unwrap();
    assert_eq!(full.1 - short.1, 15);
    assert_eq!(agreed(&core, "Alias"), Some(short));
    assert!(agreed(&core, "Root").is_some());
}

#[test]
fn one_type_under_different_bounds_keeps_a_size_per_path() {
    let core = module(named(vec![
        ("Root", record(&[("a", "Items"), ("b", "Items")])),
        ("Items", list("U64", 8)),
    ]));
    let meter = meter(&core);
    let sized = |bounds: &[(&[&str], u64)]| {
        let reach = proven(bounds);
        let sized = size(meter.sized_type("Root", &reach, 0));
        assert_eq!(sized, bounded(&core, "Root", &reach, 0));
        sized
    };
    // `n` items: (1 + n, 64 + 64n); each field adds (1, 65).
    // One meter reads them in turn: no reading may leak into the next.
    let whole = Some((21, 1346));
    assert_eq!(size(meter.value_type("Root", 0)), whole);
    assert_eq!(sized(&[(&["a"], 1), (&["b"], 3)]), Some((9, 578)));
    assert_eq!(sized(&[(&["a"], 3), (&["b"], 1)]), Some((9, 578)));
    assert_eq!(sized(&[(&["b"], 1)]), Some((14, 898)));
    assert_eq!(sized(&[(&["a"], 9), (&["b"], 100)]), whole);
    assert_eq!(sized(&[]), whole);
    assert_eq!(size(meter.value_type("Root", 0)), whole);
}

#[test]
fn a_bound_deep_in_a_shared_ladder_reaches_only_its_own_occurrence() {
    let mut types = ladder(6, "Items");
    types.push(("Items".to_owned(), list("U64", 8)));
    let core = module(types);
    let path = ["left", "right", "left", "right", "left", "right"];
    let reach = proven(&[(&path, 2)]);
    let meter = meter(&core);
    let whole = size(meter.value_type("Level0", 0)).unwrap();
    let sized = size(meter.sized_type("Level0", &reach, 0)).unwrap();
    assert_eq!(Some(sized), bounded(&core, "Level0", &reach, 0));
    // One list of 64 holds two items instead of eight.
    assert_eq!((whole.0 - sized.0, whole.1 - sized.1), (6, 6 * 64));
}

/// A root that reaches `Shared`, itself ten levels high, directly and at the
/// end of a chain of `links` Options. `chain_first` orders the two paths.
fn two_paths(links: usize, chain_first: bool, root: fn(&str, &str) -> CoreType) -> Types {
    let shared = 10;
    let mut types: Types = (0..shared)
        .map(|level| {
            let name = if level == 0 {
                "Shared".to_owned()
            } else {
                format!("Shared{level}")
            };
            let next = if level + 1 == shared {
                "U64".to_owned()
            } else {
                format!("Shared{}", level + 1)
            };
            (name, option(&next))
        })
        .collect();
    types.extend((0..links).map(|link| {
        let next = if link + 1 == links {
            "Shared".to_owned()
        } else {
            format!("Link{}", link + 1)
        };
        (format!("Link{link}"), option(&next))
    }));
    let (first, second) = if chain_first {
        ("Link0", "Shared")
    } else {
        ("Shared", "Link0")
    };
    types.push(("Root".to_owned(), root(first, second)));
    types
}

/// The root sits at level 0 and the chain starts at level 1, so `U64` sits at
/// level 1 + links + 10; level 128 is the deepest admitted.
const DEEPEST_LINKS: usize = MAX_CORE_TYPE_DEPTH - 11;

fn record_root(first: &str, second: &str) -> CoreType {
    record(&[("a", first), ("b", second)])
}

fn variant_root(first: &str, second: &str) -> CoreType {
    variant(&[("a", Some(first)), ("b", Some(second))])
}

#[test]
fn a_shallow_size_never_admits_an_over_deep_path_in_either_order() {
    for root in [record_root as fn(&str, &str) -> CoreType, variant_root] {
        for chain_first in [false, true] {
            let deepest = module(two_paths(DEEPEST_LINKS, chain_first, root));
            assert!(agreed(&deepest, "Root").is_some());
            let too_deep = module(two_paths(DEEPEST_LINKS + 1, chain_first, root));
            assert_eq!(agreed(&too_deep, "Root"), None);
        }
    }
}

#[test]
fn a_kept_definition_is_as_high_as_its_tallest_child() {
    // `Shared` also holds a cell, sized after or before its tall child. The
    // short path sizes it first, so only its height can refuse the long one.
    for shared in [
        record_root("Shared1", "U64"),
        record_root("U64", "Shared1"),
        variant_root("Shared1", "U64"),
        variant_root("U64", "Shared1"),
    ] {
        let with_links = |links| {
            let mut core = module(two_paths(links, false, record_root));
            core.types.insert("Shared".to_owned(), shared.clone());
            core
        };
        assert!(agreed(&with_links(DEEPEST_LINKS), "Root").is_some());
        assert_eq!(agreed(&with_links(DEEPEST_LINKS + 1), "Root"), None);
    }
}

#[test]
fn an_input_size_never_admits_an_over_deep_output() {
    let deepest = module(two_paths(DEEPEST_LINKS, true, record_root));
    let too_deep = module(two_paths(DEEPEST_LINKS + 1, true, record_root));
    let work =
        |core: &CoreModule, input, output| intent_work(core, &[], &[], &intent(input, output));
    // `Link0` alone starts one level higher and is still admitted.
    for first in ["Shared", "Link0"] {
        assert!(work(&deepest, first, "Root").is_some());
        assert!(work(&too_deep, first, first).is_some());
        assert_eq!(work(&too_deep, first, "Root"), None);
        assert_eq!(work(&too_deep, "Root", first), None);
    }
}

#[test]
fn a_kept_size_never_admits_an_over_deep_bounded_path() {
    let with_items = |links| {
        let mut types = two_paths(links, true, record_root);
        types.push(("Items".to_owned(), list("U64", 8)));
        types.push((
            "Top".to_owned(),
            record(&[("deep", "Link0"), ("items", "Items")]),
        ));
        module(types)
    };
    let reach = proven(&[(&["items"], 1)]);
    for (links, admitted) in [(DEEPEST_LINKS, true), (DEEPEST_LINKS + 1, false)] {
        let core = with_items(links);
        let meter = meter(&core);
        assert!(meter.value_type("Link0", 0).is_some());
        let sized = size(meter.sized_type("Top", &reach, 0));
        assert_eq!(sized, bounded(&core, "Top", &reach, 0));
        assert_eq!(sized.is_some(), admitted);
    }
}

#[test]
fn recursive_dangling_and_unsupported_references_are_still_refused() {
    let map = CoreType::Map {
        key: "U64".to_owned(),
        value: "U64".to_owned(),
        max: 1,
    };
    let core = module(named(vec![
        ("Good", record(&[("a", "U64"), ("b", "U64")])),
        ("Own", record(&[("a", "Good"), ("b", "Own")])),
        ("OwnOption", option("OwnOption")),
        ("Ping", record(&[("a", "Pong"), ("b", "Pong")])),
        ("Pong", list("Ping", 0)),
        ("AliasLoop", nominal("AliasLoop")),
        ("Dangling", record(&[("a", "Good"), ("b", "Missing")])),
        ("Table", map),
        ("Unsupported", record(&[("a", "Good"), ("b", "Table")])),
    ]));
    for root in [
        "Own",
        "OwnOption",
        "Ping",
        "Pong",
        "AliasLoop",
        "Dangling",
        "Unsupported",
    ] {
        assert_eq!(agreed(&core, root), None, "{root}");
        let work = intent_work(&core, &[], &[], &intent("Good", root));
        assert_eq!(work, None, "{root}");
    }
    assert!(agreed(&core, "Good").is_some());
}

#[test]
fn overflow_over_shared_occurrences_matches_the_uncached_calculation() {
    // Big: 2^56 `U64`s, (2^56 + 1, 2^62 + 64). Three fit in u64 bytes; the
    // fourth does not.
    let fields = [("a", "Big"), ("b", "Big"), ("c", "Big"), ("d", "Big")];
    let core = module(named(vec![
        ("Big", list("U64", 1 << 56)),
        ("Three", record(&fields[..3])),
        ("Four", record(&fields)),
        ("TooBig", list("Big", 4)),
    ]));
    let items = 1_u64 << 56;
    assert_eq!(
        agreed(&core, "Three"),
        Some((1 + 3 * (items + 2), 64 + 3 * ((1 << 62) + 64 + 65)))
    );
    assert_eq!(agreed(&core, "Four"), None);
    assert_eq!(agreed(&core, "TooBig"), None);
    // A bound on the fourth makes the same record fit.
    let reach = proven(&[(&["d"], 1)]);
    let meter = meter(&core);
    assert_eq!(size(meter.value_type("Four", 0)), None);
    let sized = size(meter.sized_type("Four", &reach, 0));
    assert_eq!(sized, bounded(&core, "Four", &reach, 0));
    assert!(sized.is_some());
}
