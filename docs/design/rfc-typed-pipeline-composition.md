---
title: "Ambyte RFC: Typed Pipeline Composition"
summary: "Compose separately verified pure operations without importing their source or recompiling their executables."
type: rfc
status: accepted
edition: "Editor’s Edition"
accepted: 2026-12-17
related: [adr-typed-pipeline-composition.md]
visibility: public
created: 2026-12-16
audience: Ambyte, Echo and Desk maintainers
---

# Typed Pipeline Composition

**Editor’s Edition · Accepted for experimentation on December 17, 2026**

A UTF-8 validator returns `false` for an invalid byte. A classifier can use that answer to route the input for review. If the validator runs out of steps, the classifier has no answer to act on. A pipeline must preserve that distinction even when different authors built the stages and the person connecting them cannot read either implementation.

**Decision.** Ambyte will explore linear composition of independently verified, pure operations over bounded values. The [acceptance ADR](adr-typed-pipeline-composition.md) authorizes the first experiment only. A verifier must establish what crosses the connection from the two releases without fetching stage source, rebuilding either stage or trusting a catalog description.

The proposed language gives that connection a name and a reusable public interface. Sections 2–8 describe the candidate design. Section 9 separates the immediate experiment from the eventual Desk RFC 0006 conformance gates. No syntax, digest domain, tariff or wire version is reserved by this decision.

## Contents

