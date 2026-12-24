//! This module owns the translation itself; see the parent module for what it preserves.

use sha2::{Digest, Sha256};

use super::artifact::{
    array, embedded, entries, expect, get, malformed, record, text, uint, unsupported, Entries,
};
use super::cbor::{decode, Cbor};
use super::{
    ArtifactVersions, BoundField, CarriedBound, ClaimedBound, DeclaredCeilings, Event, GuardSite,
    Origin, Parameter, ReadSite, Refusal, TranslateError, Translation,
};
use crate::ir::{CmpOp, Op, Program, Region, Site, Step};

const PACKAGE_SCHEMA: &str = "echo.operation-package/v1";
const KIND: &str = "compiler-produced-bounded-read/v1";
const READ_INTRINSIC: &str = "echo.dpo@1.node-atom-read";
const INPUT_LOCAL: &str = "arg.0";
/// The one lowering-configuration version the translator interprets, as the compiler's
/// `classify_lowering_configuration` recognizes it.
const LOWERING_CONFIGURATION: &str = "echo.operation-lowering-configuration/v1";
/// The four runtime failures a read step maps, in the order of [`ReadSite`]'s coordinates.
const ARMS: [&str; 4] = [
    "echo.atom-missing/v1",
    "echo.atom-required/v1",
    "echo.atom-type-mismatch/v1",
    "echo.atom-byte-bound-exceeded/v1",
];

/// The one tariff a carried bound may name (Echo ruling C015 rule 4, step 5).
const BOUND_TARIFF: &str = "ambyte-tariff/2";
/// The carried bound's fields, in the package and in the target IR intent (Echo ruling C008).
const BOUND: [&str; 2] = ["units", "tariff"];
/// The top-level bound key and the target IR intent's bound key.
const PACKAGE_BOUND: &str = "semantic_bound";
const TARGET_IR_BOUND: &str = "semanticBound";
/// The configuration key of a graph-read program, which carries no bound (Echo amendment A1).
const GRAPH_READS: &str = "graphReads";

const ENVELOPE: [&str; 11] = [
    "schema",
    "program",
    "package_kind",
    "budget_ceiling",
    "semantic_bound",
    "semantic_closure",
    "operation_coordinate",
    "target_profile_identity",
    "authority_profile_identity",
    "footprint_contract_identity",
    "interpreter_profile_identity",
];
const INTENT: [&str; 9] = [
    "semanticBound",
    "basis",
    "steps",
    "result",
    "requirements",
    "executionOrder",
    "inputConstraints",
    "operationProfile",
    "coreEvaluationBudget",
];

type Translated<T> = Result<T, TranslateError>;

/// The package's domain-framed digest: SHA-256 over the three-item array of the frame `edict.digest/v1`,
/// the domain `echo.operation-package/v1` and the package item. The package bytes are canonical, so they
/// are the item's encoding.
#[must_use]
pub fn package_digest(package: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    // 0x83: an array of three; 0x6F: a text of 15 bytes; 0x78 0x19: a text of 25 bytes.
    hash.update([0x83, 0x6F]);
    hash.update(b"edict.digest/v1");
    hash.update([0x78, 0x19]);
    hash.update(PACKAGE_SCHEMA.as_bytes());
    hash.update(package);
    hash.finalize().into()
}

