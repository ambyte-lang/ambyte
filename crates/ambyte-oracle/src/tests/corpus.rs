//! The law over the Python oracle's own generated corpus (seed 20261127, 300 plans), run here exactly.
//!
//! The fixture `fixtures/python-corpus-20261127.json` was written by `fixtures/export_corpus.py` from the
//! prototype's generator, with the prototype's strict source-order observation beside each plan. It was
//! re-exported on 2026-11-29 after the prototype took the per-active-round loop charge (owner ruling,
//! decision 3); the 300 plan bodies are unchanged and five observations changed. It was re-exported again on
//! 2026-12-05 to carry each successful value, with nothing else changed (ambyte-lang/ambyte#469).
//! Oracle: the law (Listing 1) as a metamorphic relation over 14 schedules; C4, C7 and F4 as invariants; and
//! an independent-implementation differential against the Python outcome, value, failure set and charge.
//! Replay: `cargo test -p ambyte-oracle corpus`.

use std::rc::Rc;

use serde_json::Value as Json;

use super::{all_capabilities, invocation, memory, versions};
use crate::context::AdmittedContext;
use crate::harness::{MemoryBasis, MemoryIntrinsics};
use crate::ir::{
    ArithOp, CmpOp, Fold, Function, IntTy, KeyPart, Op, Program, Region, Site, Step, Ty, Value,
};
use crate::observation::{FailureCode, Occurrence, Outcome};
use crate::schedule::Standard;
use crate::static_bound::program_bound;
use crate::tariff::Tariff;

const FIXTURE: &str = include_str!("fixtures/python-corpus-20261127.json");

fn s(j: &Json, k: &str) -> String {
    j[k].as_str().unwrap_or_default().to_owned()
}

fn site(j: &Json) -> u32 {
    j.as_str()
        .and_then(|t| t.strip_prefix('L'))
        .and_then(|t| t.parse().ok())
        .expect("site L<n>")
}

fn ty(j: &Json) -> Ty {
    match j.as_str() {
        Some("U64") => Ty::Int(IntTy::U64),
        Some("I8") => Ty::Int(IntTy::I8),
        Some("bool") => Ty::Bool,
        _ => Ty::Str,
    }
}

fn int_ty(j: &Json) -> IntTy {
    if j.as_str() == Some("I8") {
        IntTy::I8
    } else {
        IntTy::U64
    }
}

fn key(j: &Json) -> Vec<KeyPart> {
    j.as_array()
        .expect("key")
        .iter()
        .map(|p| {
            p.as_str().map_or_else(
                || KeyPart::Ref(s(p, "ref")),
                |t| KeyPart::Text(t.to_owned()),
            )
        })
        .collect()
}

fn helper() -> Rc<Function> {
    let body = vec![
        Step {
            site: Site(1),
            name: "k".to_owned(),
            op: Op::Const(Value::U64(200)),
        },
        Step {
            site: Site(2),
            name: "r".to_owned(),
            op: Op::Arith(ArithOp::Mul, IntTy::U64, "p".to_owned(), "k".to_owned()),
        },
    ];
    Rc::new(Function {
        params: vec!["p".to_owned()],
        body: Region {
            steps: body,
            result: Some("r".to_owned()),
        },
    })
}

