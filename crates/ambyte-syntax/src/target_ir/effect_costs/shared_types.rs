//! Shared type definitions during effect charging (#536): one analysis works
//! out each definition once, while every occurrence is still charged.
//!
//! Oracle: `expanded`, the traversal that walks a definition again at every
//! reference, plus charges computed by hand from the provider value shape
//! tabulated in `docs/topics/core-cost-schedules/rationale.md`.
use super::{parse_rule, record_field, Shape, TargetEffectCostFact, EVALUATION_DEPTH};
use crate::canonical::CanonicalValue as C;
use crate::core_ir::resolved_core_type;
use crate::target_ir::fold_work::{effect_template_work, intent_work, SHARED_READS_CAPABILITY};
use crate::{
    CoreBlock, CoreBudget, CoreExpr, CoreIntent, CoreModule, CoreNode, CoreType, CoreValue,
    LocalRef,
};
use std::cell::Cell;
use std::collections::BTreeMap;

thread_local! {
    static COMPUTATIONS: Cell<usize> = const { Cell::new(0) };
    static EDGES: Cell<usize> = const { Cell::new(0) };
}

/// Count one shape worked out from its definition.
pub(super) fn computation() {
    COMPUTATIONS.with(|count| count.set(count.get() + 1));
}

/// Count one child reference followed.
pub(super) fn edge() {
    EDGES.with(|count| count.set(count.get() + 1));
}

/// The (shape computations, edge visits) since the last call.
fn take_work() -> (usize, usize) {
    (
        COMPUTATIONS.with(|count| count.replace(0)),
        EDGES.with(|count| count.replace(0)),
    )
}

const LEAF: Shape = Shape {
    steps: 1,
    bytes: 64,
    validations: 1,
};