/// Translate the retained `node-atom-read` package into an oracle plan.
///
/// `pin` is the package digest the caller expects, from its own records and never from the package. The
/// translator reads the envelope, the target IR, the core types and the target configuration; the pin is
/// what binds the parts it does not read (source, lawpack, exports, adapter, result projection, semantic
/// closure), whose identities it does not recompute.
///
/// # Errors
///
/// [`TranslateError`] if the package is not the pinned one, the bytes are not the supported canonical
/// CBOR, the package is not shaped as its format requires, or it uses any construct outside the one
/// translated program.
pub fn translate(package: &[u8], pin: [u8; 32]) -> Translated<Translation> {
    if package_digest(package) != pin {
        return Err(TranslateError::NotThePinnedPackage);
    }
    let root = decode(package).map_err(TranslateError::Cbor)?;
    let Cbor::Map(_) = &root else {
        return Err(malformed("package is not a map"));
    };
    // Ruling C015 rule 4, step 1: the envelope, the kinds and the configuration's shape, then step 2.
    let package = entries(&root, "package")?;
    expect(package, "schema", PACKAGE_SCHEMA)?;
    expect(package, "package_kind", KIND)?;
    let program_item = embedded(package, "program")?;
    let program = entries(&program_item, "program")?;
    expect(program, "kind", KIND)?;
    expect(program, "schema", "echo.compiler-produced-read-program/v1")?;
    let target_item = embedded(program, "target_ir_artifact")?;
    let target = entries(&target_item, "target IR")?;
    let configuration = embedded(program, "target_configuration_artifact")?;
    refuse_graph_reads(package, target, &configuration)?;
    let envelope = record(&root, "package", &ENVELOPE)?;
    let core_item = embedded(program, "core_artifact")?;
    let core = entries(&core_item, "core")?;
    expect(core, "apiVersion", "edict.core/v1")?;
    expect(target, "domain", "echo.span-ir/v2")?;
    expect(target, "kind", "orderedTargetIrArtifact")?;
    let intent = target_intent(target, text(program, "intent")?)?;
    let claimed_bound = ClaimedBound {
        package: carried_bound(get(envelope, PACKAGE_BOUND)?, BoundField::Package)?,
        target_ir: carried_bound(get(intent, TARGET_IR_BOUND)?, BoundField::TargetIr)?,
    };
    let mut body = Body {
        types: entries(get(core, "types")?, "core types")?,
        plan_steps: Vec::new(),
        translation: Parts::default(),
    };
    let result = body.ordered(intent)?;
    let Some(application_basis) = input_path(get(intent, "basis")?)? else {
        return Err(unsupported("a basis that is not a field of the input"));
    };
    let parts = body.translation;
    Ok(Translation {
        plan: Program {
            name: text(envelope, "operation_coordinate")?.to_owned(),
            params: parts.parameters.iter().map(|p| p.name.clone()).collect(),
            body: Region {
                steps: body.plan_steps,
                result: Some(result),
            },
        },
        package_digest: pin,
        origins: parts.origins,
        parameters: parts.parameters,
        reads: parts.reads.into_iter().map(|(_, site)| site).collect(),
        guards: parts.guards,
        application_basis,
        ceilings: ceilings(envelope, intent, &configuration)?,
        claimed_bound,
        versions: ArtifactVersions {
            package: PACKAGE_SCHEMA.to_owned(),
            kind: KIND.to_owned(),
            core: text(core, "apiVersion")?.to_owned(),
            target_ir: text(target, "domain")?.to_owned(),
            read_intrinsic: READ_INTRINSIC.to_owned(),
        },
    })
}

/// Check the configuration's shape and refuse a graph-read package. A configuration that declares
/// `graphReads` must carry a well-formed declaration record (Echo `edict_read/decode.rs`, `graph_reads`);
/// such a package carries no bound (Echo amendment A1; ruling C015 rule 4, step 2), and one that carries
/// either bound field is refused whatever the value. One that carries neither is still outside the one
/// translated program.
fn refuse_graph_reads(package: &Entries, target: &Entries, configuration: &Cbor) -> Translated<()> {
    let names = ["apiVersion", "programKind", "maxReads", "maxReadBytes"];
    let fields = entries(configuration, "target configuration")?;
    let Some(declared) = fields
        .iter()
        .find_map(|(key, value)| (key == GRAPH_READS).then_some(value))
    else {
        let configuration = record(configuration, "target configuration", &names)?;
        expect(configuration, "apiVersion", LOWERING_CONFIGURATION)?;
        return Ok(());
    };
    let mut graph_names = names.to_vec();
    graph_names.push(GRAPH_READS);
    let configuration = record(configuration, "target configuration", &graph_names)?;
    expect(configuration, "apiVersion", LOWERING_CONFIGURATION)?;
    expect(configuration, "programKind", KIND)?;
    graph_declaration(declared)?;
    let has = |map: &Entries, key: &str| map.iter().any(|(k, _)| k == key);
    let mut carried = Vec::new();
    if has(package, PACKAGE_BOUND) {
        carried.push(BoundField::Package);
    }
    for (_, intent) in entries(get(target, "intents")?, "target intents")? {
        if has(entries(intent, "target intent")?, TARGET_IR_BOUND) {
            carried.push(BoundField::TargetIr);
            break;
        }
    }
    Err(TranslateError::Refused(if carried.is_empty() {
        Refusal::GraphReads
    } else {
        Refusal::GraphReadCarriesBound { fields: carried }
    }))
}

