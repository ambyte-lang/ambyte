# Please answer these questions

Thank you for reviewing. The subject is
[Ambyte Core Semantics v0](docs/SPEC_ambyte-core-semantics-v0.md), a draft formal semantics for one admitted Ambyte operation and for one tick of host settlement. Its executable model is the Rust oracle in [`crates/ambyte-oracle`](crates/ambyte-oracle). The [evaluation contract](docs/design/ambyte-evaluation-contract.md) records how each rule was chosen. Where the contract and the specification disagree, the specification decides.

To build and run the oracle's 40 tests:

```sh
cargo test -p ambyte-oracle
```

## Questions

1. **Is the proof of L1 sound?** L1 is schedule invariance, in Section 5. The proof rests on determinacy, not on commuting transitions: Lemma 4 shows that every instance that leaves `blocked` reaches the same final state in every run, and the theorem combines it with progress (Lemma 3) and the result lemma (Lemma 5). Is Lemma 4 true, and does the theorem follow from the five lemmas as stated?
2. **Is each operation rule in Table 4 a function of its explicit inputs only?** Those inputs are the values of its predecessors, the invocation, the frozen basis and the admitted context. Name any rule that depends on anything else: timing, the order steps are fired in, the state of a worker, or anything left unstated.
3. **Do the rule records in Table 10 claim more than the named tests show?** For each rule marked "tested", is the named test strong enough? Would it fail under a plausible wrong implementation?
4. **Is anything in the "Covered" column of Table 1 under-specified?** Could two careful people implement it differently and both claim to conform?

Report any other problem too: errors, ambiguity, missing definitions, notation, or layout problems in the PDF build.

## How to answer

For each question, give your answer, your reasons, and the section or table it concerns. Mark each problem you find as **critical** (it is wrong or breaks a law), **major** (two implementations could differ), or **minor**.
