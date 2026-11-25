"""Cost vectors, ceilings and the cited cost constants this model charges.

Every constant names its source. "v2" is the shared-read schedule of the current
compiler (crates/amblicit-syntax/src/target_ir/fold_work.rs and
fold_work/shared_reads.rs at 08d758c2); "Echo" is
crates/echo-wesley-gen/src/provider_effect_costs.rs and
crates/warp-core/src/edict_pure/identity.rs on Echo branch feat/effect-programs-v2;
"Ambyte" is docs/design/ambyte-language.md, "Cost schedule".
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Dict, Tuple, Union

DIMS = ("steps", "read", "built")

# Echo frame ceilings (design note, "Why the language has to change").
CEILINGS = {"steps": 1_048_576, "read": 67_108_864, "built": 16_777_216}


@dataclass
class Cost:
    """Steps, read bytes and built bytes. Built bytes are counted against the write ceiling."""

    steps: int = 0
    read: int = 0
    built: int = 0

    def get(self, dim: str) -> int:
        return int(getattr(self, dim))

    def add(self, other: "Cost") -> "Cost":
        return Cost(self.steps + other.steps, self.read + other.read, self.built + other.built)


# ---- v2 shared-read rules (fold_work.rs Value/Cost, shared_reads.rs shared_own) ----
CELL_BYTES = 64  # Value::CELL = { cells: 1, bytes: 64 }
OWN_STEP = 1  # Local, Field, If, Match, Fold, Call, Fail: Cost::steps(1)
VARIANT_CELLS = 6  # Variant shell: CELL + { cells: 6, bytes: 399 + len(ty) + len(case) }
VARIANT_BYTES = 399
FOLD_ROUND = 1  # reachable.rs fold_reach: per_round = step + Cost::steps(1)
# A local read is CoreExpr::Local, one step in v2. It is charged only by constructs the
# Ambyte table does not list (records, lists, `if`, calls); the table's rows include their
# operand and literal reads in their own step (reference, "Cost rules").
LOCAL_READ = 1


def record_shell(field_names: Tuple[str, ...]) -> Cost:
    """v2 Record build: CELL + per field (1 cell, 64 + key length); steps = cells + 1."""
    cells = 1 + len(field_names)
    nbytes = CELL_BYTES + sum(CELL_BYTES + len(k) for k in field_names)
    return Cost(steps=cells + 1, built=nbytes)


def list_shell(items: int) -> Cost:
    """v2 List build / list append shell: CELL + items cells; steps = cells + 1."""
    return Cost(steps=items + 2, built=CELL_BYTES * (1 + items))


def v2_value(ty: "PType") -> Tuple[int, int]:
    """(cells, bytes) of a v2 value at its declared maximum (fold_work.rs `value_type`)."""
    if ty in ("word", "bool"):
        return 1, CELL_BYTES
    assert isinstance(ty, tuple)
    if ty[0] == "bytes":
        return 1, CELL_BYTES + int(ty[1])  # type: ignore[call-overload]
    if ty[0] == "list":
        c, b = v2_value(ty[1])  # type: ignore[arg-type]
        mx = int(ty[2])  # type: ignore[call-overload]
        return 1 + c * mx, CELL_BYTES + b * mx
    if ty[0] == "record":
        cells, nbytes = 1, CELL_BYTES
        for name, fty in ty[1]:  # type: ignore[union-attr]
            c, b = v2_value(fty)
            cells, nbytes = cells + c + 1, nbytes + b + CELL_BYTES + len(name)
        return cells, nbytes
    raise ValueError(f"unknown program type {ty!r}")


def foreign_copy(ty: "PType") -> "Cost":
    """shared_reads.rs `shared_foreign_copies`: each argument's value evaluation, cells + 1 steps."""
    cells, nbytes = v2_value(ty)
    return Cost(steps=cells + 1, built=nbytes)


def scalar_value() -> Cost:
    """v2 Int/Bool constant or fresh integer: Value::CELL.evaluation()."""
    return Cost(steps=2, built=CELL_BYTES)


# ---- Echo's provider shape (echo-edict-provider-lowerer source_functions.rs `shape`) ----
# A program type is "word", "bool", "view", ("bytes", max), ("list", item, max),
# ("record", ((name, type), ...)) or ("opt", item).
PType = Union[str, Tuple[object, ...]]


def shape(ty: PType) -> Tuple[int, int, int]:
    """(copy steps, copy bytes, validations) of a value at its declared maximum."""
    if ty in ("word", "bool", "view"):
        # A view occupies one cell "exactly as a scalar does" (Ambyte, "Where a view can be held").
        return 1, 64, 1
    assert isinstance(ty, tuple)
    kind = ty[0]
    if kind == "bytes":
        mx = int(ty[1])  # type: ignore[arg-type]
        return 1, mx + 64, 1
    if kind == "list":
        s, b, v = shape(ty[1])  # type: ignore[arg-type]
        mx = int(ty[2])  # type: ignore[arg-type]
        return 1 + s * mx, 64 + b * mx, 1 + v * mx
    if kind == "opt":
        s, b, v = shape(ty[1])  # type: ignore[arg-type]
        return s + 1, b + 64, v + 1
    if kind == "record":
        steps, nbytes, checks = 1, 64, 1
        for name, fty in ty[1]:  # type: ignore[union-attr]
            s, b, v = shape(fty)
            steps += s + 1
            nbytes += b + 64 + len(name)
            checks += v
        return steps, nbytes, checks
    raise ValueError(f"unknown program type {ty!r}")


ID = ("bytes", 32)

# ---- Echo effect templates (provider_effect_costs.rs effect_cost_rule) ----
WRITE_BASE_BYTES = 64 + 280  # ensure-node/edge, replace-atom/edge: bytes c(64 + 280)
ATOM_READ_BYTES = 448  # node-atom-read: 2 * bytesMax + 448
OUTGOING_SCAN_BYTES = 256  # outgoing-edge-read: maxEdgeScans * 256
OUTGOING_BYTES = 384
CLOSURE_SCAN_BYTES = 256
CLOSURE_NODE_BYTES = 64 + 384  # per node: atom, 64, copy(node), atom, 384
CLOSURE_FIXED_BYTES = 256
CLOSURE_RANGE_BYTES = 384

# ---- Echo identity intrinsics (identity.rs module doc and constants) ----
# Echo charges the atom per BYTE ("71 steps, one per atom byte and 67 per edge"); the
# Ambyte note charges an identity intrinsic on a view per WORD. The model follows the note
# and reports the per-byte figure as a sensitivity (Machine.hash_per_byte).
CONTENT_ADDRESS_STEPS = 71
CONTENT_ADDRESS_EDGE_STEPS = 67
CONTENT_ADDRESS_BYTES = 96  # "96 bytes of storage and 64 per edge"
CONTENT_ADDRESS_EDGE_BYTES = 64
CONTENT_EDGE_ID_STEPS = 70  # "contentEdgeId: 70 steps and 96 bytes"
SLOT_EDGE_ID_STEPS = 69
ATTACHMENT_DIGEST_STEPS = 68  # "68 steps, one per atom byte; 96 bytes"
IDENTITY_BYTES = 96

Breakdown = Dict[str, Cost]