/// The `graphReads` record: the three unsigned ceilings and an optional nonempty selector name of at most
/// 1,024 bytes, as Echo's decoder requires.
fn graph_declaration(declared: &Cbor) -> Translated<()> {
    let malformed_graph = || TranslateError::Refused(Refusal::MalformedGraphReads);
    let Cbor::Map(fields) = declared else {
        return Err(malformed_graph());
    };
    let ceilings = ["maxEdgeScans", "maxClosureNodes", "maxClosureDepth"];
    for (key, value) in fields {
        let valid = match (key.as_str(), value) {
            ("closureSelector", Cbor::Text(name)) => !name.is_empty() && name.len() <= 1024,
            (key, Cbor::Uint(_)) => ceilings.contains(&key),
            _ => false,
        };
        if !valid {
            return Err(malformed_graph());
        }
    }
    if ceilings
        .iter()
        .all(|c| fields.iter().any(|(key, _)| key == c))
    {
        Ok(())
    } else {
        Err(malformed_graph())
    }
}

/// A carried bound field, checked for structure and tariff only; its units are data, never an input to the
/// oracle's own bound.
fn carried_bound(value: &Cbor, field: BoundField) -> Translated<CarriedBound> {
    let what = match field {
        BoundField::Package => PACKAGE_BOUND,
        BoundField::TargetIr => TARGET_IR_BOUND,
    };
    let bound = record(value, what, &BOUND)?;
    let part = |part: &str| {
        TranslateError::Refused(Refusal::MalformedBound {
            field,
            part: part.to_owned(),
        })
    };
    let Ok(tariff) = text(bound, "tariff") else {
        return Err(part("tariff"));
    };
    if tariff != BOUND_TARIFF {
        return Err(TranslateError::Refused(Refusal::UnsupportedTariff {
            field,
            found: tariff.to_owned(),
        }));
    }
    let Ok(units) = uint(bound, "units") else {
        return Err(part("units"));
    };
    Ok(CarriedBound {
        units,
        tariff: tariff.to_owned(),
    })
}

/// The one intent of the target IR, which must be the program's and have exactly the translated shape.
fn target_intent<'a>(target: &'a Entries, name: &str) -> Translated<&'a Entries> {
    let [(only, intent)] = entries(get(target, "intents")?, "target intents")? else {
        return Err(unsupported("the target IR has more than one intent"));
    };
    if only != name {
        return Err(malformed("the target intent is not the program's intent"));
    }
    let intent = record(intent, "target intent", &INTENT)?;
    expect(intent, "operationProfile", "continuum.profile.read-only/v1")?;
    if !array(intent, "inputConstraints")?.is_empty() {
        return Err(unsupported("input constraints"));
    }
    Ok(intent)
}

#[derive(Default)]
struct Parts {
    origins: Vec<Origin>,
    parameters: Vec<Parameter>,
    /// Each read step's binding with what the artifact declares about it.
    reads: Vec<(String, ReadSite)>,
    guards: Vec<GuardSite>,
}

struct Body<'a> {
    types: &'a Entries,
    plan_steps: Vec<Step>,
    translation: Parts,
}