/// The uncached traversal: no result is reused, so a definition reached twice
/// is walked twice, each time at its own depth.
fn expanded(core: &CoreModule, coordinate: &str, depth: usize) -> Option<Shape> {
    let mut name = coordinate.to_owned();
    let mut aliases = 0;
    let ty = loop {
        match resolved_core_type(core, &name)? {
            CoreType::Nominal { representation, .. } if aliases < EVALUATION_DEPTH => {
                name = representation;
                aliases += 1;
            }
            CoreType::Nominal { .. } => return None,
            other => break other,
        }
    };
    if depth > 4 * EVALUATION_DEPTH {
        return None;
    }
    let child = |coordinate: &str| expanded(core, coordinate, depth + 1);
    match ty {
        CoreType::Bool | CoreType::Int { .. } => Some(LEAF),
        CoreType::Bytes { max, .. } => Some(Shape {
            bytes: max.checked_add(64)?,
            ..LEAF
        }),
        CoreType::Option { item } => {
            let item = child(&item)?;
            Some(Shape {
                steps: item.steps.checked_add(1)?,
                bytes: item.bytes.checked_add(64)?,
                validations: item.validations.checked_add(1)?,
            })
        }
        CoreType::List { item, max } => {
            let item = child(&item)?;
            Some(Shape {
                steps: item.steps.checked_mul(max)?.checked_add(1)?,
                bytes: item.bytes.checked_mul(max)?.checked_add(64)?,
                validations: item.validations.checked_mul(max)?.checked_add(1)?,
            })
        }
        CoreType::Record { fields } => fields.iter().try_fold(LEAF, |shape, (field, ty)| {
            record_field(shape, field, child(ty)?)
        }),
        CoreType::Variant { cases } => {
            let mut payload = LEAF;
            let mut label = 0;
            for (tag, case) in &cases {
                label = label.max(u64::try_from(tag.len()).ok()?);
                if let Some(case) = case {
                    let case = child(case)?;
                    payload.steps = payload.steps.max(case.steps);
                    payload.bytes = payload.bytes.max(case.bytes);
                    payload.validations = payload.validations.max(case.validations);
                }
            }
            Some(Shape {
                steps: payload.steps.checked_add(6)?,
                bytes: payload
                    .bytes
                    .checked_add(399)?
                    .checked_add(u64::try_from(name.len()).ok()?)?
                    .checked_add(label)?,
                validations: payload.validations.checked_add(3)?,
            })
        }
        _ => None,
    }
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

/// `levels` records, each holding the next one twice; the last holds `U64`s.
fn ladder(levels: usize) -> Types {
    (0..levels)
        .map(|level| {
            let next = if level + 1 == levels {
                "U64".to_owned()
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

fn text(value: &str) -> C {
    C::Text(value.to_owned())
}

fn map(entries: Vec<(&str, C)>) -> C {
    C::Map(entries.into_iter().map(|(k, v)| (text(k), v)).collect())
}

fn output() -> C {
    map(vec![(
        "path",
        map(vec![
            ("side", text("output")),
            ("fields", C::Array(Vec::new())),
            ("item", C::Integer(0)),
        ]),
    )])
}

/// A template charging `steps` and `bytes`, both measures of the output.
fn template(steps: C, bytes: C) -> TargetEffectCostFact {
    let rule = parse_rule(&map(vec![
        ("steps", map(vec![("measure", steps)])),
        ("bytes", map(vec![("measure", bytes)])),
    ]))
    .expect("well-formed rule");
    TargetEffectCostFact {
        effect: "effect".to_owned(),
        intrinsic: "intrinsic".to_owned(),
        rule,
        parameters: BTreeMap::new(),
        input_type: Some("U64".to_owned()),
    }
}

fn copies() -> TargetEffectCostFact {
    let copy = |half| map(vec![("copy", output()), ("of", text(half))]);
    template(copy("steps"), copy("bytes"))
}

fn validations_and_copy_bytes() -> TargetEffectCostFact {
    template(
        map(vec![("validations", output())]),
        map(vec![("copy", output()), ("of", text("bytes"))]),
    )
}

fn local(id: String, ty: &str) -> LocalRef {
    LocalRef {
        alpha_name: format!("${id}"),
        id,
        ty: ty.to_owned(),
    }
}

fn effect(index: usize, output: &str) -> CoreNode {
    CoreNode::Effect {
        binding: local(format!("effect{index}"), output),
        effect: "effect".to_owned(),
        input: CoreExpr::Const(CoreValue::Null),
        obstruction_map: BTreeMap::new(),
    }
}

fn intent(nodes: Vec<CoreNode>) -> CoreIntent {
    CoreIntent {
        input: "U64".to_owned(),
        output: "U64".to_owned(),
        required_operation_profile: "p.effect".to_owned(),
        basis: None,
        input_constraints: Vec::new(),
        core_evaluation_budget: CoreBudget {
            max_steps: u64::MAX,
            max_allocated_bytes: u64::MAX,
            max_output_bytes: u64::MAX,
        },
        body: CoreBlock {
            locals: Vec::new(),
            nodes,
            result: CoreExpr::Const(CoreValue::Null),
        },
    }
}

/// One analysis of an intent with one effect node per output type.
fn charge(
    core: &CoreModule,
    template: &TargetEffectCostFact,
    outputs: &[&str],
) -> Option<(u64, u64)> {
    let nodes = outputs
        .iter()
        .enumerate()
        .map(|(index, output)| effect(index, output))
        .collect();
    effect_template_work(core, &[], std::slice::from_ref(template), &intent(nodes))
}

/// Every charge component of one effect node returning `root`, required to
/// equal the uncached traversal.
fn agreed(core: &CoreModule, root: &str) -> Option<(u64, u64, u64)> {
    // A path measure enters the type one level below the measure.
    let oracle = expanded(core, root, 1);
    let copies = charge(core, &copies(), &[root]);
    let validations = charge(core, &validations_and_copy_bytes(), &[root]);
    assert_eq!(copies, oracle.map(|shape| (shape.steps, shape.bytes)));
    assert_eq!(
        validations,
        oracle.map(|shape| (shape.validations, shape.bytes))
    );
    oracle.map(|shape| (shape.steps, shape.bytes, shape.validations))
}

#[test]
fn a_shared_definition_is_charged_like_its_expanded_equivalent() {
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
    // Atoms: (3+1, 3*74+64, 3+1) = (4, 286, 4).
    // Leaf: (1+5+2, 64+286+65+64+65, 1+4+1) = (8, 544, 6).
    // Mid: (8+6, 544+399+4+1, 6+3) = (14, 948, 9).
    // Root: (1+15+15, 64+(948+64+4)+(948+64+5), 1+9+9).
    assert_eq!(agreed(&shared, "Root"), Some((31, 2097, 19)));
    assert_eq!(agreed(&explicit, "Root"), Some((31, 2097, 19)));
}

#[test]
fn every_occurrence_of_a_shared_definition_is_charged() {
    let core = module(ladder(8));
    // With s, b and v the next level's: 2s+3 steps, 2b+201 bytes, 2v+1
    // validations, from (1, 64, 1).
    let occurrences = 1_u64 << 8;
    assert_eq!(
        agreed(&core, "Level0"),
        Some((
            4 * occurrences - 3,
            265 * occurrences - 201,
            2 * occurrences - 1
        ))
    );
    // Two effect nodes in one analysis pay twice.
    let once = charge(&core, &copies(), &["Level0"]).unwrap();
    assert_eq!(
        charge(&core, &copies(), &["Level0", "Level0"]),
        Some((2 * once.0, 2 * once.1))
    );
}

#[test]
fn a_definition_reached_through_different_spellings_keeps_its_charge() {
    // A variant's charge counts the name it was reached by.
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
        ("Item", option("U64")),
    ]));
    let short = expanded(&core, "Choice", 1).unwrap();
    let full = expanded(&core, "shared.types@1.Choice", 1).unwrap();
    assert_eq!(full.bytes - short.bytes, 15);
    assert!(agreed(&core, "Root").is_some());
}

/// The work of one analysis of a 16-level ladder: 16 records and `U64`, with
/// two references from each record.
const LADDER_WORK: (usize, usize) = (17, 32);

#[test]
fn shape_work_is_proportional_to_distinct_definitions_and_references() {
    let core = module(ladder(16));
    take_work();
    let charged = charge(&core, &copies(), &["Level0"]);
    let work = take_work();
    let occurrences = 1_u64 << 16;
    assert_eq!(
        charged,
        Some((4 * occurrences - 3, 265 * occurrences - 201))
    );
    assert_eq!(work, LADDER_WORK);
}

#[test]
fn one_analysis_works_a_definition_out_once_for_all_its_effects_and_lets() {
    let core = module(ladder(16));
    let templates = [copies()];
    let minimum = |ty: &str, lets: usize| {
        let mut nodes = vec![effect(0, "Level0"), effect(1, "Level0")];
        nodes.extend((0..lets).map(|index| CoreNode::Let {
            binding: local(format!("let{index}"), ty),
            value: CoreExpr::Const(CoreValue::Null),
        }));
        intent_work(&core, &[], &templates, &intent(nodes)).expect("established work")
    };
    take_work();
    let ladder_lets = minimum("Level0", 3);
    let work = take_work();
    // Each `let` still pays its own type's validations.
    let validations = (1_u64 << 17) - 1;
    assert_eq!(
        ladder_lets.0 - minimum("U64", 3).0,
        3 * (validations - 1),
        "a let is charged its binding type's validations"
    );
    assert_eq!(work, LADDER_WORK);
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

/// The root sits at level 1 and the chain starts at level 2, so `U64` sits at
/// level 2 + links + 10; level 64 is the deepest admitted.
const DEEPEST_LINKS: usize = 4 * EVALUATION_DEPTH - 12;

#[test]
fn a_shallow_visit_never_admits_an_over_deep_path_in_either_order() {
    let record_root = |first: &str, second: &str| record(&[("a", first), ("b", second)]);
    let variant_root =
        |first: &str, second: &str| variant(&[("a", Some(first)), ("b", Some(second))]);
    for root in [record_root as fn(&str, &str) -> CoreType, variant_root] {
        for chain_first in [false, true] {
            let deepest = module(two_paths(DEEPEST_LINKS, chain_first, root));
            assert!(agreed(&deepest, "Root").is_some());
            let too_deep = module(two_paths(DEEPEST_LINKS + 1, chain_first, root));
            assert_eq!(agreed(&too_deep, "Root"), None);
        }
    }
}

/// A definition is as high as its tallest child, wherever that child stands
/// among its siblings. `Shared` keeps its height of ten beside a `U64` that is
/// visited after or before the tall child, and is worked out first through the
/// short path, so only its recorded height can refuse the long one.
#[test]
fn a_reused_definition_is_as_high_as_its_tallest_child() {
    let root = |first: &str, second: &str| record(&[("a", first), ("b", second)]);
    let shared = [
        record(&[("a", "Shared1"), ("b", "U64")]),
        record(&[("a", "U64"), ("b", "Shared1")]),
        variant(&[("a", Some("Shared1")), ("b", Some("U64"))]),
        variant(&[("a", Some("U64")), ("b", Some("Shared1"))]),
    ];
    for definition in shared {
        let with_links = |links| {
            let mut core = module(two_paths(links, false, root));
            core.types.insert("Shared".to_owned(), definition.clone());
            core
        };
        assert!(agreed(&with_links(DEEPEST_LINKS), "Root").is_some());
        assert_eq!(agreed(&with_links(DEEPEST_LINKS + 1), "Root"), None);
    }
}

#[test]
fn an_earlier_effect_never_admits_an_over_deep_path_of_a_later_one() {
    let wrap = |first: &str, second: &str| record(&[("a", first), ("b", second)]);
    let deepest = module(two_paths(DEEPEST_LINKS, true, wrap));
    let too_deep = module(two_paths(DEEPEST_LINKS + 1, true, wrap));
    for outputs in [["Shared", "Root"], ["Link0", "Root"], ["Root", "Link0"]] {
        assert!(charge(&deepest, &copies(), &outputs).is_some());
        // `Link0` alone starts one level higher and is still admitted.
        assert_eq!(
            charge(&too_deep, &copies(), &outputs[..1]).is_some(),
            outputs[0] != "Root"
        );
        assert_eq!(charge(&too_deep, &copies(), &outputs), None);
    }
}

#[test]
fn recursive_dangling_and_unsupported_references_are_still_refused() {
    let core = module(named(vec![
        ("Good", record(&[("a", "U64"), ("b", "U64")])),
        ("Own", record(&[("a", "Good"), ("b", "Own")])),
        ("OwnOption", option("OwnOption")),
        ("Ping", record(&[("a", "Pong"), ("b", "Pong")])),
        ("Pong", list("Ping", 0)),
        ("AliasLoop", nominal("AliasLoop")),
        ("Dangling", record(&[("a", "Good"), ("b", "Missing")])),
        ("Unsupported", record(&[("a", "Good"), ("b", "Unit")])),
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
        assert_eq!(charge(&core, &copies(), &["Good", root]), None, "{root}");
    }
    assert!(agreed(&core, "Good").is_some());
}

#[test]
fn overflow_over_shared_occurrences_matches_the_uncached_calculation() {
    // Big: 2^56 `U64`s, (2^56 + 1, 2^62 + 64, 2^56 + 1). Three fit in u64
    // bytes; the fourth does not.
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
        Some((
            1 + 3 * (items + 2),
            64 + 3 * ((1 << 62) + 64 + 65),
            1 + 3 * (items + 1)
        ))
    );
    assert_eq!(agreed(&core, "Four"), None);
    assert_eq!(agreed(&core, "TooBig"), None);
}
