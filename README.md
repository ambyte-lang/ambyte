
# Ambyte

**Use only as declared.**

A programming language with explicit authority, bounded execution, and deterministic semantics.

> **ambit** (n.): the scope, extent, or bounds of something.  
> **Ambyte** (n.): computation within declared bounds.

## Why Ambyte?

General-purpose programming languages make computation easy to express, but its boundaries difficult to establish.

What may a program observe? What may it change? How much work may it perform? How can it fail?

These questions are often left to conventions, code reviews, and runtime safeguards. Ambient I/O, randomness, wall-clock time, platform-dependent floating point, nondeterministic scheduling, hardware variance, undefined behavior, hidden state, and unbounded work make guarantees difficult to establish after the fact.

Ambyte makes authority, bounds, effects, and failures explicit parts of the computational contract. Constraints are checked statically wherever possible and enforced at execution boundaries.

**A computation may do only what it declares.**

Originally conceived for deterministic execution in [Echo](https://github.com/flyingrobots/echo), Ambyte is built for environments where what code is *allowed* to do matters as much as what it computes: deterministic simulations, auditable workflows, distributed systems, and autonomous software.

## A taste of Ambyte

Even a simple greeting has a contract.

This example imports a **lawpack** — a versioned, content-addressed dependency that supplies the operational profile and computational budget used by the program.

```graphql
package examples.hello@1;

use lawpack hello.rules@1 digest "sha256:..." as hello;

type HelloInput = {
  name: String<max=256>,
};

type HelloReading = {
  message: String<max=512>,
};

intent sayHello(input: HelloInput)
  returns HelloReading
  profile hello.readOnly
  basis none
  budget <= hello.tinyBudget
  where input.name != ""
{
  let message = "hello, " + input.name;
  return { message };
}
```

The computation declares its boundaries before expressing its behavior:

- **Dependencies:** Content hashes pin lawpacks to exact versions of their contents.
- **Data:** Bounded types establish limits on representable values.
- **Authority:** The operational profile declares permitted effects.
- **Basis:** The computation requires no external state or historical context.
- **Cost:** An explicit budget limits permitted computational work.
- **Preconditions:** The input must satisfy the declared contract.

These are not comments describing what the author promises to do. They are part of the contract against which the computation is checked.

Nothing in that greeting relies on ambient authority.

[Explore the complete example →](https://github.com/ambyte-lang/ambyte/blob/main/fixtures/lang/bounds/bounded-hello.ambyte)

## The four dimensions of computation

Ambyte's vision is to make four dimensions of computation explicit.

### Authority

*What am I allowed to do?*

Computation operates within explicitly granted permissions. Writing code does not grant the authority to execute its effects.

### State

*What may I observe or change?*

State dependencies and permitted mutations are explicit, making the boundaries of a computation's footprint visible before it runs.

### History

*What was true, and when?*

Historical observations should be reproducible, grounded in identifiable versions of state, and supported by verifiable evidence.

### Possibility

*What would happen if?*

Explore alternative outcomes without changing authoritative state.

## Where we are today

Ambyte currently includes a working compiler, bounded types, typed failures, digest-locked lawpacks, canonical intermediate representations, target lowering, and independent reference models.

Historical observations, counterfactual computation, and broader runtime conformance remain active areas of development.

## Built for humans and machines

As software becomes increasingly autonomous, knowing who authored a program is no substitute for knowing what that program is permitted to do.

Rather than restricting agents to a fixed catalog of pre-approved tools, Ambyte is designed to let them author new computations within explicitly declared contracts. Those computations can be independently checked and admitted under the runtime's governing rules.

**Agents can invent new tools without inventing new authority.**

The same rules apply whether the author is a human, an agent, or another program.

## Explore

Ambyte sits within a broader ecosystem of specifications, execution engines, and protocols.

| Resource | Role |
| --- | --- |
| [Ambyte](https://github.com/ambyte-lang/ambyte) | The language, compiler, specifications, and reference models. |
| [Language specification](https://github.com/ambyte-lang/ambyte/blob/main/docs/SPEC_edict-language-v1.md) | The semantics and invariants behind the language. |
| [Roadmap](https://github.com/ambyte-lang/ambyte/blob/main/ROADMAP.md) | Where we are and where we're going. |
| [Echo](https://github.com/flyingrobots/echo) | A deterministic execution engine and an Ambyte target. |
| [Continuum](https://github.com/flyingrobots/continuum) | A protocol governing computation and its settlement. |

## Come build with us

Ambyte is experimental, open-source, and under active development.

If you care about programming languages, formal methods, deterministic execution, distributed systems, or the future of autonomous software, we'd love to build with you.

Bring your questions. Bring your ideas. Challenge our assumptions.

You don't need a research background to participate.

**Curiosity is enough.**

[Contribute](https://github.com/ambyte-lang/ambyte/blob/main/CONTRIBUTING.md) · [Open an issue](https://github.com/ambyte-lang/ambyte/issues)

---

**Declare your intent. Bound your computation. Justify your effects.**

*Apache 2.0 · Part of the [Continuum](https://github.com/flyingrobots/continuum) project.*