impl Body<'_> {
    /// Translate every occurrence in execution order and return the plan name of the operation result.
    fn ordered(&mut self, intent: &Entries) -> Translated<String> {
        let order = array(intent, "executionOrder")?;
        for id in order {
            let Cbor::Text(id) = id else {
                return Err(malformed("an execution order entry is not text"));
            };
            self.occurrence(intent, id)?;
        }
        let declared = array(intent, "steps")?
            .len()
            .checked_add(array(intent, "requirements")?.len());
        if declared != Some(order.len()) {
            return Err(malformed(
                "the execution order does not list every step and requirement once",
            ));
        }
        let result = self.operand(get(intent, "result")?)?;
        if self
            .translation
            .reads
            .iter()
            .any(|(binding, _)| *binding == result)
        {
            Ok(result)
        } else {
            Err(unsupported("a result that is not a read step's binding"))
        }
    }

    /// Add the next plan site for an artifact occurrence and return it.
    fn site(&mut self, artifact_id: &str, event: Event) -> Translated<Site> {
        let number = u32::try_from(self.translation.origins.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or_else(|| unsupported("more occurrences than sites"))?;
        self.translation.origins.push(Origin {
            site: Site(number),
            artifact_id: artifact_id.to_owned(),
            event,
        });
        Ok(Site(number))
    }

    /// Translate the occurrence `id` of the execution order: a read step or a requirement.
    fn occurrence(&mut self, intent: &Entries, id: &str) -> Translated<()> {
        if self.translation.origins.iter().any(|o| o.artifact_id == id) {
            return Err(malformed("an occurrence is ordered twice"));
        }
        let named = |key| -> Translated<Option<&Cbor>> {
            for item in array(intent, key)? {
                if text(entries(item, key)?, "id")? == id {
                    return Ok(Some(item));
                }
            }
            Ok(None)
        };
        match (named("steps")?, named("requirements")?) {
            (Some(step), None) => self.read(step, id),
            (None, Some(requirement)) => self.requirement(requirement, id),
            _ => Err(malformed(
                "an ordered occurrence is not one step or one requirement",
            )),
        }
    }

    fn read(&mut self, step: &Cbor, id: &str) -> Translated<()> {
        let fields = [
            "id",
            "binding",
            "effect",
            "input",
            "targetIntrinsic",
            "obstructionArms",
            "obstructionFailures",
        ];
        let step = record(step, "read step", &fields)?;
        expect(step, "targetIntrinsic", READ_INTRINSIC)?;
        let binding = entries(get(step, "binding")?, "binding")?;
        let bytes = record(
            get(self.types, text(binding, "type")?)?,
            "read type",
            &["max", "kind"],
        )?;
        expect(bytes, "kind", "Bytes")?;
        let address = self.operand(get(step, "input")?)?;
        let arms = record(get(step, "obstructionArms")?, "obstruction arms", &ARMS)?;
        obstruction_failures(array(step, "obstructionFailures")?)?;
        let coordinate = |arm: &str| -> Translated<String> {
            let value = record(get(arms, arm)?, "obstruction arm", &["binder", "value"])?;
            let call = record(
                get(value, "value")?,
                "arm value",
                &["kind", "callee", "args", "typeArgs"],
            )?;
            expect(call, "kind", "call")?;
            if !array(call, "args")?.is_empty() || !array(call, "typeArgs")?.is_empty() {
                return Err(unsupported("an obstruction with arguments"));
            }
            Ok(text(call, "callee")?.to_owned())
        };
        let [missing, not_atom, type_mismatch, too_large] = ARMS;
        let site = self.site(id, Event::AtomRead)?;
        let declared = ReadSite {
            site,
            max_bytes: uint(bytes, "max")?,
            missing: coordinate(missing)?,
            not_atom: coordinate(not_atom)?,
            type_mismatch: coordinate(type_mismatch)?,
            too_large: coordinate(too_large)?,
        };
        let name = text(binding, "id")?.to_owned();
        if self.plan_steps.iter().any(|s| s.name == name) {
            return Err(malformed("a binding is bound twice"));
        }
        self.refuse_generated(&name)?;
        self.plan_steps.push(Step {
            site,
            name: name.clone(),
            op: Op::ReadAtom {
                address,
                max_bytes: declared.max_bytes,
            },
        });
        self.translation.reads.push((name, declared));
        Ok(())
    }

    fn requirement(&mut self, requirement: &Cbor, id: &str) -> Translated<()> {
        let requirement = record(
            requirement,
            "requirement",
            &["id", "predicate", "onFailure"],
        )?;
        let failure = record(
            get(requirement, "onFailure")?,
            "onFailure",
            &["kind", "reason"],
        )?;
        expect(failure, "kind", "terminal")?;
        let reason = record(
            get(failure, "reason")?,
            "reason",
            &["reasonKind", "payload"],
        )?;
        if !entries(get(reason, "payload")?, "payload")?.is_empty() {
            return Err(unsupported("a failure payload"));
        }
        let predicate = record(
            get(requirement, "predicate")?,
            "predicate",
            &["op", "kind", "left", "right"],
        )?;
        expect(predicate, "kind", "compare")?;
        expect(predicate, "op", "==")?;
        let (left, right) = (
            self.operand(get(predicate, "left")?)?,
            self.operand(get(predicate, "right")?)?,
        );
        let compared = format!("{id}/predicate");
        self.refuse_bound(&compared)?;
        let site = self.site(id, Event::Comparison)?;
        self.plan_steps.push(Step {
            site,
            name: compared.clone(),
            op: Op::Cmp(CmpOp::Eq, left, right),
        });
        let site = self.site(id, Event::Guard)?;
        self.plan_steps.push(Step {
            site,
            name: String::new(),
            op: Op::Require(compared),
        });
        self.translation.guards.push(GuardSite {
            site,
            reason: text(reason, "reasonKind")?.to_owned(),
        });
        Ok(())
    }

    /// Refuse an artifact binding named like a parameter the translator generated, which it would shadow.
    fn refuse_generated(&self, name: &str) -> Translated<()> {
        if self.translation.parameters.iter().any(|p| p.name == name) {
            Err(collision(name))
        } else {
            Ok(())
        }
    }

    /// Refuse a generated name that an artifact binding already holds.
    fn refuse_bound(&self, name: &str) -> Translated<()> {
        if self.plan_steps.iter().any(|s| s.name == name) {
            Err(collision(name))
        } else {
            Ok(())
        }
    }

    /// The plan name an operand expression stands for: an earlier read's binding, or the parameter that
    /// stands for one projected field of the input.
    ///
    /// A local is looked up among the read bindings, never among the plan's step names: a guard step has the
    /// empty name and yields no value, and `<id>/predicate` is this translator's name for a comparison, which
    /// the target IR binds to no local (see the parent module).
    fn operand(&mut self, expression: &Cbor) -> Translated<String> {
        let Some(path) = input_path(expression)? else {
            let local = record(expression, "local", &["ref", "kind"])?;
            let id = text(entries(get(local, "ref")?, "ref")?, "id")?;
            return if self.translation.reads.iter().any(|(b, _)| b == id) {
                Ok(id.to_owned())
            } else {
                Err(unsupported(format!("local {id} is not an earlier read")))
            };
        };
        let [field] = path.as_slice() else {
            return Err(unsupported("an operand that is not one field of the input"));
        };
        let name = format!("{INPUT_LOCAL}.{field}");
        self.refuse_bound(&name)?;
        if !self.translation.parameters.iter().any(|p| p.name == name) {
            self.translation.parameters.push(Parameter {
                name: name.clone(),
                path,
            });
        }
        Ok(name)
    }
}

