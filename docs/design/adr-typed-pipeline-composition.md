---
title: "Accept the Typed Pipeline Composition experiment"
type: adr
status: accepted
visibility: public
date: 2026-12-17
decision_owner: James Ross
related: [rfc-typed-pipeline-composition.md]
---

# Accept the Typed Pipeline Composition experiment

**Accepted · December 17, 2026 · Ambyte**

We accept the [Typed Pipeline Composition RFC, Editor’s Edition](rfc-typed-pipeline-composition.md) as an experimental design direction. We authorize one investigation now. Can an independent verifier establish that two separately compiled pure operations can exchange a bounded public value without consulting either implementation’s source?

The accepted private edition has SHA-256 digest `2345c94bc2a88ee32043a3eb1bfd904f3d7036152ad525ece1eb2b36b029d3b8`. The public edition changes the visibility field and replaces an account-specific link with a bibliographic citation. Its SHA-256 digest over the exact UTF-8 Markdown bytes is `32648b26d993cc9d66e8414ee49586e9952a524cf24259cd1284db5a18e85d41`. Neither digest grants execution authority.

## Context

Desk wants a third agent to combine tools written by other agents. Ambyte already links authenticated pure source modules. That mechanism requires source access and produces a new executable. Desk also needs reuse when the caller can run an operation but cannot inspect its source.

Desk’s reported UTF-8 experiment establishes a useful starting point for one operation. It leaves open whether an independent party can recover a trustworthy public interface and cost bound from the release evidence alone. This decision puts that question ahead of parser work.

## Decision

1. Keep the existing `ImportedIntent` refusal. Preserve a separate binding for a selected executable operation.
2. Limit the initial design to sequential, pure, single-input stages over finite values with identical public type identities and codecs. Require explicit stages for conversions.
3. Verify the complete connection against independently trusted release expectations. Record evidence for operation identity, type ownership, public projection, failure behavior, purity, target compatibility and resource bounds.
4. Preserve the distinction between a negative value, a language failure, a host obstruction, an interrupted attempt and an invariant violation.
5. Account for each occurrence and connection. Keep semantic charges separate from operational limits. Unknown bounds prevent a claim of bounded composition.
6. Require an independent domain check wherever a downstream conclusion depends on a distinction that types alone cannot establish. Make the complete-versus-partial inventory control mandatory.
7. Keep use authority with the receiving host. Catalog visibility, verifier acceptance and prior execution cannot grant subsequent use.

## Authorized work

Ambyte and the target provider may prepare the verification harness and a separately compiled classifier. Echo supplies the pure evaluation reference. Desk supplies the isolated third-author trial. Freeze both stages before measuring composition. During the trial require zero source fetches and zero stage rebuilds. Record how both counts were observed.

| Control | Expected evidence |
| --- | --- |
| Valid UTF-8 | Validator returns true. Classifier runs once and returns no review. |
| Invalid byte FF | Validator returns false. Classifier runs once and requests review. |
| Validator exhausts its operational step limit | Preserve the refusal. Classifier runs zero times. |
| Projection substituted or nominal identity changed | The responsible checker rejects before evaluation. |
| Identical empty rows with different coverage | A partial reading cannot support inventory-wide clearance. |

The coverage control is a separate application fixture. The UTF-8 operation makes no claim about task inventories.

## Return for review

Submit the exact producer and consumer pins, stage identities, package and report references, trusted source of expected identities, per-fact verification results, invocation counts, observed output and accounting. Include all failed controls and evidence gaps. Preserve protected material under its original access rules.

A successful witness must establish each required fact and reproduce the expected controls. If a required fact is missing, identify the smallest contract change and its owner. A fixture that fails to build does not count as a successful negative control. A sequence of direct calls demonstrates reference behavior only.

## Alternatives and consequences

**Use source linking everywhere.** Retain it where authors can share source. It cannot serve the source-restricted case.

**Let Desk orchestrate arbitrary tool calls.** Direct calls are useful for comparison. Making Desk the language interpreter would leave other consumers without a common way to verify the connection.

**Add pipe syntax first.** This would commit users to an interface before the provider can demonstrate which claims it can support. Defer the syntax decision until the evidence returns.

This approach may exclude useful legacy artifacts. Report those gaps explicitly. Never invent a type certificate, substitute another release or translate operational step counts into an unsupported semantic bound.

## Limits of acceptance

This ADR authorizes the interface witness and its controls only. It does not authorize Desk RFC 0006 Gates 3–4 implementation, production use, parser changes, new wire formats, digest registrations or a new admission path. Nested composition remains a design objective. Reads, effects, streams, dynamic dispatch and automatic retry remain deferred.

A subsequent decision must review the witness before any of those boundaries change. No experiment result is recorded by this ADR.
