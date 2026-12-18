"""Export the Python oracle's 300-program corpus (seed 20261127) and its strict observations as canonical JSON."""
import json, sys
sys.path.insert(0, sys.argv[1])
from ambyte_oracle import ir
from ambyte_oracle.evaluator import evaluate
from ambyte_oracle.schedules import source_order
from tests.test_properties import corpus, BASIS, CORPUS_SEED

def key(k): return [p if isinstance(p, str) else {"ref": p.name} for p in k]
def region(r): return {"steps": [step(s) for s in r.steps], "result": r.result}
def step(s):
    t = type(s).__name__.lower(); d = {"op": t, "site": s.site}
    if t == "const": d.update(name=s.name, ty=s.ty, value=s.value)
    elif t in ("arith", "cmp"): d.update(name=s.name, kind=s.op, a=s.a, b=s.b, **({"ty": s.ty} if t == "arith" else {}))
    elif t == "fail": d.update(name=s.name, code=s.code)
    elif t == "require": d.update(cond=s.cond)
    elif t == "read": assert s.space == "slot"; d.update(name=s.name, key=key(s.key), ty=s.ty)
    elif t == "has": d.update(name=s.name, key=key(s.key))
    elif t == "write": assert not s.after; d.update(name=s.name, key=key(s.key), value=s.value, ty=s.ty)
    elif t == "call": assert s.fn.name == "h"; d.update(name=s.name, args=list(s.args))
    elif t == "if": d.update(name=s.name, cond=s.cond, then=region(s.then), orelse=region(s.orelse))
    elif t == "loop": d.update(name=s.name, rounds=s.rounds, index=s.index, body=region(s.body), acc=s.acc, init=s.init)
    else: raise ValueError(t)
    return d
out = []
for p in corpus():
    obs = evaluate(p, BASIS, {}, source_order)
    o = {"kind": obs.outcome[0], "charge": obs.charge}
    if obs.outcome[0] == "value": assert obs.outcome[1] is None or type(obs.outcome[1]) is int; o["value"] = obs.outcome[1]
    if obs.outcome[0] == "failures": o["failures"] = [[x.site, list(x.path), list(x.iters), x.code] for x in obs.outcome[1]]
    out.append({"name": p.name, "body": region(p.body), "python_strict": o})
json.dump({"seed": CORPUS_SEED, "programs": out}, sys.stdout, sort_keys=True, separators=(",", ":"))