- [1. Two different kinds of composition](#1-two-different-kinds-of-composition)
- [2. First executable example](#2-first-executable-example)
- [3. Bind the public contract to the executable](#3-bind-the-public-contract-to-the-executable)
- [4. Typing a connection](#4-typing-a-connection)
- [5. Evaluation and failure](#5-evaluation-and-failure)
- [6. Whole-pipeline bounds](#6-whole-pipeline-bounds)
- [7. Reusing the composition](#7-reusing-the-composition)
- [8. Implementation boundaries](#8-implementation-boundaries)
- [9. Conformance and adoption](#9-conformance-and-adoption)
- [10. Decision summary](#10-decision-summary)
- [References and evidence limits](#references-and-evidence-limits)
- [Appendices](#appendices)

## 1. Two different kinds of composition

A source author who controls both implementations can import pure functions with [Ambyte’s existing module mechanism][language]. The compiler authenticates the source closure and builds a new executable. That is still the simplest option when source is available.

This RFC addresses the other case. The unit of reuse is a selected operation in an already verified artifact. The caller must be able to compile the connection using a public interface and its authenticated bindings. A trusted verifier may inspect executable bytes. The composer needs neither source access nor the authority to inspect private implementation evidence.

| Mechanism | Resolved at build time | Produced by the build |
| --- | --- | --- |
| Existing source module import | Exact source closure and compiler facts | New executable containing linked meaning |
| RFC 0005 direct execution | Nothing new | Existing operation invoked on new arguments |
| Proposed operation import | Pinned public contracts and evidence references | Pipeline artifact plus separate verification evidence |

_Table 1.1. Source linking, direct invocation and operation composition resolve different inputs._

Keep the existing `ImportedIntent` refusal. An executable entry has a public result, a failure contract, a cost and a use boundary. Importing its body as an ordinary function would bypass the problem we need to solve.

### Relationship to existing contracts

| Existing owner | Constraint on this proposal |
| --- | --- |
| [Ambyte Core semantics, §§2–5][core] | A Core plan already means a body of regions and steps. The proposed pipeline artifact references operations. It adds no Core opcode and cannot silently change the meaning of an existing plan. |
| [Result projections][projection] | A pipe carries the public projected success value. Internal registers, observer state and provider-specific intermediate results are inaccessible. |
| [Target Profile ABI draft][target] | Under this proposal a target must declare support for pipeline checking and evaluation. The first experiment requires one exact compatible target and cost schedule. |
| [Contract bundles][bundle] | Preserve available semantic and release identities. Neither an unqualified bundle digest nor a catalog label selects a particular operation and its evidence. |
| [Admission checks][admission] | Ambyte checks artifact semantics. Current authority, withdrawal and admission decisions remain with the receiving system. |
| [Echo pure evaluator][pure] | The evaluator requires an independently authorized expected package identity. Pure evaluation alone creates no admission, tick, settlement or causal receipt. |

_Table 1.2. Existing contracts constrain what a pipeline may interpret or execute._

## 2. First executable example

Desk’s Gate 0 packet reports that a pinned Echo consumer evaluated a compiler-produced UTF-8 operation. Its input contains a byte string under `bytes`. Its result contains a Boolean under `valid`. Use that operation as the candidate first stage. Build the second stage independently, before beginning the composition trial.

| Stage | Input | Public success value |
| --- | --- | --- |
| Validate | Bounded byte record approved by the fixture | Validation record carrying `valid: Bool` |
| Classify | The exact accepted validation contract | Routing record carrying `sendToReview: Bool`, equal to the negation of `valid` |

_Table 2.1. The validator and classifier exchange a bounded public success value._

The classification is deliberately small. A false answer from Validate is a successful value. A step-limit refusal from Validate must prevent Classify from running. A single Boolean distinguishes ordinary negative data from failed execution.

### Proposed spelling

```text
package desk.example.route_text@1;

use tool text.utf8@1 digest "<validator binding>" as utf8;
use tool desk.classify@1 digest "<classifier binding>" as classify;

pipeline routeText(input: utf8.Input) returns classify.Output
  budget <= 2000
{
  return input |> utf8.validate |> classify.route;
}
```

_Listing 2.1. Illustrative syntax composes two pinned operations in left-to-right order._

The aliases, exported selectors, contract names and budget above are illustrative. The quoted placeholders are not valid pins. The example does not claim that today’s fixture exports these names or fits this budget. Before freezing a fixture, derive its actual interface from verified evidence and use the checked bound. If the old package lacks sufficient public interface evidence, record the gap and build two dedicated test stages.

The connecting author writes neither stage body. The compiler never invokes a stage to infer its type. The binding selects exactly one operation. The suffix after an alias must name that operation. It cannot redirect execution to another entry in the same package.

### Narrow grammar for the experiment

```ebnf
tool-import   = "use" "tool" package-ref "digest" digest-literal "as" alias ";" ;
pipeline      = "pipeline" name "(" name ":" public-type ")"
                "returns" public-type "budget" "<=" unsigned
                "{" "return" name "|>" stage { "|>" stage } ";" "}" ;
stage         = alias "." operation-name ;
public-type   = alias "." exported-type-name ;
```

_Listing 2.2. The proposed grammar keeps the first experiment linear._

Reuse the language’s package, identifier and digest spelling rules. The proposed unsigned literal denotes a finite semantic ceiling in the selected profile’s units. Its exact spelling should follow the owning budget grammar before standardization. Operational resource limits remain separate.

The pilot permits one pipeline entry, one named parameter and one direct chain per build. The returned expression begins with that parameter. The checker rejects empty chains, unused imports, ambiguous aliases, floating versions and unresolved selectors. One stage is legal and useful as an identity control. A stage may appear more than once. No arbitrary expressions, branching, implicit field unpacking, dynamic names, retries or iteration occur in the pipeline body.

## 3. Bind the public contract to the executable

A catalog can help authors find tools. Its description cannot establish what the selected bytes do. For each import the verifier must establish the following facts from authenticated artifacts or independently checked derivations.

| Required fact | Why it matters |
| --- | --- |
| Exact release or equivalent locked subject, operation coordinate and executable digest | Select one implementation and entry unambiguously. |
| Public input identity, result projection identity, output identity and codec | Establish the value that crosses the edge. |
| Type definitions, nominal origins, bounds and declared failures | Rule out incompatible consumers and preserve failures. |
| Target profile, verifier rules, tariff and closure dependencies | Give every stage a common interpretation. |
| Proven pure execution class and checked resource bounds | Exclude hidden reads, effects, unbounded work and unknown behavior. |
| Accepted verification evidence tied to the exact package | Prevent substitution of a valid report for another operation. |

_Table 3.1. The operation binding identifies the package, public interface and verification evidence._

Use existing identities wherever they already bind these facts. The proposed import digest pins an immutable binding to the selected operation. A release digest with an explicit operation selector suffices only when its authenticated closure resolves every required fact uniquely. Otherwise the prototype must specify a canonical binding record and obtain review of its digest domain. A missing fact blocks eligibility. An agent-authored JSON declaration cannot fill the gap.

**Separate integrity from trust.** Recomputing a digest proves correspondence to bytes. It cannot establish that those bytes are the release the caller was authorized to use. The verifier obtains trusted release expectations independently of the supplied package/report pair. The runner checks the exact verified bytes again at use or consumes a protected immutable handle to them.

### What is hashed

1. The pipeline’s semantic description binds the versioned profile, entry signature, ordered sequence of operation identities, edge contracts, failure rules, accounting schedule and ceiling. Repeated occurrences stay repeated.
2. The release evidence additionally binds exact source and build provenance, selected releases, package/report references and verification inputs. Preserve the existing distinction between semantic and release identities.
3. Invocation evidence binds the selected verified release to a particular call, input, active policy and outcome. A caller’s grant, arguments and session memory never become part of a reusable tool.

The candidate encoding uses canonical CBOR under a separately reviewed version. Keep signatures, verifier acceptance of the pipeline and the artifact’s own digest outside its preimage. Reject duplicate keys, unknown mandatory versions and noncanonical encodings. Import order and alias changes alone must leave semantic identity unchanged. Reordering two distinct stages must change it even if the sample outputs agree. No new hash domain is registered by this draft.

## 4. Typing a connection

Write a verified operation as `f : A → B ! F`, where F denotes its declared language failures. Let `B ⊑ C` mean every successful public B value has an authorized, lossless representation accepted by C under the selected profile.

```text
f : A → B ! F       g : C → D ! G       B ⊑ C
--------------------------------------------------
f |> g : A → D ! (at(1, F) ∪ at(2, G))
```

_Listing 4.1. A stage boundary connects a projected public output to an input contract._

The same check applies at the pipeline input and declared result. The checker must establish it for the full permitted value domain. A successful dry run cannot discharge this obligation.

**Pilot rule.** Require exact public type identity and codec agreement. Resolve transparent aliases using the language rules. Preserve nominal ownership. Equal field names do not equate independently authored nominal records. A later profile may admit proven widening, such as a bounded byte string of at most 15 bytes flowing into a 16-byte slot. Do not add structural subtyping to make a fixture pass.

| Connection | Pilot decision |
| --- | --- |
| Same shared validation type and canonical codec | Accept if all other obligations pass |
| Two independently owned records named Validation | Refuse unless existing type rules establish identity |
| Output may contain 16 bytes, consumer accepts 15 | Refuse even if test inputs are short |
| Source says bytes, consumer expects UTF-8 text | Require an explicit checked conversion |
| Consumer wants a private implementation field | Refuse |
| Target cannot verify the projected output | Refuse before evaluation |

_Table 4.1. Exact identity and bounds determine which connections the pilot accepts._

An adapter is another named, verified stage with its own charge and failure behavior. No silent coercion, field dropping, truncation, fallback value or success-to-error conversion.

### A mandatory test of meaning

A task selector returns zero blockers. Can the release report say that no blockers exist? That depends on what the selector examined. The SDK must carry the scope, basis and evidence of coverage required for the claim. The verifier checks the connection. The application checks whether the evidence warrants the conclusion.

Use an independent fixture inventory and a fixed basis. The following controls are required for domain acceptance.

| Source presented to the selector | Permitted downstream conclusion |
| --- | --- |
| Complete inventory, independently established as empty | No blockers in the stated inventory at that basis. |
| Empty page with a known blocker on an omitted page | No blockers on this page. Overall readiness remains unresolved. |
| Partial page relabeled complete without supporting evidence | Refuse the inventory-wide conclusion and identify the missing support. |

_Table 4.2. Identical empty row sets can support different conclusions._

Fail the domain test if grouping erases coverage or the report promotes a partial result to global clearance. A link may pass the type checker in all three cases. A passing compiler check cannot override a failed domain test.

## 5. Evaluation and failure

```mermaid
flowchart TD
    A["Resolve exact stage closure"] --> V["Verify bindings, types and bounds"]
    V --> H["Check current use policy"]
    H --> S["Evaluate next pure stage"]
    S -->|Public success| E["Validate projected value"]
    E -->|More stages| S
    E -->|Last stage| R["Return final value and accounting"]
    S -->|Failure or stop| F["Preserve cause and stop"]
    E -->|Contract violation| F
```

_Figure 5.1. Invalid UTF-8 reaches the classifier as a successful value, while budget refusal stops execution._

Resolve and verify the full chain before evaluating the first stage. Preflight the current caller’s authority for the composition and every underlying use. At each handoff enforce the receiving host’s validity and withdrawal rules. Define the policy cut or use a host-owned use lease. If continued authorization cannot be established, stop before the next operation. No authority flows through a value.

Evaluate from left to right. Pass exactly one complete public value across each edge. A stage starts at most once per occurrence in an attempt. Displaying or retaining an intermediate value requires a separate disclosure decision. A caller may be allowed to use a transformation without seeing its inputs or intermediate results.

| Disposition | Observable behavior |
| --- | --- |
| Success | Validate the final projected value and release it under current disclosure policy. |
| Language failure | Preserve the failing stage’s ordered failure occurrences and primary failure. Prefix locations with its occurrence path. No downstream evaluation. |
| Host obstruction | Report the owning host’s reason. Preserve any earlier permitted evidence. Do not synthesize a language failure. |
| Infrastructure interruption | The attempt is incomplete. No authoritative partial value or invented success. Re-evaluation is a new attempt. |
| Invariant violation | Stop, withhold output and preserve diagnostics. Apply the owning host’s violation rules if a settlement unit exists. |

_Table 5.1. Each outcome preserves the stage’s original failure or success semantics._

The earliest failing stage determines the pipeline failure because subsequent stages are never activated. Inside that stage the [Core observation and failure rules][core] still apply. No internal failure list may be shortened to a generic “pipe failed.” A profile lacking faithful failure transport must refuse the affected operation.

A pure host evaluation is outside settlement. A successful private result does not justify a commit claim. Any future integration with settlement must follow the [one-admission-path decisions][decisions], including the distinction between a pure evaluation and a receipt-bearing commit with no effects.

## 6. Whole-pipeline bounds

The target defines one compatible tariff and a deterministic edge cost for the public representation. Let Uᵢ bound stage i, Eᵢ bound the connection from i to i+1, and K bound the profile’s entry and exit work. Under the proposed profile:

$$
U_{pipe} = K + \sum_{i=1}^{n} U_i + \sum_{i=1}^{n-1} E_i
$$

For every completed conforming evaluation require actual semantic charge C ≤ Uₚᵢₚₑ ≤ declared budget B. The compiler computes the bound. An independent verifier recomputes it from checked stage contracts. The evaluator records actual charge, including work before a language failure. Unvisited stages consume no actual stage charge. Include the worst failure path in the bound.

The profile must specify which boundary work belongs to each term exactly once. Do not add two unrelated step counters and call the sum an Ambyte tariff. Where a legacy evaluator exposes only operational accounting, retain that accounting and mark semantic conformance unproved.

**Arithmetic fixture.** With stage bounds 40 and 12, edge bound 5 and entry/exit bound 3, U is 60. Budget 60 passes the budget check. Budget 59 refuses before either stage starts. Two occurrences of the 40-unit stage with the same edge and fixed overhead require 88 units, even if their bytes are loaded once. These numbers are synthetic.

Independently cap artifact bytes, stage occurrences, input and output sizes, cumulative allocation, live memory and diagnostic evidence. Include overlapping buffers during conversion and any retained intermediate data. An upper bound on cumulative allocation is conservative for allocation volume, while a peak estimate must also account for resident packages, scratch space and host copies. Refuse arithmetic overflow, missing ceilings or a profile unable to enforce them. Operational guards do not redefine semantic charge.

An optimizer may share immutable package storage. It may not fuse, omit, reorder or memoize stage evaluations in this profile. Future optimizations require equivalence of outcomes, failure locations and accounting under the chosen profile.

## 7. Reusing the composition

**Design objective.** A verified composition should expose the same public operation contract as a primitive executable. Consumers should be able to execute it through the existing tool interface without inspecting its implementation.

The first prototype accepts leaf operations as stages. It can publish a completed composition for direct execution. Importing a composition into another composition returns an explicit unsupported-feature diagnostic until the following rules are demonstrated.

- Resolve the full dependency graph and reject cycles, excessive depth and excessive expanded occurrence counts before allocating an expanded graph.
- Preserve nested occurrence paths. If the second inner stage fails in the third outer stage, diagnostics must identify both positions.
- Charge every occurrence and boundary under the declared profile. Do not double-count a nested bound and its expanded children.
- Preserve every transitive authority, retention, withdrawal and disclosure obligation. An outer label cannot make a withdrawn leaf usable.
- Demonstrate equivalence between a nested invocation and its reference expansion for each observation the profile promises. Preserve grouping when it changes costs or failure identity.

A chain that hides an obligation is ineligible for publication as a reusable operation. Closure is a goal to prove, not a property conferred by declaring a pipeline.

## 8. Implementation boundaries

| Owner | Deliverable |
| --- | --- |
| Ambyte | Parser and checker behind an experimental profile, operation binding rules, canonical pipeline artifact, stable source diagnostics and positive and negative fixtures |
| Target provider | Supported operation class, checked interface derivation, codec and tariff, independent verification and accepted evidence tied to the pipeline |
| Echo | Reference pure evaluations, bounded execution of a supported verified pipeline, explicit disposition and accounting without fabricated settlement evidence |
| Desk | Catalog discovery, protected retention, current caller and purpose, two model-facing tools, restart experiment and user-visible diagnostics |

_Table 8.1. Each system verifies the part of composition it owns._

Use a direct sequence of existing Echo pure calls as the comparison oracle for plumbing. Check functional results independently as well. The same evaluator on both paths can reproduce a shared defect. A successful host loop alone cannot establish that the compiler emitted a verified pipeline. Do not implement a second Ambyte interpreter inside Desk.

The proposed compiler output is a new artifact kind. Readers that do not recognize its version must refuse it. Existing single-operation builds and request-only output pairs retain their current interpretation. Desk must never treat a failed pipeline build as permission to execute a previous output.

### Diagnostics

The following names are illustrative until registered by the owning implementation. Each diagnostic should identify the stage or edge, the expected and actual contract where disclosable, and the action that could resolve it.

| Proposed diagnostic | Trigger |
| --- | --- |
| `UnboundOperation` | The supplied evidence does not uniquely identify one verified entry. |
| `IncompatiblePipe` | A consumer rejects part of the producer’s success domain. |
| `UnverifiedProjection` | No checked mapping establishes the public output. |
| `UnsupportedStageClass` | A stage can observe, mutate, issue an external request or has unknown purity. |
| `IncompatibleTariff` | The target cannot interpret every term under one cost contract. |
| `PipelineBoundExceeded` | A proven aggregate bound exceeds its ceiling. |
| `NestedPipelineUnsupported` | An import selects a composition under the leaf-only profile. |

_Table 8.2. The proposed diagnostics identify distinct refusal conditions._

Keep withdrawal and runtime policy refusals in the host’s own vocabulary. A compiler diagnostic cannot stand in for a current authorization judgment.

## 9. Conformance and adoption

### Baseline and prerequisites

The supplied Desk packet `P330629be5453` reports one pure UTF-8 witness using Ambyte `0d43e29c` and Echo `d35b68a2`. This RFC reviews Ambyte `f3f7bf12` for the language contracts. The revisions serve different purposes. Select and record a compatible producer, provider, verifier, tariff and consumer for the new experiment. Do not assume that a historical fixture accepts a newer interface.

First establish whether the verifier can authenticate input and output identity, purity, result projection and resource bounds without giving the composer source. If any item requires privileged evidence, supply it through the verifier boundary. If it cannot be established, report the precise blocker before adding syntax.

### Authorized now · Two-stage interface witness

Freeze the validator and a separately compiled classifier before the composition trial. Give the connecting author only their public contracts, pins and permission to compose. The independent verifier receives the exact executable and evidence bytes plus release expectations from a separately trusted source. Deny both participants access to stage source during this trial. Record attempted reads and build invocations.

For each fact in Table 3.1, identify the exact evidence and independent check, or mark the fact unresolved. Where no verified interface exposes a required fact, stop and report the smallest missing producer, verifier or consumer obligation. Never infer a public type from sample output.

Use direct pure calls as a reference experiment. Check valid input, invalid byte FF and an operational step refusal. Record the classifier call count for each. Challenge the checker with a substituted projection and a mismatched nominal input. Include the separate coverage controls from Table 4.2. Report implementation gaps separately from failed controls. A reference sequence does not pass Gate 3.

### Desk Gate 3 · Positive witness (deferred)

1. Build and verify both stages in separate workspaces. Freeze trusted releases, reports, public interfaces and independent expected results. Keep producer work outside the measured composition interval.
2. Give a third author only the published contracts, pins and permission to compose. Deny access to both source trees. A trusted verifier can read the original executable bytes and necessary evidence.
3. Compile and independently verify the connection. Record zero source fetches and zero stage compiler or lowerer invocations during composition and reuse. Check both stage artifacts byte for byte against the original pins.
4. Restart the consumer, recheck authority and execute the saved operation on valid UTF-8, invalid byte FF, empty input and the maximum supported input. Compare the projected result with a separate UTF-8 oracle and the approved routing truth table.
5. Verify repeatability of the declared observations and accounting. Compare the pipeline cost with direct calls plus specified connection and entry/exit charges. Distinguish semantic evidence from operational measurements.

### Desk Gate 4 · Negative witnesses (deferred)

| Mutation | Required observation |
| --- | --- |
| Substitute a valid report for a different package, or change only the result projection | Reject before execution. |
| Retain the label but change the selected release | Resolve the original pin or refuse. Never run the replacement. |
| Change a nominal type while keeping its JSON shape | Reject the link. |
| Reduce the consumer’s byte ceiling by one | Reject even when the selected input is empty. |
| Supply valid = false | Run the classifier and return sendToReview = true. |
| Force an operational step refusal in stage one | No classifier call. Preserve the actual refusal category. |
| Set the semantic budget to U − 1 | Refuse before stage one. Test U as a positive control. |
| Forge a lower aggregate bound or overflow its arithmetic | Independent verification rejects the artifact. |
| Revoke the second use before launch | Zero stage calls. Invalidate any stale authorization cache. |
| Fail a repeated stage on its second occurrence | Report the second occurrence with its own evidence. Use a deterministic input-dependent fixture. |
| Attempt nested use, a read, an effect or a dynamic selector | Explicit refusal under the initial profile. |
| Offer a partial task page as a complete inventory | The domain acceptance test must fail even if link verification succeeds. |

_Table 9.1. Negative controls test binding, typing, accounting and authority._

Retain failure records as well as successes. A negative test passes only when the expected boundary refuses for the intended reason. The initial implementation remains experimental until both gates are independently reproducible.

## 10. Decision summary

| Question | Disposition |
| --- | --- |
| Should the existing source linker admit intents? | Keep `ImportedIntent`. Add a distinct operation binding. |
| Where should the first executable experiment live? | In Ambyte and the target provider with Echo as consumer. Desk supplies the third-author trial. |
| Which connection rule ships first? | Exact public identity and codec, finite values and explicit conversions. |
| What should be proven before syntax work? | A source-independent, verifier-checkable interface for two real stages. |
| When should a pipeline be usable as a stage? | After transitive verification, accounting and diagnostic paths pass the expansion tests. |
| What remains deferred? | Live observations, effects, streams, cross-target conversion, parallel graphs, automatic retry and dynamic dispatch. |

_Table 10.1. Design direction and prerequisites for later implementation._

**Review point.** Return the two-stage evidence to maintainers. A successful witness supports a later decision on implementing the pipeline artifact. An incomplete witness should identify which facts cannot yet be independently established.

## References and evidence limits

The accepted scope is an experiment. The grammar, artifact, checker, diagnostics and conformance trials are proposed. No new executable or compatibility result is claimed.

- [Desk RFC 0006 · Desk SDK and Lawpack Architecture][desk]
- [Ambyte language specification][language]
- [Ambyte Core semantics v0][core]
- [Compiler application build contract][cli]
- [Result projections][projection]
- [Target Profile ABI draft][target]
- [Continuum contract bundle draft][bundle]
- [Ambyte admission boundary][admission]
- [Echo one-admission-path decisions][decisions]
- [Echo pure evaluator at the Desk fixture revision][pure]

## Appendices

### Colophon

This edition incorporates the December 17 review of the Ambyte companion to Desk RFC 0006. The acceptance record identifies the exact reviewed edition and scope.

[desk]: https://chatgpt.com/library?file_id=libfile_fde3_f-dc08ed5db2f88191a10925a60c45e8af_d655d7e10f9081919a09964380345e0f&account_id=personal
[language]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_edict-language-v1.md
[core]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_ambyte-core-semantics-v0.md
[cli]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/cli/README.md
[projection]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/result-projections/README.md
[target]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_edict-target-profile-abi-v1.md
[bundle]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_continuum-contract-bundle-v1.md
[admission]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/admission/README.md
[decisions]: https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/design/echo-one-admission-path-decisions.md
[pure]: https://github.com/flyingrobots/echo/blob/d35b68a24e35fa89bec46b2b88e59d343d1e457e/crates/warp-core/src/edict_pure.rs