fn region(j: &Json, h: &Rc<Function>) -> Region {
    let steps = j["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .map(|x| step(x, h))
        .collect();
    Region {
        steps,
        result: j["result"].as_str().map(str::to_owned),
    }
}

fn step(j: &Json, h: &Rc<Function>) -> Step {
    let arith = |k: &str| match k {
        "add" => ArithOp::Add,
        "sub" => ArithOp::Sub,
        _ => ArithOp::Mul,
    };
    let cmp = |k: &str| match k {
        "lt" => CmpOp::Lt,
        "le" => CmpOp::Le,
        "eq" => CmpOp::Eq,
        _ => CmpOp::Ne,
    };
    let op = match j["op"].as_str().unwrap_or_default() {
        "const" => Op::Const(match ty(&j["ty"]) {
            Ty::Int(IntTy::U64) => Value::U64(j["value"].as_u64().expect("u64")),
            Ty::Int(IntTy::I8) => {
                Value::I8(i8::try_from(j["value"].as_i64().expect("i8")).expect("i8"))
            }
            Ty::Bool => Value::Bool(j["value"].as_bool().expect("bool")),
            Ty::Str => Value::Str(s(j, "value")),
            Ty::Bytes => panic!("the first-profile corpus has no Bytes constant"),
            Ty::Record => panic!("the first-profile corpus has no record constant"),
        }),
        "arith" => Op::Arith(arith(&s(j, "kind")), int_ty(&j["ty"]), s(j, "a"), s(j, "b")),
        "cmp" => Op::Cmp(cmp(&s(j, "kind")), s(j, "a"), s(j, "b")),
        "fail" => Op::Fail(s(j, "code")),
        "require" => Op::Require(s(j, "cond")),
        "read" => Op::Read(key(&j["key"]), ty(&j["ty"])),
        "has" => Op::Has(key(&j["key"])),
        "write" => Op::Write {
            key: key(&j["key"]),
            value: s(j, "value"),
            ty: ty(&j["ty"]),
            after: vec![],
        },
        "call" => Op::Call(
            Rc::clone(h),
            j["args"]
                .as_array()
                .expect("args")
                .iter()
                .map(|a| a.as_str().unwrap_or_default().to_owned())
                .collect(),
        ),
        "if" => Op::If(s(j, "cond"), region(&j["then"], h), region(&j["orelse"], h)),
        _ => Op::Loop {
            rounds: u32::try_from(j["rounds"].as_u64().expect("rounds")).expect("rounds"),
            index: s(j, "index"),
            body: region(&j["body"], h),
            fold: j["acc"].as_str().map(|acc| Fold {
                acc: acc.to_owned(),
                init: s(j, "init"),
            }),
        },
    };
    Step {
        site: Site(site(&j["site"])),
        name: j["name"].as_str().unwrap_or_default().to_owned(),
        op,
    }
}

fn python_occurrence(j: &Json) -> Occurrence {
    let code = match j[3].as_str().unwrap_or_default() {
        "require" => FailureCode::Require,
        "overflow" => FailureCode::Overflow,
        "missing" => FailureCode::Missing,
        "type" => FailureCode::WrongType,
        other => FailureCode::Declared(other.to_owned()),
    };
    let list = |v: &Json| v.as_array().expect("list").clone();
    let id = crate::observation::Identity {
        path: list(&j[1]).iter().map(|p| Site(site(p))).collect(),
        site: Site(site(&j[0])),
        iters: list(&j[2])
            .iter()
            .map(|i| u32::try_from(i.as_u64().expect("iter")).expect("iter"))
            .collect(),
    };
    Occurrence { id, code }
}

fn basis() -> MemoryBasis {
    memory(
        0,
        &[
            ("s/0", Ty::Int(IntTy::U64), Value::U64(0)),
            ("s/1", Ty::Int(IntTy::U64), Value::U64(250)),
            ("s/2", Ty::Int(IntTy::I8), Value::I8(-3)),
        ],
    )
}

/// Corpus statistics: (programs, value outcomes, failure outcomes, worst charge/bound in thousandths).
pub(crate) type Stats = (usize, usize, usize, u64);

fn check_one(name: &str, plan: &Program, py: &Json) -> Result<(bool, u64), String> {
    let bound = program_bound(plan, &Tariff::oracle_v1()).map_err(|e| format!("{name}: {e:?}"))?;
    let ctx = AdmittedContext::with_bound_unchecked(
        all_capabilities(),
        versions(),
        Tariff::oracle_v1(),
        bound.charge,
    );
    let mut schedules: Vec<Standard> = Standard::eight().into_iter().map(|(_, s)| s).collect();
    schedules.extend((100..106).map(Standard::Seeded));
    let inv = invocation(&[], 0);
    let runs: Vec<_> = schedules
        .iter_mut()
        .map(|sch| crate::evaluate(plan, &inv, &ctx, &basis(), &MemoryIntrinsics, sch))
        .collect();
    let first = runs.first().ok_or("no runs")?;
    if runs.iter().any(|r| r != first) {
        return Err(format!("{name} seed=20261127: schedules disagree"));
    }
    let (kind, failures) = match first.outcome() {
        Outcome::Value(v) => {
            // Python's successful value: an integer, or null for a region without a result.
            let py_value = py
                .get("value")
                .ok_or(format!("{name}: python value missing"))?;
            let agrees = match v {
                Value::Unit => py_value.is_null(),
                Value::U64(n) => py_value.as_u64() == Some(*n),
                Value::I8(n) => py_value.as_i64() == Some(i64::from(*n)),
                _ => false,
            };
            if !agrees {
                return Err(format!(
                    "{name}: rust value {v:?} differs from python {py_value}"
                ));
            }
            ("value", vec![])
        }
        Outcome::Failures(f) => ("failures", f.clone()),
        Outcome::Violation(v) => {
            return Err(format!("{name}: violation {v:?} (bound {})", bound.charge))
        }
    };
    if u64::try_from(failures.len()).unwrap_or(u64::MAX) > bound.failures {
        return Err(format!(
            "{name}: {} failures exceed F4 bound {}",
            failures.len(),
            bound.failures
        ));
    }
    let py_failures: Vec<Occurrence> = py["failures"]
        .as_array()
        .map(|a| a.iter().map(python_occurrence).collect())
        .unwrap_or_default();
    let py_view = (
        py["kind"].as_str().unwrap_or_default(),
        py["charge"].as_u64().unwrap_or(u64::MAX),
        py_failures,
    );
    if (kind, first.charge(), failures.clone()) != py_view {
        return Err(format!(
            "{name}: rust {:?} differs from python {py_view:?}",
            (kind, first.charge(), failures)
        ));
    }
    let ratio = first
        .charge()
        .checked_mul(1000)
        .and_then(|c| c.checked_div(bound.charge))
        .unwrap_or(0);
    Ok((kind == "value", ratio))
}

pub(crate) fn law_over_python_corpus() -> Result<Stats, String> {
    let doc: Json = serde_json::from_str(FIXTURE).map_err(|e| e.to_string())?;
    let h = helper();
    let mut stats: Stats = (0, 0, 0, 0);
    for entry in doc["programs"].as_array().ok_or("programs")? {
        let name = s(entry, "name");
        let plan = Program {
            name: name.clone(),
            params: vec![],
            body: region(&entry["body"], &h),
        };
        let (value, ratio) = check_one(&name, &plan, &entry["python_strict"])?;
        stats.0 += 1;
        if value {
            stats.1 += 1;
        } else {
            stats.2 += 1;
        }
        stats.3 = stats.3.max(ratio);
    }
    Ok(stats)
}

/// Witness form, for the fault suite.
pub(crate) fn corpus_law() -> Result<(), String> {
    law_over_python_corpus().map(|_| ())
}

#[test]
fn every_schedule_agrees_with_python_and_stays_within_the_bound() {
    let (programs, values, failures, worst) = law_over_python_corpus().expect("corpus law");
    eprintln!("corpus seed=20261127 programs={programs} values={values} failures={failures} worst charge/bound={}.{:03}", worst / 1000, worst % 1000);
    assert_eq!(programs, 300);
    assert!(
        values > 30 && failures > 30,
        "corpus is classified: {values} values, {failures} failures"
    );
}
