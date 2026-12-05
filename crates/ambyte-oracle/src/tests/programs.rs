//! The witness plans of the contract's Table 14 and the prototype's extra cases.

use std::rc::Rc;

use super::{n, program, region, step, text, var};
use crate::ir::{ArithOp, CmpOp, Function, IntTy, Op, Program, Ty, Value};

const U64: Ty = Ty::Int(IntTy::U64);

fn c(v: u64) -> Op {
    Op::Const(Value::U64(v))
}

fn add(ty: IntTy, a: &str, b: &str) -> Op {
    Op::Arith(ArithOp::Add, ty, n(a), n(b))
}

/// W1: `a = fail(A); b = fail(B)`.
pub(crate) fn w1() -> Program {
    program(
        "w1",
        &[],
        region(
            vec![
                step(1, "a", Op::Fail(n("A"))),
                step(2, "b", Op::Fail(n("B"))),
            ],
            Some("b"),
        ),
    )
}

/// W2: `unused = fail(A); result = 1`.
pub(crate) fn w2() -> Program {
    program(
        "w2",
        &[],
        region(
            vec![step(1, "unused", Op::Fail(n("A"))), step(2, "result", c(1))],
            Some("result"),
        ),
    )
}

/// W3: `require i < len; v = buf[i]`.
pub(crate) fn w3() -> Program {
    let body = vec![
        step(1, "ok", Op::Cmp(CmpOp::Lt, n("i"), n("len"))),
        step(2, "", Op::Require(n("ok"))),
        step(3, "v", Op::Read(vec![text("buf/"), var("i")], U64)),
    ];
    program("w3", &["i", "len"], region(body, Some("v")))
}

/// W4: `if c then fail(A) else 1`, with `c` false.
pub(crate) fn w4() -> Program {
    let then = region(vec![step(3, "a", Op::Fail(n("A")))], Some("a"));
    let orelse = region(vec![step(4, "one", c(1))], Some("one"));
    let body = vec![
        step(1, "c", Op::Const(Value::Bool(false))),
        step(2, "r", Op::If(n("c"), then, orelse)),
    ];
    program("w4", &[], region(body, Some("r")))
}

/// W5: a loop of 3 rounds whose body fails unless `i == 1`.
pub(crate) fn w5() -> Program {
    let then = region(vec![step(5, "f", Op::Fail(n("E")))], Some("f"));
    let orelse = region(vec![step(6, "z", c(0))], Some("z"));
    let body = region(
        vec![
            step(2, "k", c(1)),
            step(3, "c", Op::Cmp(CmpOp::Ne, n("i"), n("k"))),
            step(4, "x", Op::If(n("c"), then, orelse)),
        ],
        Some("x"),
    );
    let lp = Op::Loop {
        rounds: 3,
        index: n("i"),
        body,
        fold: None,
    };
    program("w5", &[], region(vec![step(1, "xs", lp)], Some("xs")))
}

/// W5b: one failing function called from two sites.
pub(crate) fn w5b() -> Program {
    let failer = Rc::new(Function {
        params: vec![n("x")],
        body: region(vec![step(1, "f", Op::Fail(n("E")))], Some("f")),
    });
    let body = vec![
        step(1, "a", c(0)),
        step(2, "p", Op::Call(Rc::clone(&failer), vec![n("a")])),
        step(3, "q", Op::Call(failer, vec![n("a")])),
    ];
    program("w5b", &[], region(body, Some("q")))
}

fn leaves() -> Vec<crate::ir::Step> {
    vec![
        step(1, "a", Op::Const(Value::I8(127))),
        step(2, "b", Op::Const(Value::I8(1))),
        step(3, "c", Op::Const(Value::I8(-1))),
    ]
}

/// Listing 2 left: `(127 + 1) + (-1)` at I8.
pub(crate) fn group_left() -> Program {
    let mut s = leaves();
    s.extend([
        step(4, "ab", add(IntTy::I8, "a", "b")),
        step(5, "r", add(IntTy::I8, "ab", "c")),
    ]);
    program("group-left", &[], region(s, Some("r")))
}