fn collision(name: &str) -> TranslateError {
    TranslateError::Refused(Refusal::NameCollision {
        name: name.to_owned(),
    })
}

/// A read step's `obstructionFailures`: text identifiers naming exactly the four obstruction arms, each
/// once, in any order (`docs/abi/edict-target-ir.cddl`, `target-ir-step`).
fn obstruction_failures(failures: &[Cbor]) -> Translated<()> {
    let mut named: Vec<&str> = Vec::new();
    for failure in failures {
        let Cbor::Text(failure) = failure else {
            return Err(malformed("an obstruction failure is not text"));
        };
        named.push(failure);
    }
    let exact = named.len() == ARMS.len() && ARMS.iter().all(|arm| named.contains(arm));
    if exact {
        Ok(())
    } else {
        Err(malformed(
            "the obstruction failures are not the four obstruction arms",
        ))
    }
}

/// The field path of an expression that projects fields of the input local, outermost first; `None` if the
/// expression is a plain local, the input itself included.
fn input_path(expression: &Cbor) -> Translated<Option<Vec<String>>> {
    Ok(projection(expression)?.filter(|path| !path.is_empty()))
}

/// The projected path of an expression over the input local: empty for the input itself, `None` for
/// another local.
fn projection(expression: &Cbor) -> Translated<Option<Vec<String>>> {
    let fields = entries(expression, "expression")?;
    match text(fields, "kind")? {
        "local" => {
            let id = text(entries(get(fields, "ref")?, "ref")?, "id")?;
            Ok((id == INPUT_LOCAL).then(Vec::new))
        }
        "field" => {
            let projected = record(expression, "field", &["base", "kind", "field"])?;
            let Some(mut path) = projection(get(projected, "base")?)? else {
                return Err(unsupported("a field of a value that is not the input"));
            };
            path.push(text(projected, "field")?.to_owned());
            Ok(Some(path))
        }
        other => Err(unsupported(format!("expression kind {other}"))),
    }
}

/// The declared ceilings: the package's, which the target intent must repeat, and the configuration's.
fn ceilings(
    envelope: &Entries,
    intent: &Entries,
    configuration: &Cbor,
) -> Translated<DeclaredCeilings> {
    let names = ["max_steps", "max_output_bytes", "max_allocated_bytes"];
    let budget = record(get(envelope, "budget_ceiling")?, "budget ceiling", &names)?;
    let core_names = ["maxSteps", "maxOutputBytes", "maxAllocatedBytes"];
    let core = record(
        get(intent, "coreEvaluationBudget")?,
        "core budget",
        &core_names,
    )?;
    for (ours, theirs) in names.iter().zip(core_names) {
        if uint(budget, ours)? != uint(core, theirs)? {
            return Err(malformed(
                "the package ceiling differs from the intent's budget",
            ));
        }
    }
    let fields = ["apiVersion", "programKind", "maxReads", "maxReadBytes"];
    let configuration = record(configuration, "target configuration", &fields)?;
    expect(configuration, "programKind", KIND)?;
    Ok(DeclaredCeilings {
        max_steps: uint(budget, "max_steps")?,
        max_allocated_bytes: uint(budget, "max_allocated_bytes")?,
        max_output_bytes: uint(budget, "max_output_bytes")?,
        max_reads: uint(configuration, "maxReads")?,
        max_read_bytes: uint(configuration, "maxReadBytes")?,
    })
}