/// Listing 2 right: `127 + (1 + (-1))` at I8.
pub(crate) fn group_right() -> Program {
    let mut s = leaves();
    s.extend([
        step(4, "bc", add(IntTy::I8, "b", "c")),
        step(5, "r", add(IntTy::I8, "a", "bc")),
    ]);
    program("group-right", &[], region(s, Some("r")))
}

/// W6: read `mine` and `other`, require `(mine + 1) + other < 11`, write `mine + 1`.
pub(crate) fn bump(mine: &str, other: &str) -> Program {
    let body = vec![
        step(1, "m", Op::Read(vec![text(mine)], U64)),
        step(2, "o", Op::Read(vec![text(other)], U64)),
        step(3, "one", c(1)),
        step(4, "m1", add(IntTy::U64, "m", "one")),
        step(5, "s", add(IntTy::U64, "m1", "o")),
        step(6, "lim", c(11)),
        step(7, "ok", Op::Cmp(CmpOp::Lt, n("s"), n("lim"))),
        step(8, "", Op::Require(n("ok"))),
        step(
            9,
            "w",
            Op::Write {
                key: vec![text(mine)],
                value: n("m1"),
                ty: U64,
                after: vec![],
            },
        ),
    ];
    program(&format!("bump-{mine}"), &[], region(body, Some("m1")))
}

/// W7: write 80 slots `prefix/i`: 80 patch operations.
pub(crate) fn fill80() -> Program {
    fill(80)
}

/// Write `rounds` slots `prefix/i`.
pub(crate) fn fill(rounds: u32) -> Program {
    let key = vec![var("prefix"), text("/"), var("i")];
    let body = region(
        vec![
            step(2, "one", c(1)),
            step(
                3,
                "w",
                Op::Write {
                    key,
                    value: n("one"),
                    ty: U64,
                    after: vec![],
                },
            ),
        ],
        Some("w"),
    );
    let lp = Op::Loop {
        rounds,
        index: n("i"),
        body,
        fold: None,
    };
    program(
        &format!("fill{rounds}"),
        &["prefix"],
        region(vec![step(1, "ws", lp)], None),
    )
}

/// W8: an edit of buffer `buf`: bump its head, then replace its text.
pub(crate) fn edit() -> Program {
    let body = vec![
        step(1, "h", Op::Read(vec![text("buf/head")], U64)),
        step(2, "one", c(1)),
        step(3, "h1", add(IntTy::U64, "h", "one")),
        step(
            4,
            "w1",
            Op::Write {
                key: vec![text("buf/head")],
                value: n("h1"),
                ty: U64,
                after: vec![],
            },
        ),
        step(
            5,
            "w2",
            Op::Write {
                key: vec![text("buf/text")],
                value: n("text"),
                ty: Ty::Str,
                after: vec![n("w1")],
            },
        ),
    ];
    program("edit", &["text"], region(body, Some("h1")))
}

/// New: two writes to one slot, ordered by an effect edge. Both are proposed; settlement refuses them.
pub(crate) fn double_write() -> Program {
    let body = vec![
        step(1, "one", c(1)),
        step(2, "two", c(2)),
        step(
            3,
            "w1",
            Op::Write {
                key: vec![text("X")],
                value: n("one"),
                ty: U64,
                after: vec![],
            },
        ),
        step(
            4,
            "w2",
            Op::Write {
                key: vec![text("X")],
                value: n("two"),
                ty: U64,
                after: vec![n("w1")],
            },
        ),
    ];
    program("double-write", &[], region(body, Some("w2")))
}

/// One write of 1 to slot `X`.
pub(crate) fn set_x() -> Program {
    let body = vec![
        step(1, "one", c(1)),
        step(
            2,
            "w",
            Op::Write {
                key: vec![text("X")],
                value: n("one"),
                ty: U64,
                after: vec![],
            },
        ),
    ];
    program("set-x", &[], region(body, Some("w")))
}
