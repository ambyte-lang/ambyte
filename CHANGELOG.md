# Changelog

All notable changes to the Ambyte specifications are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Ambyte now has executable Rust implementation slices alongside the design specs;
versions still track specification maturity rather than a released product.

## [Unreleased]

- Added: semantic value identity (`docs/design/semantic-value-identity-v1.md`)
  and the `amblicit_syntax::value_identity` module. A value's digest binds
  the domain `ambyte.value-identity/v1`, encoding, type, payload and typed
  links, and excludes target identity. Typed links resolve by one bounded read
  with distinct outcomes; ensure candidates refuse malformed, conflicting,
  missing, mistyped and cyclic content, coalesce equal ensures into one
  emitted obligation while charging both, and keep every occurrence. Lowering
  refuses targets that do not advertise the capability; none does yet (#291).

- Added: `PayloadFocus`, an inert payload focus description in the
  collections reference model. Its get/replace laws name the focused slot (and a nested place's owner)
  observation, a same-value replace stays a write, and the flat `ReplaceRange`
  read is documented and tested as one description `get` with unchanged Core
  and Target IR bytes. No compiler or provider capability changes (#292).

- Added: `fixtures/providers/echo-package/v1/`, Echo's provider package copied
  unchanged from Echo `dd8e2af1` (the merge of flyingrobots/echo#1052), with
  its provenance, component digests and manifest bindings. The public build of
  the retained `node-atom-read` program runs through its lowerer and verifier
  and publishes a package whose `semantic_bound` equals the Target IR's
  `semanticBound` (1,048,584 units). The Jim state-read consumer witness now
  fetches Echo at the same commit; the Echo target-profile fixture is
  byte-identical there (#385).
- Added: the compiler encodes, decodes and digests the `slot` feature's
  collections artifacts (`ambyte.collections.artifact/v1`): descriptions,
  readings, candidates and outcomes, with the schema
  `docs/abi/ambyte-collections-artifact.cddl`. Decoding checks closed shapes,
  the contract header, sorted support, reconstructed mutations and support,
  basis roots and declared limits, and grants no authority. Traversal and
  content refuse as unsupported. No target advertises the capability yet
  (#494).

- Added: the collections reference contract (`docs/design/collections-reference-v1.md`),
  its artifact contract and conformance plan, and the standalone
  `amblicit-collections-model` crate, an executable bounded reference model with
  fixtures, generated traces and retained counterexamples. The contract records
  the rulings the collection issues #291–#296 build on, and names its
  identifiers `ambyte.collections/v1` and `ambyte.collections.artifact/v1`.
  A test-only `calibration` feature shows the corpus catches omitted capacity,
  empty-range-support and owner-survival guards. No compiler or provider
  capability changes (#290).

- Changed: the draft language reference defines a span as whole bytes.
  `range` takes bit offsets and returns `none` unless both are multiples of
  8, so `len`, `wordAt`, `take`, `viewAs` and the other byte operations are
  defined on every span, and `bitLen(s)` is `8 * len(s)`. The executable cost
  model gains `range`, its tests cover each misaligned endpoint, and CI now
  runs the cost model's tests (#471).

- Fixed: the oracle's `ambyte-tariff/3` static bound keeps a list shape for
  a list constant, directly or nested in a record, and for a zero-round
  collecting loop (the empty list), so indexing either is bounded instead
  of refused as unsized. A list constant's item shape starts from its first
  item, so items of records or lists keep their fields and items; a fold
  whose body outgrows a structured accumulator item-wise keeps the byte
  bound it had before. A list constant's shape is capped at its logical
  bytes, so the constant and every later event over it are charged and
  bounded as before, not at its item count times its largest item. The
  fold fallback also widens a record accumulator the body outgrows field by
  field to its byte bound, so it admits some folds `main` refused (#467).
- Fixed: the oracle's package translator refuses a map with keys out of
  canonical order, a lowering configuration other than
  `echo.operation-lowering-configuration/v1`, a read step whose
  `obstructionFailures` is not the array of its four obstruction arms, and an
  artifact binding that takes a generated parameter or predicate name
  (`Refusal::NameCollision`). Each was accepted under a recomputed pin (#465).
- Fixed: the effect bound keeps the successful arm's shape across a
  terminal `fail` arm, so `(if flag then q else fail Stop).nodeId` in a
  templated-effect intent lowers with a bound instead of being refused as
  unsized (#472).
- Fixed: the oracle holds its profile boundaries. The typed-atom profile
  refuses a record nested in a list constant or in an invocation argument; the
  effect profile fails an ordering of `Bytes` or addresses as `OperandType`, as
  the typed-atom profile does; and effect-profile operations keep their
  `atom_reads` declarations, rule P7 coverage and the duplicate-sequence
  refusal in settlement (#466).
- Fixed: the reference oracle no longer copies a fold's whole chain of
  earlier round results into each round. Each round refers to the previous
  round's result through a free handle, so a 10,000-round fold retains
  bindings linear in its rounds instead of about 50 million gate layers. A
  handle keeps a flat binding to the instance that produced the result, so a
  fold that returns its accumulator retains a large initial value once, not
  once per round. A body that returns a captured input still holds one copy
  of that input per round, as on `main` before this change (#489).
  The core settles each handle itself, outside the schedule, so every
  schedule dispatches the same instances as before; charges, outcomes and
  witnesses are unchanged (#468).
- Changed: maintained documentation names the language and compiler Ambyte
  and links the renamed repositories (`ambyte-lang/ambyte`,
  `flyingrobots/jim-editor`, `flyingrobots/jim-warpspace`) by their current
  names. Format identifiers, package names, generated files and historical
  records keep their old spellings (#458).
- Fixed: the capability-denied provider host moves from Wasmtime 48.0.10 to
  48.0.11 for RUSTSEC-2026-0648 (GHSA-fc7q-w4mv-833p), with the same enabled
  features and no advisory exception. The `provider-runtime-dependencies`
  guard now pins 48.0.11 (#457).
- Changed: the repository moves to `ambyte-lang/ambyte` and Jim's editor to
  `flyingrobots/jim-editor` (flyingrobots/jim-warpspace#31). Package metadata, editor
  extension and grammar metadata, the consumer witness clone URL, the roadmap
  and maintained topic links name the new locations. Contract identity
  strings, package names and historical release records are unchanged.
- Changed: Table 10's W9 row (Ambyte core semantics) names every commit in
  full and records the latest witness: Echo `main` at
  `83a7aaf8991dfc7dd04732a3cdeab26b5f20b5e8`, oracle pinned at
  `34d56fcb7747a28a14a96fea3f534f3d9b32ed8d`, Echo CI run 47483393434, with
  no frontier remaining (2026-12-05 UTC). The scope now includes the compiler's two-read
  program through Echo's public tick, which the row previously listed as
  unwitnessed. The status stays "Conformance established for a scope", and
  the limits state what is not covered (N > 2 reads; the Jim-issued run is
  single-read only).

- Fixed: under the shared-read schedule, an effect body's `branch` is no
  longer charged its arms' block results (a statement block's `null`, one
  value cell of 2 steps and 64 bytes), matching Echo's lowerer and verifier
  and warp-core's shared executor (#454, flyingrobots/echo#1326). Jim's
  ReplaceRange has one such branch, so its bound is expected to fall from
  62,392,118 steps and 139,937,694 bytes to Echo's 62,392,116 and
  139,937,630; flyingrobots/echo#1334 checks this against Echo.

- Added: `docs/abi/edict-core.cddl` admits the optional `payload` map on
  `obstruction-arm` (`? payload: { + tstr => core-expr }`), which Core and
  Target IR carry since #448, so a schema validator no longer refuses an arm
  that builds a payload (#452). Published as the new contract pack
  `arm-payloads-v1` (CDDL `642f6cde…`, manifest `0e7fa6b1…`); it is `effect-bound-v1`
  plus that one field. `effect-bound-v1` is frozen (pinned in
  `frozen_contract_packs`) and, with every earlier pack, is reproduced from
  the retained Core schema `fixtures/core/pre-arm-payload-core.cddl`. Goldens
  of `link` with paid arms (`fixtures/lang/effect-link-arm-payload/`) are
  validated against both packs.

- Added: an effect's failure-mapping arm can build a typed obstruction payload,
  `missing(query) => text.FactMissing({ check: b"buffer-presence" })`, reading
  the arm binder and values bound before the effect (#448). Core and Target IR
  carry it as the arm's `payload`, omitted when empty, so packages whose arms
  are bare coordinates keep their bytes. Every written obstruction payload, in
  an effect arm, an `attempt` arm or a terminal `require`, is now checked
  against the lawpack's `payloadSchema` for its coordinate and refused unless
  it matches exactly. A bare coordinate is still admitted against any schema
  (#450). Under `ambyte-tariff/3` an effect node adds its costliest arm's
  payload, as an `attempt` does. `link` keeps 2,674 (tested); Jim's
  `ReplaceRange` has only bare arms and payload-free reasons, so its bytes and
  bound are unchanged by construction (not rebuilt here).

- Fixed: the `ambyte-tariff/3` effect bound now prices a failing guard's
  payload (#446). A `require` adds its reason's payload fields after its
  predicate and guard, and an `attempt` adds its costliest failure arm's
  payload, with any fold inside at its certified rounds. A list literal of
  records or lists keeps its element shape, so `core.list.at([{x: 1u8}],
  0u64).x` prices instead of failing as unsized. `link` (2,674) and Jim's
  `ReplaceRange` (50,516,401,070) are unchanged.
  An intent whose payload field the meter cannot size or price (a value
  with no static maximum, an unsupported call) now fails lowering with
  `InvalidBound` instead of being emitted with an unpriced payload; no
  published package has such a field.
- Added: oracle cases for a call, branch or fold result sized by its type
  under `ambyte-tariff/3` (25 / 32 / 42), and the `ambyte-tariff/3` decision
  now states the charges it was silent on, from the oracle's behaviour
  (echo#1268): an absent `checked*` result touches only its operands; a fold
  round has no call-overhead event; a failed `attempt` keeps its call
  overhead and has no guard event; a terminal reason's payload is no event;
  and a false or blocked guard blocks the rest of its region. `U` is
  unchanged and still bounds every such charge.
- Changed: `effectBound` and `effectKeys` now cover an effect intent built
  from source helpers, such as Jim's `ReplaceRange` (#439). `U` prices a helper
  call as one call-overhead event plus the helper's body, priced once at its
  parameter types' maxima; a fold as its initial value plus, per round, a
  loop-round event, a call-overhead event and the step's body; a match as its
  scrutinee, a selection event touching the scrutinee and its costliest arm; a
  variant as the value built; an attempt as its call plus a guard; and any
  other call (prelude operation or target pure intrinsic) as one event touching
  its operands and its result at their types' maxima. External actions and
  input constraints are still refused. A key template's path is now followed
  into a helper's result, its parameters resolving to the call's arguments, so
  a write built by a helper keeps an input-derived key; a path that reaches
  graph data or anything other than records, lets, projections and helper
  results is still refused. `link` is unchanged (2,674). Jim's `ReplaceRange`
  (jedit `cb32456`, with the `jedit.text@2` key templates recorded on #439)
  lowers with `U` = 50,516,401,070 `ambyte-tariff/3` units; its step-meter
  bound stays 62,392,118 steps and 139,937,694 allocated bytes, a separate
  quantity.

- Added: the compiler emits `effectBound` (`{tariff: "ambyte-tariff/3", form:
  "constant", units}`) and `effectKeys` (the canonical bytes of the intent's
  Echo C019 key declaration) on an effect intent whose every effect has adapter
  `keyTemplates` (Echo ruling C022; field names agreed on
  flyingrobots/echo#1258). `U` counts one event per Core node at `5 + t`, reads
  at their output type's maximum, branches at their costliest arm and loops at
  their literal bound; source helper calls, folds, matches, variants, attempts,
  external actions and input constraints are refused rather than priced. The
  declaration rewrites each template's effect-input path through the effect's
  input expression into an invocation-input path, and refuses a path that
  reaches graph-derived data. Templates on only some of an intent's effects
  are refused. For Echo's `link` the bound is 2,674 (the oracle's own `link`
  plan agrees) and the declaration equals Echo's `link_declaration()`. The
  Target IR schema change is published as the `effect-bound-v1` provider
  contract pack; `effect-key-templates-v1` stays frozen. Intents without
  templates keep their bytes (#428, flyingrobots/echo#1259).

- Added: a lawpack adapter effect may declare `keyTemplates`, Echo C019 key
  templates over the effect's input paths (`effect_keys` module;
  `LawpackAdapterEffect::key_templates`). Authoring JSON names the mode
  (`read`/`write`) and class (`node`, `edge`, `nodeAttachment`,
  `edgeAttachment`, `outgoingRange`); the adapter encodes C019's integers. A
  read effect may declare read keys only. The adapter schema change is published
  as the `effect-key-templates-v1` provider contract pack; `catalog-v3-only-v1`
  stays frozen. An adapter without the field keeps its bytes and digest (#427).

- Added: the oracle charges `ambyte-tariff/3` (`Tariff::ambyte_v3`): every
  event costs `5 + t` for the logical bytes it touches, and the static bound
  counts each event at the most bytes it can touch. A plan with an operand of
  no static maximum size (a parameter, text read from a slot) is refused with
  the new `BoundError::Unsized`; `BoundError` is no longer `Copy`.
  `ambyte-tariff/2` and `ambyte-oracle-tariff/1` charge as before. A new
  effect profile (`Profile::Effects`) pins tariff/3 and adds records,
  projections, list length and index, edge scans and record writes, so Echo's
  `link` runs in the oracle (bound 2,674; 2,247 with one edge) (#426).

- Added: the `ambyte-tariff/3` decision
  (`docs/design/ambyte-tariff-3-decision.md`). Every charged event costs
  `a + b*t` for the `t` logical bytes it touches (`a = 5`, `b = 1`), so edge
  scans, list operations, projections, record literals and graph writes are
  priced; `ambyte-tariff/2` stays as published. The lawpack adapter maps each
  graph intrinsic's operand paths to Echo C019 key templates, from which the
  compiler builds an effect intent's key declaration (flyingrobots/echo#1259).

- Changed: `amblicit build` reads application artifacts (configs, lawpack
  files, provider manifests and provider components) up to 4 MiB, was 1 MiB.
  Echo's provider components grew to 1,180,486 bytes (lowerer) and 1,234,483
  bytes (verifier) when they began to emit and check a typing certificate, and
  were refused with `ApplicationArtifactTooLarge`. The limit guards the read
  before allocation; the provider host's 1 MiB input cap, response limit and
  guest memory limit are unchanged.
- Changed: under the shared-read schedule `edict.core-cost/v2`, `slice`
  charges its byte operand one cell, not its bytes, and a comparison is
  charged its shorter operand's full size instead of its longer one's.
  Equality against a short literal now costs the literal, not the other
  operand's 4,352-byte bound. Echo's evaluator, lowerer and verifier charge
  the same. The copying schedule is unchanged (issue #430).

- Changed: the application build derives the provider verifier's input cap
  instead of sharing the lowerer's 1 MiB cap. A package embeds every lowering
  input and may add as much again (Echo's typing certificate, ruling C020, is
  linear in Core), so the response cap is twice the lowering input cap,
  2 MiB, and the verifier runs under the new
  `ProviderHostLimits::APPLICATION_BUILD_VERIFICATION`, whose input cap is
  one lowering request plus one package plus a 4,096-byte envelope
  allowance, 3,149,824 bytes. Fuel, guest memory and every other limit are
  unchanged. The revised ReplaceRange build (jedit `67a85dc4`) now completes:
  its 1,556,413-byte verification request, 77% of it two copies of Core, had
  been refused with `ProviderPackageExceedsVerifierInput` (issue #419).

- Changed: under the shared-read schedule `edict.core-cost/v2`, `len` and
  `at` on bytes cost a constant: 129 and 194 call steps plus the integer they
  build, independent of the operand's byte bound. They were charged the
  operand's full bytes, about 4,500 steps on a 4,352-byte atom, although
  neither reads those bytes. Echo's evaluator, lowerer and verifier charge
  the same constants. The copying schedule is unchanged (issue #423).

- Changed: the application build gives each provider lowerer and verifier
  call 17,179,869,184 Wasm fuel, its 1 MiB input cap times 16,384 fuel per
  input byte (was 4,096, 4,294,967,296 fuel). Echo's lowerer needs
  6,570,330,187 fuel for the revised ReplaceRange request (jedit `67a85dc4`,
  778,115 request bytes), about 8,444 per byte, so the build stopped with
  `FuelExhausted during Lower`. The new ceiling is about 2.6 times that need.
  It is still one fixed constant, and every other host limit is unchanged
  (issue #417). The build then reached the lowerer's verdict and stopped at
  the verifier input cap (issue #419, above).

- Changed: the source linker keeps the root module's functions under their
  authored names in the linked Core; imported functions stay mangled
  (`EdictLink_<n>_<digest>_G_<name>`). A lawpack configuration pinned by digest
  names a function, such as `graphReads.closureSelector`, by its authored name,
  and Echo resolves it as `{coordinate}.{name}`. Root intents already kept
  their names, and a root and an imported function could already share an
  authored name (each module has its own prefix); the root one now keeps it in
  Core. For a linked build that contains root functions the Core and Target IR
  digests change, because both cover the function names. Decided in
  flyingrobots/echo#1233.
- Under the shared-read cost schedule, charge the scan of a comparison and the
  copies a foreign call makes of its arguments and result by the length each
  list can provably have reached, instead of its declared maximum, field by
  field for records. A value without a proven bound keeps its declared size,
  and source admission and native Target share the meter. The copying schedule
  is unchanged (issue #335, level 2).

- Fixed (specification): `maxAllocatedBytes` is defined as cumulative logical
  allocation under the selected cost schedule, as the source checker, native
  Target and Echo's evaluator already charge it. The Language Spec
  (`EDICT-LANG-BUDGET-UNITS-001`) had said peak live capacity, which no
  implementation matched. Peak process memory (RSS) is performance evidence
  only, and no deterministic peak-live logical limit exists yet. No charge
  changes; new tests pin the cumulative accounting under both schedules
  (issue #328).

- Fixed: under the shared-read schedule, a build that did not list the
  target profile's catalog under `target.pureIntrinsics` was charged the
  generic effect step instead of the catalog's effect cost templates, with no
  diagnostic, and that list had to name at least one pure intrinsic, so an
  effect-only program could reach the templates only by requiring an
  intrinsic it never called. `target.pureIntrinsics.required` may now be
  omitted or empty (the catalog then grants no pure fact), and a shared-read
  build whose program invokes an effect without declaring the catalog is
  refused with `TargetIntrinsicCatalogUndeclared`, naming the pinned catalog.
  A declaration with an uncalled requirement gives the same minimum as the
  catalog-only form. Copying-schedule output, Core and Target IR goldens and
  the provider contract packs are unchanged (on main, `/v1` and `/v2`
  catalogs were too; on this branch `/v2` is refused, see the #374 entry).
  Closes #341 on the Amblicit side; the run against Echo's lowerer at the
  exact minimum (echo#1029) is tracked in #409.

- Added: the two-read lawpack declares the ceilings its program needs, derived
  from the program by the evaluator's charging rule (`cargo xtask
  lowering-capture-goldens`): 2,097,152 read bytes and 18,884,412 allocation
  bytes, so Echo admits the package (its operational requirement fits). The
  one-read lawpack and its goldens are byte-identical.
- Added: the emitted bound `U` covers a straight-line sequence of N >= 1 typed
  reads of distinct declared atoms, each compared once (`U = sum(5 + M_i) +
  3N`, unscaled). The two-read fixture `fixtures/lang/bounded-two-reads/` has
  `U = 2,097,168` and a compiler-produced Target IR golden; the single-read
  golden is byte-identical. The oracle gains the two-read vectors. Echo's
  lowerer, verifier and installation still price one read. Membership
  resolves each read and requirement pair by id along `executionOrder`, and a
  read compared with itself is outside the domain.

- Added (historical; the `catalog-v3-only-v1` entry below makes a newer pack
  current): the contract pack `typed-failures-bound-v1`
  (`fixtures/provider-contracts/typed-failures-bound-v1/`).
  It is the pack Echo pins today, `typed-failures-v1`, plus the Target IR's
  `? semanticBound` arm and its `semantic-bound` rule (16 CDDL lines) and
  nothing else: its catalog root still admits only
  `edict.target-profile.intrinsics/v2` catalogs. CDDL SHA-256
  `3eec1bffc4bd1533d25e12cf0bdb1d3a3393c2d402ea66ff5f0ab0d6fa0bfb4d`, manifest
  `f81f529c4abaf20e383b7158b049cce918cb933543a4335917d9f6f4c94daaf2`.
  `cargo xtask provider-contract-pack` has two modes. By default it checks:
  the committed pair and the generated effect-cost block of
  `docs/abi/edict-target-profile.cddl` must equal what it generates, and it
  writes nothing. With `--write` it publishes, and never rewrites a published
  pack. The published record is git history: when a commit reachable from
  `HEAD` ever touched the pack directory (`git log -1 --full-history --
  <directory>`, so no merge parent is skipped), the
  generated pair must equal that commit's bytes or the command refuses, even
  if the directory is absent from the checkout; without a git repository it
  refuses to publish. In the checkout it writes nothing to a pack directory that holds the generated CDDL
  and manifest byte for byte and at most a `README.md` (all regular files), and
  refuses on changed bytes, any other entry, or a missing file: a committed
  pack's checkout is to be restored from git, and for a pack not in git
  history such a mismatch is reported as
  an uncommitted, possibly interrupted publication, to be checked, removed and
  run again; another read failure is reported as itself.
  It publishes a new pack by exclusive creation (`create_dir`, then
  `create_new` for each file), removing what it created if a write fails.
  Only after the pack is checked or published does it rewrite the ABI
  source's effect-cost block, and only when the bytes differ, through a
  temporary file (a fresh random name, created exclusively) renamed over the
  source. At that publication the command built this pair
  from the retained typed-failures target-profile schema
  (`fixtures/target-profile/pre-effect-cost-target-profile.cddl`) and the
  current Target IR schema; it still checks the generated effect-cost block of
  `docs/abi/edict-target-profile.cddl`. The command now embeds the live
  `docs/abi/edict-target-profile.cddl` instead (the `catalog-v3-only-v1` entry
  below), and the compiler, which then admitted `/v2` and `/v3` catalogs,
  admits only `/v3`.
- Fixed: `effect-cost-catalog-v1` is restored byte for byte to its selected
  frozen revision at `aa8c7cbf` (CDDL `ca33e999…`, which a consumer head pins;
  the pack already existed at `a21de8c2` with other bytes, a change that
  predates the publication convention),
  undoing two in-place rewrites (`d04403e7…` at `75f78f51`, which added
  `semanticBound`, and a superseded candidate `d7745547…`). No older pack
  identity carries the `semanticBound` arm. The publication convention:
  regenerate a pack in place only before publication, or when regeneration
  reproduces the published bytes exactly; any byte change, including a CDDL
  comment, needs a new identity. `frozen_contract_packs_keep_their_bytes`
  pins every file of every frozen pack directory by SHA-256, and a frozen
  directory may hold no other file.
- Changed: one intrinsic catalog wire version (#374). The compiler admits only
  `edict.target-profile.intrinsics/v3` catalogs: `TARGET_INTRINSICS_API_VERSION`
  is now `/v3`, `TARGET_INTRINSICS_EFFECT_COST_API_VERSION` is removed, and pure
  and effect-cost admission refuse a `/v2` catalog as `MalformedCatalog`. The
  ABI root `intrinsics-document` in `docs/abi/edict-target-profile.cddl` admits
  only `intrinsics-document-v3`; the v2 document rule and its `intrinsic` and
  `effect-intrinsic` rules are removed. A new contract pack,
  `fixtures/provider-contracts/catalog-v3-only-v1/`, carries that root and the
  Target IR's `? semanticBound`; it is the current pack. The previous current
  pack, `typed-failures-bound-v1`, and `effect-cost-catalog-v1` stay frozen at
  their published bytes, and a test pins every file of every frozen pack by
  SHA-256. Every positive current-version test catalog moves to `/v3`; the `/v2` catalogs that remain are negative fixtures. No
  Target IR golden changes. A real migration does change bytes. The catalog
  digest changes, so the target profile that embeds it is repinned. For an
  application that uses only pure intrinsics, instructions and costs are
  equal: only the profile pin in Core and Target IR and the Target IR's Core
  digest differ (`catalog_migration_changes_only_the_profile_identity`,
  against Core and Target IR produced at `75f78f51` from a `/v2` catalog). An
  application that selects an effect intrinsic also changes cost: a `/v2`
  catalog admitted no templates, and a `/v3` effect must carry one, which the
  compiler charges. Under the copying schedule the required minimum may rise,
  by exactly the template's charge: a zero template adds nothing, and a
  nonzero one makes a budget at the old minimum fail
  (`effect_catalog_migration_raises_the_required_minimum_by_the_template`
  shows both).
- Changed (amends the emission rule of the next entry): under a bounded-read configuration without `graphReads`, a program
  outside the typed read bound's domain now lowers and builds with no
  `semanticBound`, in place of failing with `InvalidBound` (Echo ruling C015,
  which amends C012 rule 4). Membership is the bound calculation's domain
  check (D1, D2, D3's type shape, D4 to D8) and never depends on a carried
  field. `InvalidBound` remains for a read maximum outside D3's range
  `1..=67,108,864` on any read whose type resolves by C013 V2's two
  named-type cases (other reads have no maximum the compiler can check and are
  left to Echo's decoders), a validity condition checked before membership
  even for a program outside the domain, and for a
  calculation refusal of a program inside the domain (`Overflow`,
  `MissingPrice`), the last two not reachable from
  emission under `ambyte-tariff/2`. The in-domain program's Target IR bytes
  are unchanged (`echo-bounded-read` golden). The `semantic-bound` comment in
  `docs/abi/edict-target-ir.cddl` states the new rule; the current contract
  pack, `typed-failures-bound-v1` (above), publishes it.
- Changed: rule P7 of the Ambyte specification now states the coverage relation
  Echo's ruling C014 requires. An `atom` or `atom_absent` dependency is covered
  exactly when its (warp, node) pair is one of the candidate's atom-read
  declarations, which the host supplies with the invocation (for the Echo host
  profile, the accepted read aperture); slot keys, the root key included, never
  cover one; the declarations reserve nothing under D3. When every atom
  dependency of a successful observation is declared, the declarations satisfy the atom portion of the coverage check: no atom dependency of the observation causes `RefusedOutsideKeys`; the candidate passes the coverage check only if its slot dependencies and proposed writes also pass the slot-key check, and its disposition is then decided by the remaining checks of settlement, as for any other candidate. If settlement reaches the
  coverage check, an uncovered atom dependency of a successful observation
  causes `RefusedOutsideKeys`, before D8 and capacity. A failed observation keeps the disposition settlement
  gives it, with its uncovered atom dependencies recorded beside it. Section 7.3 states what W9 still needs.
- BREAKING (`ambyte-oracle` public API): the reference oracle follows rule
  P7. `Operation` gains the field `atom_reads` (`no_atom_reads` declares
  none), `TickReport` gains `uncovered`, `run_tick` returns
  `Result<TickReport, TickError>`, and `key_soundness` returns
  `Result<Vec<KeyDefect>, NotFirstProfile>`. `run_tick` compares the basis
  before it calls the key function (Table 8, D2); `KeyFn` and `AtomReadsFn`
  document their contract (deterministic, side-effect-free), and for such
  functions first-profile results are unchanged. `run_tick` refuses, before
  selection and evaluation, a tick in which two candidates share an ingress
  sequence and any candidate is a typed-atom operation
  (`TickError::DuplicateSequence { sequence }`): a precondition of the
  reference harness, not a rule of the language. An all-first-profile tick
  keeps the documented duplicate-sequence behaviour. `key_soundness` refuses
  a typed-atom operation as `NotFirstProfile`. Migration: add
  `atom_reads: no_atom_reads` to every `Operation` literal (or a declaration
  function for typed-atom operations); handle the `Result` of `run_tick`
  (an all-first-profile tick always returns `Ok`) and of `key_soundness` (a
  first-profile pair always returns `Ok`); give every candidate of a tick
  with a typed-atom operation a distinct sequence number.
- Added: lowering writes the typed read's bound `U` into the Target IR intent
  as `semanticBound`, a map of exactly `tariff` (`"ambyte-tariff/2"`) and
  `units` (Echo ruling C008, Table 55), in the one current schema:
  `docs/abi/edict-target-ir.cddl` gains `? semanticBound` in
  `target-ir-intent-common`, published in the current contract pack
  `typed-failures-bound-v1` (it was first written into
  `effect-cost-catalog-v1` in place, which is now restored to its bytes at
  `aa8c7cbf`). An intent of a build whose selected configuration is the
  bounded-read kind and declares no `graphReads` carries the field when its
  program is valid and inside the bound's domain. As first written, every such
  intent had to carry it and any calculation refusal prevented emission; the
  C015 entry above supersedes that rule: a program outside the domain lowers
  without the field. A calculation refusal of a program inside the domain, or
  an invalid read maximum, fails lowering with the new
  `TargetLoweringFailureKind::InvalidBound`, naming the subreason, and emits no
  artifact. Which intents carry it follows Echo ruling C012: the application
  build classifies its selected, digest-checked lowering configuration
  (`classify_lowering_configuration`) and lowers with that fact
  (`lower_to_target_ir_for_program_kind`); only the bounded-read kind
  (`compiler-produced-bounded-read/v1` under `echo.dpo@1`) without
  `graphReads` carries the field, for a program inside the domain whose
  V2-resolved read maximum is in `1..=67,108,864` (C008 D3; a V2-resolved
  maximum outside it refuses with `InvalidBound`),
  effect programs and configuration-free paths carry none and do not run the
  calculation, external-action builds are not classified, a malformed
  Echo configuration fails a build that proceeds to provider lowering with
  `TargetConfigurationInvalid`, and a bounded-read configuration declaring
  `graphReads` carries no bound (the owner's decision on proposal N2,
  flyingrobots/echo#1097). The `project` command's Target IR review can
  render `semanticBound`, but `project` has no configuration, so its output
  never carries the field. The tariff is the constant `SemanticBoundTariff::AmbyteTariff2`;
  `SemanticBoundTariff::from_identifier` refuses any other identifier, such as
  `ambyte-oracle-tariff/1`, with `UnsupportedTariff`. The retained
  `node-atom-read` source, copied from Echo into `fixtures/lang/bounded-read/`,
  compiles to an intent whose entry is the 49 bytes written out in the ruling,
  and becomes the eighth Target IR golden (`echo-bounded-read`). The seven
  earlier Target IR goldens and their digests are byte-identical, and the
  provider component inventory, its source digest and the five component
  digests are unchanged. The frozen typed-failures-v1 pack, whose bytes Echo
  publishes, refuses the field: until Echo replaces its schema, a bounded read
  built through Echo's published provider fails its schema check (Echo ruling
  C010). That pack now reassembles from
  `fixtures/target-ir/pre-semantic-bound-target-ir.cddl`. Refs #359.
  The bound calculation follows the council's ruling on #394 and
  flyingrobots/echo#1100: it no longer validates the read's
  `obstructionFailures` list (V1), and it prices a read only for an
  unqualified name defined once, or a name qualified by exactly one imported
  coordinate other than the consuming Core's, whose definition is `Bytes`
  with `max` and no `min` (V2). So in v0 no inline structural read type and no
  explicit minimum carries a bound; such a read is outside the domain. The
  emission also requires C008 D3's range `1..=67,108,864` for every
  V2-resolved read maximum. Closes #394.

- Changed: witness W9 (Section 7.3 of the Ambyte core semantics
  specification), by the owner's decision of 2026-11-30. Its charge assertion
  is `C_oracle = C_Echo = C_specified <= U_compiler <= B`, where `C_specified`
  is derived from the tariff independently of both runtimes: 13 for the
  retained program's five-byte success, 8 for an empty success, 5 for each
  read failure, and the bound 1,048,584. Its successful read must also settle
  and commit in Echo's full tick. While rule P7 stands, a successful typed
  read cannot settle, so W9 cannot yet be met; the resolution is an open
  decision (flyingrobots/echo#1102). W9's status is unchanged. The typed-atom
  amendment lands specification-first under the owner's exception to the
  executable-evidence rule; flyingrobots/amblicit#390 lists every known gap
  between the oracle and the rules. Refs #386.

- Changed: the reference oracle follows the typed-atom rules adopted in #386,
  each change written test-first. Admission of a typed-atom plan applies
  checks S1 to S8 of rule P1 (module `roles`, refusal
  `AdmissionError::Role`). A loop join that would collect a `Bytes` value or a
  typed address is a violation. A `Bytes` value and a typed address are
  permitted call arguments. Under rule P2, an ordering comparison (`<`, `<=`)
  of `Bytes` or of an address is the language failure `operand_type`, which
  replaces the violation the oracle gave before; the test that asserted that
  violation now asserts `operand_type`. Equality on addresses already gave
  `operand_type` through the comparison intrinsic; the typed-atom profile now
  gives it directly, with the same result. New witnesses cover rule P4's
  operands, rule P5's fully pinned mixed version set, rule P7 under the single
  root key, and TA-Cap's four owed cases (ORACLE-TP-020 to ORACLE-TP-023).
  Typed-atom admission and the evaluator share one rule for which steps bind
  a name, and admission refuses a `require` that carries a name.
  Branch witnesses cover S1 for a slot write, S3 for an `if` condition and S8
  for an address in a list literal; the role-walk branches still without a
  witness are named in P1's rule record and in #390.
  The typed-atom run-time rules apply only under that profile; under the first
  profile the evaluator keeps its earlier results, also for a value a
  mistagged slot delivers. `AdmittedContext::admit` enforces rule P5's tariff
  pin (`AdmissionError::TariffNotInProfile`). Tests that cost a plan under a
  synthetic tariff use a test-only fixture route. `AdmittedContext::with_bound`
  is renamed `with_bound_unchecked` and documented as an unchecked interface,
  and Section 1.5 states that an evaluation entered through it is outside the
  admitted path. Existing expectations changed, each required by a rule: `<` on
  two `Bytes` arguments is `operand_type` (P2); a typed-atom plan under tariff 1
  is refused as `TariffNotInProfile` (P5). Not implemented: every
  known gap is listed in flyingrobots/amblicit#390, and the oracle topic
  shelf's table "Admission rules and where the oracle enforces them" gives each
  admission rule with the place the oracle enforces it (35 expanded rows, one a host evidence row; 18 known
  gaps; not claimed complete). P6
  is Echo's rule and has no oracle witness. Refs #386.

- Changed: Section 1.2 of the Ambyte core semantics specification now applies
  Sections 2 to 7 to the typed-atom profile except where the new Section 1.5
  lists a stated difference (owner decision 2026-11-30, option (a) of #386).
  The laws and the L1 proof stay stated for the first profile; Section 1.5
  lists each claim that rests on them, wherever the inherited text states it,
  as not established for the profile, including D8's cross-candidate
  guarantee and D6's composition. A typed-atom context pins `ambyte-tariff/2`.
  Table 1b classifies every section, and Table 1r lists every new violation,
  failure and refusal and where it is raised.
  - Adopted by the owner's decision: TA-Scope, TA-Values (`Bytes`, typed
    addresses, `=` and `!=` on `Bytes`, zero or one attachment per node),
    E-ReadAtom (the typed atom read, each clause cited to Table 6b, Appendix
    A.1 or the `ambyte-tariff/2` decision), TA-Obs (`too_large`, atom
    dependencies, encoding 1, F4's counting rule) and TA-Viol (an adapter
    that delivers more than `M`).
  - Adopted 2026-11-30 by Claude under the owner's delegation, after
    independent counsel (codex) approved them in a third round with no MUST
    outstanding; the owner may overrule them: P1 to P7, on the roles of the
    new values, comparison, the basis domain, a non-address read operand,
    version sets, a bound that is too low (citing Echo ruling C008 as a
    host-profile rule) and key coverage of atom dependencies. P1's admission
    checks are S1 to S8, each read from the plan alone.
  - Changed after the council's rounds, on independent review of #392, under
    the same delegation: Table 1j overrides, for the two new kinds only, each
    inherited sentence that restricts arguments to scalars; and P1 was
    narrowed so that neither new kind may be an element of a list (check S8,
    and a violation when a loop's join would collect one), because a loop can
    return values of different kinds in different rounds.
  - Inherited text: TA-Cap's sentence saying Section 1.2 stays as written is
    corrected; Section 7.4's reference to owner decision 5 now says O10
    superseded it; Section 7.2's oracle test count is a historical note.
  - Records: every new rule record says "tested" only for what a named test
    asserts as ruled, with a "Limit:" clause for the rest. The oracle test
    plan's ORACLE-TP-011 now points to rule P3.
  No price, encoding, first-profile rule or L1 proof text changes. Refs #386.

- Added: rule TA-Cap, Section 1.4 of the Ambyte core semantics
  specification, adopted 2026-11-30. Ruled by Claude under the owner's
  delegation after independent counsel (codex) over two rounds, the first
  blind; the owner may overrule it. A plan of the typed-atom profile that
  contains a typed atom read needs an atom-read capability, granted
  independently of the slot read capability; without it the evaluation is a
  violation decided for the whole plan before any step, with charge 0, no
  reads and no proposal. A host may refuse such a plan at admission but need
  not. Runtimes compare the violation's kind and the missing capability, never
  a digest. The rule does not extend Sections 2 to 7 to the profile and does
  not decide basis mismatch or any order among violations (#386). Table 10
  records one tested case; the oracle test plan lists four owed witnesses
  (ORACLE-TP-020 to ORACLE-TP-023). Refs #382.

- Added: the compiler computes the semantic bound `U` of a bounded typed read
  under `ambyte-tariff/2` (`typed_read_semantic_bound`): `(5 + M) + 2 + 1`,
  added event by event with checked `u64` arithmetic, over the domain of Echo
  ruling C008, including the read's failure table and obstruction arms,
  which must be argument-free coordinate calls. Anything outside the domain refuses with `UnsupportedConstruct`,
  never priced as zero; overflow refuses with `Overflow` and the event. The
  retained `node-atom-read` shape gives 1,048,584, equal to the reference
  oracle's bound. `U` is not emitted: the emitted language artifacts checked by
  the target IR goldens and the five retained provider components are
  byte-identical. The provider component inventory's source digest changes,
  because the lock file is one of its sources.
  Refs #378.

- Added: Appendix A.1 of the Ambyte core semantics specification lists five
  typed-atom test vectors of observation encoding 1 (Table 15): a five-byte
  value, an empty value, and the failures `missing`, `wrong_type` and
  `too_large`, each with its bytes, length and SHA-256 digest. The vectors are
  derived from the written rules and checked by
  `scripts/check-typed-atom-vectors.py`, which shares no code with the oracle;
  the oracle test `typed_atom_observation_vectors_match_the_specification`
  reproduces all five byte for byte, and CI runs the script. Refs #380.
- Added: the Ambyte reference oracle (`crates/ambyte-oracle`) prices plans
  under the published `ambyte-tariff/2`: the twelve prices of
  `ambyte-oracle-tariff/1` unchanged and a typed atom read at `5 + n` tariff
  units, bound `5 + M` (`Tariff::ambyte_v2`). A stored atom of the right type
  longer than its declared maximum is now the language failure `too_large`
  (failure tag `06` of observation encoding 1) with the lookup charge, not a
  violation; an adapter that delivers more than the maximum is the violation
  `AdapterExceededBound`; an attachment that is not an atom is `wrong_type`.
  The specification gains the tariff table, the reworded C1 and the tag.
  `ambyte-oracle-tariff/1` and the first profile's digest vectors are
  unchanged. Refs #358.
- Fixed: under the shared-read schedule with a `/v3` intrinsics catalog, an
  effect with a provider cost template whose input was written as a record
  literal (or a conditional of literals) could not be costed: the build
  refused it with "shared-read Core work is unestablished", because the
  template's `input` side had no type coordinate for the literal. The side is
  now the effect's declared input type from its authenticated signature, used
  only when the input expression establishes no coordinate of its own, so
  every program that compiled before is charged exactly as before (copying
  output, `/v1` and `/v2` catalogs, and the frozen provider contract packs are
  unchanged). A literal input costs the typed-`let` form minus the `let`'s
  node step, its type validations and the local read. Jedit's rope
  ReplaceRange (jedit#410), whose seven effect inputs are record literals,
  now costs as authored. Refs #341.
- Fixed: the `effect-cost-catalog-v1` provider contract pack published by
  #351 could not be loaded by the provider artifact-schema registry. Its
  `/v3` cost rules were recursive (`sum` and `product` inside
  `effect-cost-expr`, `record` inside `effect-cost-type`), and a provider
  package that bound its `intrinsics-document` root failed with
  `SchemaCompileFailed`, so no `/v3` catalog could be used. The rules are now
  generated level by level (`cargo xtask provider-contract-pack --write`) to
  a depth limit of level 10 (`TARGET_EFFECT_COST_MAX_DEPTH`), because
  registry construction work roughly doubles per level. Effect-cost
  admission now enforces the same limit: it read expressions and types to
  level 16 and a type-free measure to 17, and now refuses anything deeper
  than level 10, measures included (`/v3` is unreleased). The schema applies
  the limit to every rule in the catalog; the compiler applies it to every
  rule it reads, which are those of the effects the program uses. Echo's catalog nests to level 6. The current pair was regenerated in place, as the
  pack README directs for the current pair; it was never loadable, so no
  consumer could depend on its bytes. Schema raw SHA-256
  `66f28b74bfa236a534455c36cc12e4dce106e1a3346880638f73b827ffa57a82` →
  `ca33e99928edf8e0eaebdd3032ca1782c07eb84fd9e733a138711d7fcb4e53b8`;
  `manifest.json` SHA-256
  `7eadeaba705879a09f826bf6cbdadb0f8a25d4c3b05e2f720c040bb4013196fa` →
  `6837fbf0b3fdc5ece9be31b5b4e1c4cb6017fa8dc002789c394691091c4ade96`.
  Every frozen pack is unchanged. Tests now bind every root of the current
  pack through the registry and run every `/v3` admission case through both
  direct CDDL validation and the registry.

- Publish the `effect-cost-catalog-v1` provider contract pack. Its
  `intrinsics-document` root admits `edict.target-profile.intrinsics/v3`
  catalogs: every effect intrinsic carries a required `effectCostRule`, and an
  optional `parameters` map declares template parameters. `/v2` catalogs are
  admitted unchanged. The typed-failures pair is now frozen and stays byte
  for byte; tests reproduce it from
  `fixtures/target-profile/pre-effect-cost-target-profile.cddl`. Echo's
  vendored `/v3` catalog passes the new pack (issue #341).

- Fixed: under the shared-read schedule, each iteration of a literal-bound
  loop in an intent whose body holds an effect node was charged a copy of
  its binder's value and the loop body's `Null` result, which warp-core's
  shared executor never charges and Echo's effect-body judge does not count:
  (2 steps, 128 bytes) per iteration for a `U64` binder, so a `require` in a
  loop bounded 3 was (6, 384) above Echo's minimum. An iteration is now
  charged one step, its binder type's validations and the body's nodes.
  Pure intents and the copying schedule are unchanged.

- Fixed: under the shared-read schedule, an effect-body `attempt` arm or
  failing `require` whose payload field value is a record literal (for
  example `{ at: { value: n } }`) was refused with "shared-read Core work is
  unestablished", although it compiled before the arm term was added. Each
  payload field is now encoded at the shape of its value, as Echo's lowerer
  sizes it; such a field adds its literal's work and (2, 133) of encoding for
  `{ value: U64 }` over a `U64`. Scalar payloads, pure intents and the copying
  schedule are unchanged.

- Under the shared-read schedule, an `attempt` in an intent whose body holds
  an effect node is charged its failure arm as Echo's shared executor charges
  it: the payload record's expression step and shell, then its encoding at the
  record type's copying size. An empty arm adds exactly (3 steps, 128 bytes),
  measured on Echo's typed-failure program; the success path adds nothing,
  since the executor binds the result unvalidated. A pure intent's `attempt`
  and every copying-schedule result are unchanged. The README extends the
  shared-read effect formula to `attempt` (issue #341).
- Under the shared-read schedule, a `require` in an intent whose body holds an
  effect node is charged what Echo's shared executor charges on its failing
  path: the payload record's expression step and shell, then its encoding, as
  an `attempt` arm. It was charged its predicate and payload fields only, so
  its minimum could fall below the runtime. An empty payload adds exactly
  (3 steps, 128 bytes) and a one-field `U64` payload `at` (6, 324). A pure
  intent's `require` and every copying-schedule result are unchanged. A test
  now pins an `attempt` arm with a one-field payload. The README extends the
  shared-read effect formula to `require` and to payload fields (issue #341).
- Under the shared-read schedule, align two effect-program terms with Echo's
  runtime charge, which the static minimum must not fall below: an effect step
  whose template replaces the generic charge now keeps its own node step
  (+1 step per such effect node), and each `let` in an intent whose body holds
  an effect node is charged its binding type's `validations`. A pure intent's
  `let` and every copying-schedule result are unchanged. Behaviour change for
  shared-read effect programs on any target, with or without a `/v3`
  template: a `let` of a type the provider value shape cannot express (for
  example text) now refuses with `InvalidBound` ("shared-read Core work is
  unestablished"), as Echo refuses it; a pure shared-read intent's such `let`
  still compiles. The README states the full shared-read effect step formula
  (issue #341).
- Read effect cost parameters from the application's operation
  configuration. An `edict.target-profile.intrinsics/v3` catalog's
  `parameters` map declares each parameter's field path and kind (`uint` or
  `helper`); Amblicit reads only those paths, and refuses a missing or
  wrong-kind value with `InvalidParameter`. A new
  `{ helper: { parameter: name }, of }` measure prices the declared closure
  selector exactly under the shared-read schedule. Under that schedule a
  template now replaces the generic effect charge of its step instead of
  adding to it, plus one (1, 64) empty obstruction payload when the step maps
  any arm, as Echo charges. A type path may name fields inside a list item
  (`then`). Pure-intrinsic admission accepts the `/v3` `parameters` key.
  In a multi-module (linked) build a `helper` value names a function of the
  root module and follows the linker's rename; any other name refuses with
  `InvalidParameter`. The application build now reports effect cost
  refusals with the specific category (for example
  `TargetIntrinsicInvalidParameter`) instead of
  `TargetIntrinsicAdmissionFailed`. Echo's `/v3` catalog is vendored as a
  fixture from echo `44098b15`, on Echo's unmerged draft PR #1029, and must be
  re-vendored when that PR merges.
  Copying-schedule results and `/v2` catalogs are unchanged (issue #341).

- **Breaking (Rust API):** `ParseErrorKind` gains `NestingTooDeep`; an
  exhaustive `match` on it outside `amblicit-syntax` must add the arm.

- **Breaking (source):** sources nested past `MAX_SOURCE_NESTING_DEPTH` (256
  levels, counting the enclosing statement and expression) are refused with
  the parse diagnostic `NestingTooDeep`. Nested in a `let` statement around a
  simple leaf (an identifier or a scalar literal), 254 nested parentheses, `!`, `-`,
  calls such as `f(f(x))`, lists, records, `match` expressions, variant
  payloads, `Option<...>` types or `else if` arms parse and 255 are refused;
  255 chained operators, field accesses, chained calls such as `f()()`,
  ternaries, or nested `if` or `for` statements parse and 256 are refused (the
  syntax shelf has the full table). Before, the only limit was the stack: a
  release build on an 8 MiB main thread accepted about 1,900 nested
  parentheses (#277), and loop-built chains of any length; all of that past
  the new limit is now refused.

- Add the public constant `MAX_SOURCE_NESTING_DEPTH` (256), exported by
  `amblicit_syntax` and re-exported by `amblicit::diagnostic`.

- Stop `amblicit check` from aborting with a stack overflow and no output on
  deeply nested sources (a few hundred nested parentheses in a debug build,
  about 1,900 in release on an 8 MiB stack), which lost the response for every
  input in the request (#277). The `amblicit` binary runs each request on its
  own 64 MiB thread, so the result no longer depends on the platform's
  main-thread stack (1 MiB on Windows); if that thread cannot be started, it
  reports a new `RequestThread` CLI diagnostic and exits 2. The limit bounds
  recursion, not the thread: a library caller that parses untrusted sources
  on its own thread should give that thread a stack comparable to the
  binary's 64 MiB. From #277's measurement, a 2 MiB spawned thread is
  expected to overflow before the limit in a debug build (#301).

- Update the capability-denied provider host from Wasmtime 48.0.8 to 48.0.10,
  fixing the 2026-11-16 RustSec advisories RUSTSEC-2026-0566 through
  RUSTSEC-2026-0573 (patched in 48.0.9) and RUSTSEC-2026-0587 (wasmtime-wasi,
  patched in 48.0.10) without changing enabled features or adding advisory
  exceptions. The `provider-runtime-dependencies` guard now pins 48.0.10 and the
  source-bound provider fixture inventory is regenerated.

- Charge effect steps by provider-published cost templates. An
  `edict.target-profile.intrinsics/v3` catalog may give each effect intrinsic
  an `effectCostRule` over its input and output types, provider parameters and
  the costliest source helper. `admit_target_effect_costs` admits them, the
  application build loads them from the pinned catalog, and the source checker
  and native Target add each template to its effect nodes under both cost
  schedules, so the compiler minimum covers what the provider charges. `/v2`
  catalogs and frozen publications are unchanged and charge as before
  (issue #341).

- Merge identical `use target` imports when flattening a source-module closure.
  Every module that imports one target profile with the same digest now
  shares one alias, so the linked Core module carries a single `target`
  import, as Echo's identity check requires. Two modules that pin one target
  with different digests are refused at link time with the new
  `ConflictingTargetImport` kind. Core bytes do not depend on dependency
  order (issue #342).

- Fix the shared-read cost schedule charging no allocation for values built by
  prelude calls. `core.bytes.concat`, `core.bytes.slice`, text concatenation,
  integer operations and the `Option` operations now charge their result's
  full size in steps and allocated bytes, as the documentation stated and as
  `maxAllocatedBytes` (cumulative logical allocation) requires. Source
  admission and native Target share the meter. Jedit's flat ReplaceRange
  minimum moves from 261,523,656 steps and 175,260,814 bytes to 261,826,990
  steps and 213,473,665 bytes (203.6 MiB) (issue #339).

- Fix native Target refusing shared-read modules that call a target pure
  intrinsic from a bounded `for` body, directly or through a helper, with
  "target pure-intrinsic cost is unestablished or exceeds the step budget".
  Target's intrinsic-cost check now charges a literal-bound loop body once per
  iteration under the shared-read schedule, as the shared-read meter does, so
  a module lowers at its source minimum. The copying schedule still refuses
  intrinsics in loop bodies. Jedit's flat ReplaceRange now passes Target
  lowering at its source minimum of 261,523,656 steps and 175,260,814 bytes
  (issue #337).

- Under the shared-read cost schedule, size a new list shell by the length the
  list can provably have reached instead of its declared maximum. The meter
  tracks length bounds from list literals, appends and concatenations through
  locals, fields, branches, calls and fold rounds, and charges a fold round by
  round. Lists of unknown length are still charged at their maximum. Source
  admission and native Target share the meter, so their minimums stay equal.
  The copying schedule is unchanged. Jedit's ReplaceRange moves only from
  1,245,181,033 to 1,230,030,505 bytes, because its arena starts from the
  closure read (issue #335, level 1).

- Size the provider guest memory limit from the input cap. The application
  build now lets each lowerer and verifier grow guest linear memory to
  64 MiB (was 16 MiB): its 1 MiB input cap times 64 bytes per input byte.
  Echo's lowerer needs about 34 bytes per input byte, linearly, so the old
  limit refused requests above about 450 KB, such as jedit#410's
  ReplaceRange plan. Growth past the limit is still refused with
  `ResourceLimitExceeded`. Other limits are unchanged (issue #333).

- Select the shared-read Core cost schedule from an application build with the
  optional `edict.application/v1` field `"coreCostSchedule":
  "edict.core-cost/v2"`. Omitting the field, or naming `edict.core-cost/v1`,
  produces byte-identical output; any other value is
  `InvalidApplicationConfig`. Under the shared-read schedule, calls to
  imported lawpack helpers and target pure intrinsics are now metered: their
  arguments and result are charged as full copies plus the declared cost
  template. A refused shared-read budget reports the steps and bytes it
  needs. External-action requests remain unmetered and are refused under
  the shared-read schedule. Jedit's rope modules need 1,570,430 steps and
  26,468,042 bytes under it, against 6,457,252,919 steps and 16,528,953,978
  bytes under the copying schedule (issue #330).

- Size the provider response limit from the verifier input cap. Each
  lowerer and verifier response may now carry 1,048,576 provider-authored
  bytes (was 65,536), equal to the 1 MiB input cap, because the package is
  sent back to the verifier. Packages above 64 KiB now build. A response
  above 1 MiB is still refused with `ResponseLimitExceeded`. A package that
  passes lowering but would make the verification request exceed the input
  cap is refused before verification with the new build failure kind
  `ProviderPackageExceedsVerifierInput`. The policy is public as
  `APPLICATION_BUILD_RESPONSE_LIMITS` (issue #329).

- Size the provider-host Wasm fuel ceiling from the input cap. The
  application build now gives each lowerer and verifier call 4,294,967,296
  fuel: its 1 MiB input cap times 4,096 fuel per input byte. The old fixed
  ceiling, 50,000,000, refused real Echo programs such as the echo#972
  `ContentAddressV1` identity fixture, which needs about 70M fuel to lower and
  83M to verify. The ceiling is still one fixed, deterministic constant, a
  guest that never stops still fails with `FuelExhausted`, and every other
  host limit is unchanged. The policy is public as
  `ProviderHostLimits::APPLICATION_BUILD` (issue #326).

- Compile the checked integer forms `checkedAdd`, `checkedSub`, `checkedMul`,
  `checkedDiv` and `checkedRem` over `U8`, `U32` and `U64`. Each lowers to a
  typed `core.integer.checked*` call that returns `Option<T>` under
  `core.option/v1`, so overflow, underflow and division by zero are a `none`
  case the caller must handle. Compile total `min` and `max`, lowered to
  `core.integer.min` and `core.integer.max`, whose results carry their operand
  bounds into later addition proofs. Native Target rechecks every signature
  and bound. The seven names become protected prelude names, so a module
  declaring a function, parameter or local with one of them now refuses
  `SurfaceValidation`. Signed checked forms and provider/runtime support are
  separate work (issue #263).

- Add typed failures to source functions. `failure ClosureTooSmall;`
  declares a failure. `fn f(...) -> T fails ClosureTooSmall` declares the
  exact set the body produces with `fail` and `expect`. An intent maps every
  failure with `let x = f(...) else { ClosureTooSmall => Obstruction };`. No
  other way to fail compiles, and each violation has its own diagnostic kind
  (`UnknownFailure`, `UndeclaredFailure`, `UnraisedFailure`, `UnhandledFailure`,
  `IncompleteFailureMapping`). Core gains function `failures`, the `fail`
  expression and the `attempt` node under `core.failure/v1`. Fallible record
  fields use an `orderedRecord` entry array so their first failure follows
  authored evaluation order; total record maps remain byte-identical. Core
  independently checks the representation choice and unique field names.
  Ordered and
  structured Target IR carry `failureArms` on pure bindings. All of these are
  omitted when unused, so existing artifacts are byte-identical. The provider
  contract pack `typed-failures-v1` publishes the schema;
  `function-preconditions-v1` and earlier packs are unchanged. Echo must implement
  `core.failure/v1` before a failing program can run.

- Preserve typed-failure expression context in Boolean predicates (including
  nested conditional and match arms), both
  comparison operands, and bounded list results propagated with `expect`.
  Native integer signatures admit validated terminal operands in source-accepted
  arithmetic. Failure-map work reserves the largest complete arm separately
  for steps and allocated bytes, retaining each selected payload field's charge.
  The independent intrinsic meter also reserves only its largest complete arm.
  Result-projection verification for ordered Target v2 now binds the full
  Core instruction order and corresponding requirement/effect rows, refusing
  substitutions that could change the first obstruction.

- Compile source `enum Name { A, B }` declarations as named Core variants
  whose cases carry no payload, under `core.variant/v1`. `Name.A` selects a
  case, also through an alias or a linked source module; `Name::A` on an enum
  and `Name.A` on a variant refuse with `TypeMismatch`. Compile `Option<T>`
  with the prelude calls `some`, `none`, `isSome`, `default` and `unwrap`,
  lowered to typed `core.option.*` calls under the new capability
  `core.option/v1`. `unwrap(x)` compiles only where `isSome(x)` refines the
  same local; native Target rechecks every Option signature and `unwrap`
  presence, and fold work now charges Option values. `isSome`, `unwrap` and
  `default` become protected prelude names, so a module declaring a function,
  parameter, intent input or local with one of those names now refuses
  `SurfaceValidation`. Ordered comparisons on Option, enum or variant values, and on
  records and lists that contain one, now refuse `TypeMismatch`; variants and
  records holding them were previously accepted. Option `match` and
  Option-valued intent results remain unsupported; Echo provider and runtime
  support for `core.option/v1` is separate work (issue #261).

- Publish the `pure-intrinsic-catalog-v1` provider contract pack, whose
  `intrinsics-document` root admits `edict.target-profile.intrinsics/v2`
  catalogs: every pure intrinsic, called or not, is monomorphic and carries a
  non-empty `contractVersion` and a `costRule`, and the catalog may publish
  provider-owned `types`. It also carries the function-preconditions Core
  schema. The new pack refuses a v1 catalog; the `function-preconditions-v1`
  pack and every earlier publication keep their bytes and refuse a v2
  catalog. `docs/abi/edict-target-profile.cddl` now defines the v2 catalog,
  and `docs/abi/edict-target-pure-intrinsics.cddl` is removed because its
  rules moved there. Schema acceptance is not provider or runtime support for
  any intrinsic.

- Let target profile `echo.dpo@2` select the structured `echo.span-ir/v3`
  Target IR when the adapter names it (#319), so effect programs with bounded
  `for` loops and statement branches calling `echo.dpo@2.*` intrinsics lower
  to v3. `echo.span-ir/v2` stays the profile's default, and the same program
  under a v2 adapter still refuses with `UnsupportedCoreNode`. The selection,
  lowering and canonical encoder share one profile-to-domain table. Under v3,
  the encoder now also refuses a step whose intrinsic is outside the selected
  profile's namespace, and result projections refuse it with subject
  `<intent>.targetIntrinsic`; v1 and v2 encoding is unchanged. A new golden,
  `echo-dpo-2-structured`, is added; every existing golden is byte-identical.
  Echo's provider support for v3 under `echo.dpo@2` is flyingrobots/echo#947.
- Add function preconditions (#264). A source function may write `where`
  clauses after its return type, as in `fn cut(bytes: Bytes<max=8>, start:
  U64, end: U64) -> Bytes<max=8> where start <= end, end <= len(bytes)`. The
  body may assume them, so subtraction and `slice` are proven in range. Every
  call must prove them from the facts that dominate it, or it refuses with the
  new compiler error `UnprovenPrecondition` at the call. They are never
  evaluated and cost nothing. Core carries them as the optional, hash-significant
  `functions.<name>.preconditions` list, omitted when empty, so every existing
  Core and Target IR golden is byte-identical. Target re-judges them without
  the compiler's proof and refuses forged Core with `InvalidCoreIdentity`.
  Provider contract pack `function-preconditions-v1` publishes the schema;
  `bounded-state-fold-v1` and earlier packs are unchanged and refuse the field.
  The language specification defines the syntax, proof rule and Core shape,
  and carves function `where` out of `EDICT-LANG-WHERE-001`.

- Let source bind an effect whose authenticated signature declares no failures
  without a failure map: `let done: fx.Done = fx.ensureNode(input);` compiles
  to a Core effect node and a Target IR step with empty obstruction maps. This
  makes Echo's five mutation intrinsics (`ensure-node`, `create-node`,
  `replace-atom`, `ensure-edge`, `replace-edge`), which only emit mutation
  intents and have no runtime obstruction path, callable from source. An
  effect that declares any failure still reports
  `EffectWithoutFailureMapping` without its map, and a failure-free effect
  used inside a larger expression is still refused. Echo still has to publish
  a provider profile whose catalog carries these intrinsics (Echo #985).

- Select target profile `echo.dpo@2`, Echo's effect profile. It lowers only
  to the ordered `echo.span-ir/v2` Target IR, and its effect intrinsics are
  named `echo.dpo@2.*`; each Echo profile refuses the other's intrinsics with
  `UnsupportedTargetIntrinsic`, and `echo.dpo@2` refuses other domains with
  `UnsupportedTargetIrDomain`. The canonical encoder now admits an ordered or
  structured artifact under any profile that selects its domain, rather than
  under `echo.dpo@1` only. `echo.dpo@1` and `gitwarp.ref_crdt@1` are
  unchanged. `amblicit_syntax` exports `ECHO_DPO_2_TARGET_PROFILE`; the
  in-process `BuiltinTargetLowerer` seam still serves only `echo.dpo@1` and
  `gitwarp.ref_crdt@1`. Amblicit ships no `echo.dpo@2` provider; a complete
  build needs Echo's provider package (Echo #985).

- Lock rustix 1.1.6, fixing RUSTSEC-2026-0486 without adding an advisory
  exception. Regenerate the source-bound provider fixture inventory and its
  Rust guest components with the pinned fixture toolchain.

- Admit compiler-owned result projections for structured Target v3
  operations, selected explicitly as for v2. Projection
  emission and independent verification require the Core body's nested
  instructions to match the Target `executionOrder` tree node for node, and
  retain only root-scope result sources; loop and branch locals cannot escape
  into application output. The application builder's existing projection
  binding now accepts these operations, but a public build still fails at
  Echo's provider, which refuses v3; structured provider support is tracked
  by Echo #947. Every intent in a v3 artifact, including one without loops or
  branches, now takes this stricter check (for example, obstruction arm values
  are compared), and a v3 header without a valid structured execution order
  refuses with subject `<intent>.structuredHeader`.

- Add `listLen`, proof-checked `listAt`, capacity-preserving `listAppend` and
  bounded `listConcat` for immutable authored worklists under `core.list/v1`.
  Source and native Target independently validate types, guards and checked work
  budgets, including invariant fold accumulation and nested/nominal elements.
  List-capable modules account for record-shorthand reads and all intents.
  Byte primitives and result-projection limits retain their existing meanings;
  executable provider/runtime support remains Echo #946.

- Admit explicitly required target pure intrinsics through public application
  builds. Catalog locations stay inside the provider package; the selected,
  adapter-bound profile supplies their pin. Invalid contracts fail before
  publication, and validated facts reach both Core compilation and Target IR
  lowering. Provider/runtime execution remains a separate requirement.

- Fix native Target fold cost checking after an effect. Nullary obstruction
  annotations retain their existing authority semantics and receive bounded
  label/binder charges instead of being mistaken for pure helper calls. Ordinary
  expressions and malformed annotations still require valid authority.

- Add first-order bounded state iteration `fold(initial, step, N)` through source
  closures, explicit Core and native Target validation. Provider/runtime execution
  remains downstream. The reserved name, new Core variant and new TypedModule
  capability field require consumers to update; the fold-capable schema is a
  separate digest-selected publication.

- Preserve folds through authenticated source-closure compilation. Resolve local
  and imported source step helpers with hygienic function identity while retaining
  callback and dynamic-bound refusals.

- Derive sized target-intrinsic operand bounds from the independently validated
  fold state, so a bounded byte accumulator can be passed directly to a costed
  intrinsic instead of being refused as unestablished work.

- Report structured compiler errors for malformed direct intent folds during
  cost preflight instead of silently omitting the invalid intent.

- Independently bound Core evaluation steps and storage in fold-capable modules.
  Native Target counts ordinary/transitive helpers, nested folds, state validation
  and iteration overhead, rejects arithmetic overflow and exact-budget overruns,
  and uses only validated adapter budgets for imported helper work. Unsupported
  accounting shapes refuse instead of contributing zero. Provider/runtime
  execution and effect admission remain separate.

- Reserve `fold` as a prelude name. The new `CoreExpr::Fold` variant and
  `TypedModule::required_core_capabilities` field require downstream exhaustive
  Rust consumers to update. Initial values keep the language's existing
  structural-record and nominal-variant compatibility rules. Provider/runtime
  execution and runtime admission remain separate gates.

- Publish the fold-capable provider contract pack separately from existing
  digest-pinned packs. Preserve the earlier publication bytes and reproduce them
  with the frozen pre-fold Core schema. Schema acceptance is not runtime support.

- Accept fold initial values whose bounds fit the declared step state, including
  empty bytes for a bounded byte accumulator. The step parameter and return type
  remain invariant, and oversized initial values still refuse. Native Target
  validation is distinct from provider/runtime execution.

- Add exhaustive nonrecursive variant matching to source/Core and native Target
  validation, including arm-local payloads and direct-match dispatch budgets.
  Bare integer arms infer their width from typed peers in either arm order.
  Native Target rejects incompatible match results in untyped metadata while
  preserving compatible empty/nonempty list and record alternatives. Intrinsic
  cost accounting uses the largest bound across match arguments, including lists.
  Recover scalar fields from matched records even when sibling fields hold lists.
  Provider/runtime matching remains separate.

- Add acyclic source variant declarations and checked constructors with exact
  case and optional-payload identity through canonical Core and native Target IR.
  Aliases and source-module coordinates retain their original type identity;
  distinct same-shaped variants cannot substitute at helper arguments or returns.
  Duplicate/zero-case sets, unresolved payloads, cycles and excessive expansion
  refuse. Staged checking preserves duplicate diagnostics and reports independent
  unresolved payloads without emitting partial types.
- Bound variant helper storage conservatively, including metadata and the largest
  payload. Exact allocation/step boundaries are tested. Variant-valued intent
  outputs refuse `UnsupportedSourceShape` with or without helpers; genuine
  arithmetic overflow remains `InvalidBound`.
- Require the hash-significant `core.variant/v1` capability for variant-bearing
  Core, including unused declarations. Target independently rejects missing
  metadata as `InvalidCoreIdentity` and unknown capabilities as
  `UnsupportedCoreCapability`.
- Refuse variant-bearing application-result projections during emission and
  independent verification. Internal variant computation can still lower to
  native Target IR. The CLI displays constructor type, case and optional payload.
  Recursive variants, provider/runtime matching and variant-valued
  application-result encoding remain separate implementation work.

- Add `at(bytes, index) -> U8` with a strict proof that the U64 index is below
  the exact operand's length. Conditional and short-circuit guards stay scoped
  to the expressions they dominate; Target independently rechecks untrusted
  Core, including forged bounds and helper guards. `at` survives source-module
  linking and is now a protected prelude name. Provider/runtime
  execution remains a separate gate. The shared expression-level conditional
  proof scope also admits proven positive-arm subtraction, addition and slicing;
  their opposite arms remain unproven. Statement branches and `require` do not
  contribute new proof facts.

- Authored `U8` scalar values and `u8` literals now preserve the existing Core
  unsigned-byte domain, including context-typed values and source-helper
  results through authenticated source-module linking. Out-of-range, negative
  and cross-width values refuse before Core. Functions, parameters and locals
  cannot shadow the U8 prelude name.
  TextMate and Tree-sitter recognize the suffix as one numeric token. Byte
  lookup is available through `at`; U8 arithmetic and participant runtime support
  remain separate.

- Pin the capability-denied provider host to Wasmtime 48.0.8, fixing
  RUSTSEC-2026-0422, RUSTSEC-2026-0423 and RUSTSEC-2026-0424 without
  changing its enabled features or adding advisory exceptions. Regenerate the
  source-bound provider fixture inventory and its Rust guest components with
  the pinned fixture toolchain.

- **Breaking:** stage 3 of the Amblicit rename renames the source extension
  and the editor grammars. Source files use `.amblicit` in place of `.edict`.
  A CLI directory input now selects only `.amblicit` files by default: the
  default `directoryExtensions` is `[".amblicit"]`, and the CLI does not fall
  back to `.edict`. An inline `source` record without `name` now reports
  `inline.amblicit`. The TextMate grammar is
  `grammars/textmate/amblicit.tmLanguage.json` with the scope
  `source.amblicit` and token scopes ending in `.amblicit`. The Tree-sitter
  grammar is `amblicit` in `grammars/tree-sitter-amblicit` and exports
  `tree_sitter_amblicit`. The VS Code/Cursor extension is `amblicit-vscode`
  with the language id `amblicit`. To migrate, rename `.edict` files to
  `.amblicit` (for example, in Bash:
  `git ls-files -z -- '*.edict' | while IFS= read -r -d '' f; do git mv -- "$f" "${f%.edict}.amblicit"; done`,
  which keeps file names with spaces intact) and update the source paths in
  `edict.application/v1` manifests. A caller that must still check a
  directory of `.edict` files can set `"directoryExtensions": [".edict"]`.
  Uninstall the `flyingrobots.edict-vscode` extension and install
  `amblicit-vscode`, and update any editor configuration, theme or query that
  names `source.edict`, the `edict` language id or `tree_sitter_edict`. Wire
  identifiers (`edict.*/vN`), the WIT package `edict:target-provider`,
  canonical bytes and digests do not change. The CLI golden fixtures and the bundle digest golden
  change only in the source path text. The
  [name decision](docs/design/amblicit-name.md) lists the current names.

- **Breaking:** stage 2 of the Amblicit rename renames the packages, the
  facade library and the CLI binary. The package `flyingrobots-edict` is now
  `flyingrobots-amblicit`, with the library name `amblicit` in place of
  `edict`. `edict-cli`, `edict-syntax`, `edict-provider-schema` and
  `edict-provider-host-wasmtime` are now `amblicit-cli`, `amblicit-syntax`,
  `amblicit-provider-schema` and `amblicit-provider-host-wasmtime`, in
  `crates/amblicit*`. The CLI binary `edict` is now `amblicit`. To migrate,
  build with `cargo build -p amblicit-cli` and run `target/debug/amblicit`,
  write `use amblicit::…` in place of `use edict::…` (and `amblicit_syntax::`
  in place of `edict_syntax::`), and depend on
  `flyingrobots-amblicit`. The `--help` usage text and the invalid-argument
  message now name `amblicit`. Wire identifiers (`edict.*/vN`), canonical
  bytes, digests, golden artifacts, diagnostic kinds, the `.edict` source
  extension and the editor grammars do not change. The stdin cap environment
  variable `EDICT_CLI_MAX_STDIN_BYTES` is now `AMBLICIT_CLI_MAX_STDIN_BYTES`;
  the old name is no longer read. The
  [name decision](docs/design/amblicit-name.md) lists the current names.

- Rename the project to **Amblicit** (slogan: *Use only as declared.*). This is
  stage 1 of a staged rename: the root `README.md` uses the new name, and the
  documentation router links to the name decision. Crate names, the `edict` CLI, `.edict` source files and
  `edict.*` wire identifiers do not change in this stage. The
  [name decision](docs/design/amblicit-name.md) lists the stages and the
  current and planned names.

- Add explicitly selected `echo.span-ir/v3` structured Target IR (#267). Bounded
  `for` over `List` and statement `if` lower to `for`/`branch` entries in a
  nested `executionOrder` that references the existing instruction tables by
  id and carries the Core binder, iterable, bound and predicate. Loop-body and
  arm locals are scoped to their block; Core validation and the canonical
  encoder check nested blocks independently. Value-yielding branches, non-null
  control block results, coordinate loop bounds (`coordinate_loop_bound`,
  since Target has no authenticated constant values; the v3 encoder and the
  current schema also refuse them) and external requests refuse under v3; an
  empty `all`/`any` anywhere in a v3 intent (branch or requirement predicate,
  loop iterable or other expression) refuses in v3 lowering
  (`empty_predicate_aggregate`) and in the v3 encoder, an intent whose loops
  and branches hold no instruction refuses with `NoTargetSteps` in v3 lowering
  and the v3 encoder, an ordered comparison of non-integers (including in any
  source function of a v3 module) refuses in v3 lowering
  (`inadmissible_comparison_operator`) and, for provably non-integer operands,
  in the v3 encoder, an obstruction binder reusing any identity introduced in
  the intent, or reused by a later one, refuses in v3 lowering and the v3
  encoder, and lowering never returns a v3 artifact its encoder refuses
  (`canonical_nesting_depth` for nesting, otherwise
  `structured_artifact_unencodable`); an intrinsic call in a loop body refuses
  even when its admitted cost is zero. **Breaking (Rust API):**
  `TargetIrIntent::execution_order` is now `Option<Vec<TargetIrOrderEntry>>`;
  v2 still encodes a flat array of ids with unchanged bytes, and v1/v2 keep
  their `for`/`branch` refusals. A new `structured-control-v1` provider
  contract pack adds the v3 schema root; prior packs are byte-identical. Its
  recursive order-entry choice dispatches `for` and `branch` entries on their
  `kind` tag, so the production provider schema registry constructs that pack,
  and its phased `targetIrArtifact` shapes refuse the v2 and v3 domains so
  neither can omit its required order. Echo's provider refuses v3, result
  projections do not yet support structured intents, and no runtime execution
  is claimed.

- Admit target-catalog pure intrinsics: `admit_target_pure_intrinsics` accepts
  exactly the required contracts, at exact versions, from catalog bytes that
  match a trusted pin, and refuses unknown, effectful, incomplete or mismatched
  contracts, including any type nested at any depth or inside a provider
  record that does not resolve, and any target or catalog reference that is
  not fully digest-locked. Source calls them as `alias.name(...)` through an exact
  digest-locked `use target` import; arguments are ceilings that accept narrower
  operands, and the compiler and Target each charge calls from operand bounds
  they establish; a conditional of literals is bounded by its larger branch. A
  new `edict.target-profile.intrinsics/v2` catalog
  (`docs/abi/edict-target-pure-intrinsics.cddl`) adds `contractVersion`,
  `costRule` and provider `types`; v1 catalogs and published provider contract
  packs are unchanged.

- Add bounded list literals `[a, b]`, typed against an expected
  `List<T, max=N>` and lowered to Core `list` expressions. Order and duplicates
  are preserved; excess cardinality, wrong items and missing context reject, and
  Target independently validates the count and every element.
- **Breaking:** `count` is now a reserved prelude name. Source that binds
  `count` (a `let`, a parameter, a `for` binder or an obstruction binder) now
  fails surface validation with `ShadowedName`; rename the binding, for example
  to `total`.
- Add the `count(bytes, b"x")` prelude: a bounded single-byte occurrence count
  over `Bytes<max=N>` with an exactly-one-byte literal needle, lowering to
  `core.bytes.count` with a U64 result bounded by `N`. Source and Target
  addition proofs use that bound, resolving the operand coordinate through the
  type table. Scans are charged once, the needle literal is charged like any
  operand, and Target refuses forged operands, needles and results. Runtime
  support remains separate.
- Proven unsigned bounds now travel with `let` bindings in intent and function
  bodies, in both the compiler and Target.
- Pin wasmtime 48.0.7, fixing RUSTSEC-2026-0378 and RUSTSEC-2026-0379.

- Lower proven same-width U32/U64 sums to `core.integer.add` and independently
  validate no-overflow bounds at the Target IR boundary. Unproved sums refuse
  rather than wrapping; provider and runtime acceptance remain separate.

- Preserve primary conditional-branch and complete concatenation-bound errors before failure-map guidance, including nested expressions and the UTF-8 byte predicate.

- Check effect output families for concatenation, length, slicing and unsigned subtraction before failure-mapping advice, including exported field projections and mismatched string/byte concatenation peers and nested concatenation family requirements.

- Check authenticated effect result field paths and their enclosing type constraints before failure-map guidance.

- Check unsuffixed comparison literals against authenticated effect output types and numeric ranges before advising a failure map.

- Label filtered effect failure guidance as domain-mappable failures; mixed authority classes remain excluded from the advised map.

- Check direct bare effect comparison outputs against their peer before failure-map guidance, preserving symmetric comparison rules.
- Add an application-owned configurable-cell example command and how-to with checked Unicode/byte limits, derived result budgets, repeatable public lawpack/application builds, and pinned Echo provider witnesses.
- Retain a surviving yield arm's known annotation mismatch after its peer fails; keep UTF-8 operand errors visible under unavailable outer annotations.

- Retain independent explicit-value and shorthand diagnostics on duplicate obstruction payload keys.

- Reject overflowing string concatenation bounds with InvalidBound, including independent operands visited during error recovery.

- Preserve independent obstruction-arm diagnostics when a failure map contains duplicate keys, without publishing a recovered map.

- Preserve independent branch-yield statement errors after an effect profile refusal, while retaining predicate and yielded-value profile checks.

- Retain independent argument errors after helper resolution fails, without inventing parameter types or constructing a call.

- Preserve independent supplied-argument diagnostics after source/imported helper arity errors, without constructing invalid calls or inventing types for extra arguments.

- Preserve independent effect-binding diagnostics after a rejected operation profile, without constructing the rejected effect in Core.

- Recover failed lexical let bindings without reporting dependent name errors or inventing Core values. Preserve independent record siblings and non-record annotation mismatches, branches, annotated yield branches, logical/comparison/concatenation operands, require failure arms and later source-function statements; distinguish failed returns from absent returns. Preserve contextual-yield type context in both branch orders and conditional siblings, closed-record key mismatches, poisoned reason-root suppression, subtraction siblings and duplicate payload names. Preserve later helper arguments and independent invalid-annotation initializer errors, and poison failed external-action request binders. Check independent request clauses even after an earlier clause or annotation fails. Retain independent argument errors when imported parameter types are unavailable. Prevent poisoned callee roots from resolving outer helpers while preserving independent argument errors. Retain independent byte-slice operands, loop-body failures and obstruction-map errors after unavailable effect inputs. Keep intrinsic concatenation, byte-input and comparison-width errors visible through unavailable outer annotations. The complete recovery requirement still awaits its production-path audit and final review.

- Correct the retained study validation helper to remove staged deletions and old rename paths from copied validation snapshots.

- Signature mismatch spans identify exactly the effect call, excluding its enclosing binding and failure handler.

- Add typed first-difference detail to explicit effect signature `TypeMismatch` diagnostics, retaining the kind and call span. Build diagnostics expose optional `signatureMismatch` metadata; strict schema consumers must update their schema. `edict-syntax::CompilerError` struct-literal users must initialize its new optional field.

### Changed

- Propagate predicate output requirements into direct and conditional effect calls before failure-map guidance; describe only domain-mappable names in the current contract.

- Use authenticated contextual input/output types for effect diagnostics; distinguish validated empty effect surfaces and name only domain-mappable failures in map guidance.

- Validate bare semantic-effect input expressions and exported input types before failure-map guidance.

- Check intent profile permissions before failure-map guidance in all bare effect expression positions.

- Reject unsupported effect call arity before recommending failure-map syntax.

- Reject explicit semantic-effect type arguments before suggesting an unsupported failure-map rewrite.

- Report `EffectWithoutFailureMapping` for exact imported effects used as pure
  calls in intent bodies, with declared failure names and the call span. Generic
  effects and effects in pure contexts report `UnsupportedSourceShape`,
  preserving their unsupported execution boundary. Zero-failure effects
  report the unsupported binding shape instead of suggesting an empty map.
  Unknown-effect `MissingContextFact` diagnostics list available exact-owner
  effects under the selected alias. This changes primary guidance only; effect
  authority, signature compatibility, and dependent-error recovery remain unchanged.

- Check every ordinary intent result against its declared canonical-CBOR output
  budget, including UTF-8 expansion, exact headers, nested records/lists, and
  nominal representations. Oversized or overflowing results now report
  `InvalidBound` without requiring source functions. Direct external-action
  request results retain their separate protocol boundary; opaque requests
  nested in ordinary results reject. Corrected positive fixture budgets and
  regenerated their dependent digest closures. Old producer locks remain
  frozen; new compiler/old lawpack combinations can reject impossible results.
  No runtime input-validation or complete allocation claim is added.

- Application builds emit individual structured parser and compiler diagnostics
  with byte spans and separate source file/line/scalar-column locations. Existing
  summaries and build exit code remain; terminal counts include each emitted
  error. Diagnostic and event schemas now include build records.

- Explain the `edict.lawpack/v1` domain-framed manifest identity in import
  guidance. `SourceImportMismatch` now names the required domain and exact
  manifest digest, preserving the failure kind and import digest path.

- Added first-order nongeneric source pure functions with ordered typed
  parameters, immutable bindings and terminal returns. Source-owned Core bodies
  retain call authority, alpha-normalized identity, conservative checked costs,
  bounded nonrecursive graphs and independent Target validation. Function-free
  Core bytes and the prior provider publication remain unchanged; providers
  must explicitly adopt the new function-bearing contract. This does not claim
  Echo runtime support or complete Jim buffer/rope behavior. Well-typed
  non-Boolean predicates report `ExpectedPredicate`; rejected pure-function
  statements and graph failures retain precise source ownership. Request-bearing
  shapes in function-bearing modules report `UnsupportedSourceShape` rather
  than arithmetic overflow; this does not broaden their accepted subset.

- Made pure-helper call-depth validation independent of traversal order by
  accounting for each shared suffix's full height. Paths of 128 helpers remain
  valid; paths of 129 reject with `InvalidPureFunctionBody` even when their
  suffixes were visited earlier. Independent helpers retain separate depth
  allowances, and recursive helper graphs still reject.

- Adopted pinned Bunny 0.6.0 as the normative checked Q32.32 numeric foundation
  and exposed raw fixed-point evaluation through the Rust facade, with explicit
  overflow and division-by-zero failures. Existing integer semantics and Core
  artifacts are unchanged; fixed-point source syntax and Target instructions
  remain unsupported. The workspace, CI and current-source consumer witness
  now require Rust 1.96 for the dependency.

- Added bounded raw-byte `+`, preserving operand order and exact coordinates in
  Core and Target with a checked sum of operand maxima. Overflow, narrowing,
  wrong operand families and forged Target calls fail closed. This generic
  compiler capability does not add runtime concatenation or text semantics.

- Byte-slice proof-scope regression checks now identify the exact rejected
  basis, input-predicate or later-intent call and retain a compiling control.

- Core integrity validation and Target totality now bound combined expression,
  predicate and nested-block descent at 128 edges. Over-limit public Core
  returns a structured depth failure before canonical or Target traversal.
  Canonical encoding maps this earlier integrity failure to `UnsupportedValue`,
  including nested requests that previously reached its container-depth refusal.

- Byte-slice type diagnostics now identify each invalid operand, including
  separate errors when both endpoint types are wrong.

- Added proven half-open `slice` over bounded raw bytes, preserving the operand
  maximum and explicit U64 endpoints through Core and Target IR. Source and
  Target independently require exact input-domain proof; invalid signatures,
  unavailable operands and pre-proof evaluation fail closed. This compiler
  capability does not supply runtime slicing, UTF-8 semantics or new provider
  pins.

- Added explicitly selected `echo.span-ir/v2` ordered Target IR for interleaved
  effects, pure bindings, and dependent guards. The canonical artifact binds an
  exact instruction order and rejects malformed dependency references. Legacy
  v1 artifacts retain their byte identities and pre-step restrictions. The CLI
  exposes the new order and its binding payloads. This compiler capability does
  not add Echo execution support or change existing consumer producer pins.

- Avoided exponential repeated byte-length validation through nested conditional
  predicates while retaining inner local-authority refusal.

- Lowered `len` on bounded structural Bytes to a generic U64 byte-length
  operation with exact operand identity. Target validation independently
  checks the signature, byte shape, local authority, and result width before
  preserving the operation in its pure bindings and projection.

- Removed exponential repeated Target IR operand validation for nested unsigned
  arithmetic, including conditional and record-field operands, while preserving
  malformed literal and reference rejection.

- Independently validated unsigned subtraction in raw Core before Target IR
  construction, preserving widths and operands and rejecting invalid signatures,
  unproven underflow, and input-proof scope leakage. This does not add Echo
  execution support or change a consumer producer pin.

- Lowered same-width unsigned subtraction into Core only when exact operands,
  ordered literals, or dominating conjunctive input constraints prove no
  underflow. Proofs are isolated to each intent body; signed, mixed-width, and
  unproven differences reject. Target support remains a separate boundary.

- Upgraded the capability-denied provider host to exact Wasmtime 48.0.4 for
  RUSTSEC-2026-0316 and RUSTSEC-2026-0327. The workspace now requires Rust 1.95,
  matching that dependency's minimum; the explicit host feature set is unchanged.
  Historical component-fixture producer pins remain unchanged.

- Reused release preparation's calendar validator in the policy structural
  guard, rejecting impossible target dates in manually edited policy blocks.
- Completed the Rust facade value-model exports for Core, Target IR, result
  projections, decoded canonical values, and diagnostic spans, allowing
  consumers to construct artifact inputs and inspect operation results.
- Kept the Rust facade package version, exact implementation dependency, and
  lockfile entry synchronized during release preparation, so the prepared
  workspace resolves without repairing its lockfile.
- Parsed release-policy fields as TOML values so comments and string contents
  cannot impersonate required scope/non-goal lists. Reconciliation and the
  structural guard now consume the same parsed string arrays.
- Rejected missing tags for published release-policy blocks even when other
  release tags remain present, while retaining untagged prep/planned blocks.
- Moved release preparation's clock read to the CLI boundary and made default
  UTC dates deterministic under an injected clock, including structured clock
  range failures and explicit-date precedence.
- Rejected noncanonical release-prep dates such as `2026-1-001` with the stable
  `InvalidIsoDate` classification before release file I/O; all date grammar
  and calendar failures now share that classification.
- Exposed structured release-date findings with stable kinds, tag and surface
  identities, and expected/actual values. The CLI renders diagnostic text at
  the command boundary while retaining the existing failing/advisory split.
- Preserved historical release policy blocks by tag identity while allowing
  additional completed release-prep blocks, so preparing a new release no
  longer fails a frozen total-count assertion.
- Updated the capability-denied provider host from Wasmtime 46.0.2 to 46.0.3
  after RUSTSEC-2026-0268 and RUSTSEC-2026-0269 made the prior exact pin fail
  the mandatory supply-chain gate. The direct feature and single-owner
  dependency boundary remain unchanged.
- Lowered bounded source-ordered pure Core bindings into generic Target IR with
  exact compiler-local identities, expressions, helper and conditional
  dependencies, semantic closure, canonical identity, and independently
  verifiable result-projection sources. Malformed binding graphs, dangling
  results, type-incompatible binding values, cross-class local-identity
  collisions, substituted or reordered target bindings, duplicate identities,
  and closure stripping now fail before provider invocation. The public
  application boundary proves that only operation profiles required by compiled
  Core contribute a target configuration. Effect-free adapters now supply their
  operation-profile target configuration to application provider inputs instead
  of requiring a synthetic runtime effect, and configurations owned only by
  adapter profiles whose Core mapping is not required by the compiled
  application no longer create false application-build ambiguity.
- Replaced sentinel external-request schema and reconciliation identities
  with generator-owned canonical artifacts. External-action application builds
  now require an exact `externalActionResources` closure, independently validate
  each closed resource meta-contract and domain-framed digest, and fail before
  publication on missing, duplicate, disconnected, substituted, opaque,
  non-canonical, sentinel, mutated, or over-budget resources.
- Hardened result-projection admission with immutable emitted artifacts,
  bounded recursive decoding, shared compiler input identity, reuse of the
  compiler-computed semantic closure, and provider-schema parity for positive
  output bounds, flat-record size, and source-path depth.
- Rejected many-to-one target obstruction mappings before Target IR emission so
  failure-coordinate collisions cannot silently discard an obstruction arm.
- Hardened standalone application builds around complete lawpack dependency
  closures, selected target-adapter identity, all provider-bound schema roles,
  pure-helper call closure, canonical settings and application paths, mapped
  target obstructions, exact verifier acceptance, safe provider roles, shared
  domain-framed artifact identities, and rollback-safe package/report
  publication.
- Release dates across `CHANGELOG.md`, `docs/topics/release-process/policy.toml`,
  `docs/releases/*.md`, and the `xtask` release guards now record the actual git
  tag dates (2026-06-21 through 2026-06-30) instead of the planned biweekly
  schedule that ran to 2026-11-04. The `target_date` field keeps its name but now
  holds the date the release was tagged, so `RELEASE-REQ-008` is restated
  accordingly. The tag date is not the GitHub Release publication timestamp:
  `v0.4.0-alpha.1` was tagged 2026-06-25 and published later the same day, and
  release notes keep that publication timestamp separately. Tag dates are read in
  UTC so a local run and a CI run agree; `v0.4.0-alpha.1` is the one tag where
  that matters, resolving to 2026-06-24 in PDT and 2026-06-25 in UTC.
- `cargo xtask release-prep` no longer derives the scaffolded date by adding
  fourteen days to the last recorded release. That extrapolation assumed
  `target_date` held a planned date on a biweekly cadence; now that it records
  when a release was tagged, extrapolating produced a date in the past. The
  command takes `--date YYYY-MM-DD` and otherwise uses today's UTC date.
- The local `cargo xtask verify` gate now schedules one default workspace test
  pass, which already includes doctests, instead of repeating every workspace
  doctest in a second Cargo invocation.
- Selected provider component identities now borrow their validated manifest
  directly rather than the temporary proof handle used to authorize selection,
  so callers can discard that handle after obtaining the opaque selection.
- Canonical-CBOR encoding and decoding now accept at most 128 nested values and
  return the stable `NestingLimitExceeded` kind beyond that bound. Provider
  artifact validation uses the same bounded decoder before digest computation.
- The parser now accepts first-class obstruction-strand source syntax:
  `require ... else continue obstructed { reason: ... }`. The form is preserved
  as a distinct `RequireElseArm::ContinueObstructed` source AST arm, requires
  exactly one `reason` field, rejects duplicate `reason` fields, and remains
  contextual to a `require ... else` arm. Helper-shaped constructors such as
  `continueInObstructedStrand(...)` remain ordinary terminal obstruction
  targets. Echo receipts, runtime execution, and editor projection remain
  deferred.
- Core lowering now represents `require` statements as explicit Core require
  nodes with terminal and preserved-obstruction failure arms. The canonical Core
  preimage distinguishes `else <obstruction>` from
  `else continue obstructed { ... }`, binds stable reason kinds and canonical
  payload fields, rejects duplicate payload fields before Core digesting, and
  keeps non-semantic formatting out of Core digests. Runtime receipt behavior
  for obstruction strands remains deferred.
- Echo Target IR lowering now represents supported Core `require` guards as
  explicit Target IR requirements with terminal and `continueObstructed` failure
  dispositions. Canonical Target IR bytes and digests now bind requirement
  predicates, reason kinds, reason payload values, and terminal-vs-preserved
  disposition, while targets without requirement support reject with a stable
  `UnsupportedTargetFeature` failure before artifact emission. Requirements
  after a target step, including requirements whose predicate or reason payload
  reads a target step output, reject until Target IR owns an ordered or
  step-attached guard shape. Echo runtime receipts, admission, scheduler
  counterfactuals, and editor projection remain deferred.
- The obstruction-strands design note now formalizes the cross-project taxonomy
  separating not-admitted scheduler counterfactuals, admitted obstructed strands,
  and hard rejections. The taxonomy records authority boundaries only; it does
  not add Edict-owned runtime execution, scheduler exploration, Graft
  projection, jedit display, Continuum settlement, or XYPH settlement behavior.
- Added the `edict` CLI `project` operation for editor-facing JSONL
  projection over dirty source records. It can emit syntax spans, diagnostics,
  Core review JSON plus canonical Core digest, and Echo Target IR review JSON
  plus canonical Target IR digest without requiring the source to exist on disk;
  compiler and lowering failures are structured projection data on stdout, not
  CLI transport failures. The projection review JSON is not a canonical hash
  contract. Syntax-only lexical failures now emit visible diagnostics projection
  data, and CLI-input failures for known `project` requests report
  `command: "project"` in their diagnostic and status records. Explicit `null`
  values for object-valued compiler settings such as `compilerContext` and
  `target` are rejected before serde can treat them as absent values, and the
  settings schema now rejects empty `project` emit lists. The help record now
  scopes exit code `1` to `check` diagnostics because `project` compiler
  diagnostics are projection data and exit `0`.
- The `edict` CLI now bounds stdin before request parsing with a default 8 MiB
  cap and an `EDICT_CLI_MAX_STDIN_BYTES` override. Over-limit input fails with
  the stable `InputTooLarge` CLI diagnostic and exit 2, pinned by
  `CLI-REQ-010` / `CLI-TP-016` and `fixtures/cli/12-input-too-large`.
- The `edict` CLI now documents its trusted local request boundary and accepts
  optional compiler setting `inputRoot` to confine path, path-list, directory,
  and glob inputs. Inputs resolving outside that root fail with
  `InputPathOutsideRoot`, exit 2, and are pinned by `CLI-REQ-011` /
  `CLI-TP-017` plus `fixtures/cli/13-input-root-outside`; explicit JSON `null`
  for `inputRoot` is rejected as `InvalidSettings`, and non-file glob matches
  are skipped before root-confined canonicalization.
- The `edict` CLI now builds its JSONL check-result, diagnostic, status, and
  info records from typed `Serialize` structs instead of post-construction
  `serde_json::Value` mutation, while preserving the existing byte-for-byte
  golden output.
- The `edict-cli` production targets now deny `clippy::unwrap_used` and
  `clippy::expect_used`, and the parser's `self.expect` helper is documented as
  a fallible token-matching combinator rather than a panic primitive.
- CI now includes a dedicated `cargo deny check` supply-chain job backed by
  `deny.toml`, enforcing RustSec advisories, yanked crates, license allowlisting,
  duplicate-version warnings, and source restrictions.
- Raised the Rust MSRV to 1.94 for Wasmtime 46.0.1, with every workspace package
  inheriting that value into Cargo metadata. Wasmtime is isolated to the private
  provider host with default features disabled, no `wasmtime-wasi`, an executable
  direct/resolved feature ratchet, reviewed permissive license additions, and
  cargo-deny coverage for both the root and nested fixture guest lockfiles.
- Directory expansion in the `edict` CLI no longer allocates a temporary dotted
  extension string per visited file; behavior and golden output are unchanged.
- Added `cargo xtask cli-goldens --check/--write` and wired check mode into
  `cargo xtask verify`, giving the CLI golden corpus the same check/write
  regeneration path as the Core, Target IR, and bundle goldens. The CLI golden
  runner resolves the `edict` binary through Cargo metadata so custom target
  directories are honored.
- Added `cargo xtask release-prep <version>` to scaffold the mechanical release
  prep surfaces that must move together: workspace package versions, lockfile
  package versions, dated changelog section, release policy boundary block,
  release notes stub and paired release-process test-plan rows. Release prep
  leaves Rust test sources unchanged. The shared policy structural guard requires
  operators to replace scaffolded scope/non-goal placeholders before the branch
  can pass, and release dates are reconciled against annotated Git tags.
- Added a root `ARCHITECTURE.md` workspace map covering current crate
  responsibilities, dependency direction, the `edict-syntax` crate-scope caveat,
  and current non-claims.
- Added a Core IR canonical encoding explainer covering the canonical value
  model, canonical CBOR subset, Core digest frame, reviewed golden fixtures, and
  byte/hash change discipline.
- Recorded the crate-scope decision to prefer an eventual layered split behind
  an umbrella crate over a simple `edict-syntax` rename, while documenting the
  current crate-scope caveat in `ARCHITECTURE.md`.
- Recorded the schema-as-source-of-truth codegen decision: defer generator work
  until cross-language drift or fixture-authoring pain is measurable, and do not
  reintroduce GraphQL semantics as the contract source.
- Split `xtask` out of its former single-file shape: command dispatch,
  contract checks, golden management, release scaffolding, shared utilities, and
  harness tests now live in focused `xtask/src/*.rs` modules with command
  behavior preserved.
- Marked `v0.11.0-alpha.1` as published in the release-process contract and
  release notes, recording the immutable tag, workflow evidence, milestone
  closure, release URL, and no-crates publication evidence.

### Added

- Added the non-publishing `flyingrobots-edict` package with the Rust library
  name `edict`. The curated facade exposes source checking, stable diagnostic
  classifications, and canonical Core, Target IR, and result-projection
  artifact identity operations without making the implementation crate's
  module tree part of the recommended public API. The package remains
  `publish = false`; registry naming, publication, and release authorization
  are explicitly outside this change.
- Added `docs/EXPLAINER_inside-edict.md`, a draft zero-familiarity walkthrough
  of the implemented toolchain that follows the `hello-echo` fixture from
  source through Core IR, Target IR, digests, and the provider sandbox, and the
  companion `docs/audit/2026-09-10_inside-edict-claims-audit.md`, a dated
  claims-versus-code ledger at `e4fa81dd`. Both are non-normative snapshots.
- Added explicit imported `Nominal<T>` lawpack contracts. Nominal contracts
  preserve exact and ranged bounded-byte storage representations in Core while
  rejecting cross-assignment between distinct contract coordinates before
  lowering.
- Added a public application-owned lawpack authoring boundary. One bounded
  `edict.lawpack-build/v1` review document now emits deterministic canonical
  manifests, exports, adapters, local resources, and digest sidecars through
  the existing public decoders and complete dependency-graph validator.
  JSONL `build` requests support transactional owned-directory replacement
  among publishers that honor Edict's footprint locks. Retained capability
  handles confine filesystem I/O, while an uncooperative process with mutation
  authority over the publication parent can still rename namespace entries
  between portable filesystem calls. In that adversarial case Edict detects
  substitutions at verified boundaries and refuses without deliberately
  deleting unknown objects, but does not promise restoration to the original
  pathname. Publication directory moves use atomic no-replace semantics and
  preserve even an empty destination installed immediately before the move;
  Apple targets, Linux, Android, and Redox implement that write-publication
  operation. Windows and other unsupported targets now return the stable
  `LawpackOutputWriteUnsupported` failure before reading the build document or
  mutating the publication namespace. Unsupported non-Windows targets retain
  check-only. Windows lawpack builds fail closed before document I/O in both
  modes, returning `LawpackCheckUnsupported` for check-only until native
  publication and filesystem-identity backends exist.
  Non-repairing, filesystem-read-only `checkOnly` drift
  detection traverses real parent directories from one retained root
  capability, verifies that the parent chain and requested output still name
  those same filesystem identities and ownership basis, and validates the exact
  tree a second time before success. Publication retains the staged transaction
  identity through activation and restores the prior output rather than
  accepting a substituted transaction name. A
  standalone external witness authors the workspace-snapshot closure without
  `xtask`, reproduces its reviewed bytes, and feeds those exact generated
  artifacts into the public application build.
  Tagged inputs and output paths fail closed. Dependency inputs use confined,
  no-symlink file handles that remain pinned from output-overlap validation
  through bounded reading. Existing output directories and traversed dependency
  parents are compared by filesystem identity, so case-insensitive aliases and
  later path substitution cannot redirect an accepted input under the replaced
  tree. Duplicate JSON keys reject before typed authoring,
  ownership indexes must be real files, and every generated artifact and drift
  read stays bounded. Check-only classifies missing ancestors as drift and
  non-directory or symlinked ancestors as ownership failures, never as write
  failures, and its parent-chain gate rejects every non-normal path component.
  A missing nested output is reported without creating its parent, while empty
  lawpack document paths reject as
  invalid settings. Artifact paths containing filesystem NUL bytes reject
  before output or dependency I/O. Pure preflight covers fixed artifacts,
  sidecars, reserved namespaces, duplicates, and ancestor collisions. Primary
  `.cbor` paths reserve the two bytes needed when `.sha256` replaces the
  extension, and each derived sidecar is independently checked against the
  255-byte component and 1024-byte relative-artifact ceilings. Artifact paths
  follow a raw `/`-separated, alias-free, length-bounded lowercase portable
  filename policy. Proper ancestor intent locks are acquired top-down
  and shared by disjoint sibling outputs. Ownership and real-directory
  confinement are rechecked before activation. Publication opens the filesystem
  root once and traverses every component of the admitted document root and
  every descendant without following symbolic links. Check-only observation and
  dependency loading use the same full-chain root traversal, while capability
  directory handles and their ancestor-intent locks remain one retained authority
  through every later mutation, even if the ambient document-root path is replaced
  by a different real directory. Fixed-length clock-independent transaction names
  keep every accepted output component publishable. Internal
  publication names are reserved case-insensitively from output directories,
  and raw output-directory components leave room for derived locks and reject
  platform aliases, so only overlapping output footprints conflict.
  Footprint lock files are opened without following symbolic links, preventing
  a substituted sibling name from redirecting overlapping publications onto
  different lock identities. The operating-system locks compose with
  same-process shared/exclusive footprint exclusion keyed by retained lock-file
  identity, so alternate spellings of one lock object and parent/child
  lock-respecting publishers cannot enter their publication boundary
  concurrently while siblings remain independent. Production transaction
  creation requires that retained exclusive output authority, so its portable
  create/open sequence is covered by the cooperating-writer guarantee. Newly
  created transaction directories are reopened without following a substituted
  symbolic link before staging begins; this does not claim object continuity
  against an uncooperative writer with control of the parent namespace.
  Staging creates and reopens every artifact-parent component through retained
  no-follow directory handles, so an intermediate substitution cannot redirect
  an authored file write.
  Existing outputs are opened, owner-validated, and identified before their
  names are moved; the backup name must reopen to that retained identity before
  publication continues, so a substituted real directory is not mistaken for
  the authorized prior output.
  Captured backup names receive the same no-follow treatment; if a name is
  reused before pinning, publication refuses to move or delete the substitute
  during rollback. Every later rollback reopens that name without following
  links and requires the retained captured directory identity before restoration.
  After the restoration rename, the destination is reopened and must still
  match that identity before rollback reports success; a mismatching destination
  is preserved and reported as rollback failure.
  The activated transaction is validated against the complete
  authored byte map and the public output name is rebound to the staged identity
  before backup cleanup makes the replacement final. If that name vanishes or
  changes, rollback preserves an observed substitute, restores the captured
  output when the checked namespace transition permits it, and reports failure.
  Check-only pins the requested output without following a symbolic link that
  replaces it after file-type inspection, and output-resolution inspection
  failures remain read-only ownership failures rather than write failures.
  Exact-tree traversal opens every inspected file and child directory relative
  to its retained parent without following a substituted symbolic link.
  Both optimistic check passes also recheck ownership indexes at the retained
  root and every output ancestor.
  Lawpack-authored JSON accepts a scalar at a 48-container boundary while
  accounting for enclosing export structures and retaining normal-thread stack
  headroom. Emitted artifact-path collision checks use an ordering-independent
  ancestor set, and the successful post-validation public-name identity rebind
  is the publication commit point. Provider
  invocation and runtime execution remain outside authoring.
- Added the generator-owned `workspace.patch.applyValidated@1` request closure.
  Exact compiler-owned Core and Target IR bind the canonical patch-input schema,
  workspace-root basis, writable-path-policy authority, CI-workflow exclusion,
  bounded settlement, postcondition, and reconciliation contracts as one
  non-callable request with no filesystem-write authority.
- Added explicit `externalAction` application builds that validate one exact
  request-only source, lawpack/adapter/configuration closure, and provider-owned
  target profile before publishing canonical `core.cbor` and `target-ir.cbor`.
  The route requires a typed request, rejects callable Target IR steps and
  substituted capability manifests, binds authority by exact root-reachable
  manifest digest without inventing a coordinate-version relationship, invokes
  no provider component, replaces the output pair transactionally, and clears
  stale executable-operation outputs. Request-only lawpack profiles now bind
  their own exact budget and opaque target configuration while carrying no
  semantic effect or target intrinsic; compilation rejects another profile's
  budget, and application builds reject supplied lawpacks outside the ordered
  root's dependency closure. A generator-owned workspace-snapshot closure and
  mirrored Echo-owned target profile make the full public build reproducible in
  Edict.
- Added typed external-action request values without adding external execution
  authority to Edict. Digest-locked capability imports and `request` statements
  preserve exact operation, schema, scope, basis, budget, input, reconciliation,
  and awaiting-settlement data through canonical Core and Target IR. Operation
  families remain bound in the semantic capability closure and the current
  allowlist admits only the domain-specific `workspace` root. Floating
  capabilities, empty request resources, duplicate request ids, capability
  aliases outside request position, and raw ambient operation families reject
  with stable kinds. Target steps remain non-callable, the provider seam gains
  no host import, and checked Core/Target request goldens bind the complete
  public request identity.
- Added the compiler-owned `edict.result-projection/v1` artifact for preserving
  typed application results across the Echo target boundary. The bounded,
  canonical projection names only declared application input and
  capability-step result paths; an independent verifier reconstructs the
  authored Core result and requires exact Core, Target IR, semantic-closure,
  schema, and digest agreement. Target lowering separates admitted projections
  from explicit per-intent projection failures without narrowing general Target
  IR support. The application build requires one projection, independently
  verifies it, and binds the same artifact into both provider closures. The
  provider contract pack publishes its CDDL root, and the Hello Echo lawpack
  generator owns reviewed projection bytes and identity fixtures.
- Added the public `edict` CLI `build` operation for standalone applications.
  A settings-only JSONL request loads one exact `edict.application/v1`
  manifest, source, complete lawpack dependency closure, direct target adapter,
  target configuration, selected provider profile, and checked provider
  package. Edict compiles and lowers the real source, invokes the provider's
  lowerer and structurally separate verifier through the capability-denied
  Wasmtime host, and writes only the accepted provider-emitted package and
  verification-report bytes. It does not reimplement the provider encoder or
  execute the package.
- Added the generator-owned portable `causal.cell@1.createIfAbsent` lawpack
  closure for external applications. `cargo xtask lawpack-goldens` now
  reproduces its canonical manifest, exports, direct Echo adapter, target
  configuration, and digest sidecars only after validating the closure and
  compiling a digest-pinned Edict witness through Target IR.
- Added the first executable `edict.lawpack/v1` loader. Exact canonical
  manifests and export surfaces decode into an opaque typed bundle, corroborate
  the export digest, validate the closed verifier, helper, effect, obstruction,
  and operation-profile shapes, and reject incomplete, substituted, or cyclic
  dependency sets. The reviewed Hello Echo fixture includes canonical bytes,
  exact digests, and a real `createGreeting` source import checked by
  `cargo xtask lawpack-goldens`.
- Added the direct declarative `edict.lawpack-adapter/v1` ABI. Exact canonical
  adapter bytes are selected and digest-bound by a validated lawpack, must
  completely discharge exported operation-profile, runtime-effect, footprint,
  cost, budget, and named-failure obligations, bind each runtime effect to an
  exact target-owned configuration resource, and derive compiler and Target IR
  facts through the source module's exact digest-locked import. Edict preserves
  the configuration identity without interpreting target semantics. The Hello
  Echo source now lowers to `echo.span-ir/v1` without a caller-built
  `CompilerContext` or `TargetIrLoweringFacts`, and its compiler-produced Core
  and Target IR bytes are reviewed goldens. Target profiles accept only the
  exact direct adapter ABI, and the self-contained provider contract pack
  publishes its CDDL root.

- Added `EDICT.md`, a comprehensive cited introduction and deep-dive report:
  hello-world walkthrough, feature deep dive, plain-English walkthrough with
  glossary and diagrams, unique technical details, roadmap discussion, and a
  claims-to-citations appendix pinned to commit `56f82ec`. It is a
  reader-facing report, not a normative spec or topic shelf. Revision 2 adds
  a theory-grounding walkthrough level (AION / Observer Geometry / Continuum:
  the WARP optic five-tuple, footprint lineage, the four-outcome law,
  support ledgers and witness debt), sixteen cited theory claims, a corrected
  "pluralize" evidence-gap entry, and a personal reflections appendix.
  Revision 3 adds a hands-on lab of six transcripts captured live from the
  built CLI (including a digest invariance/sensitivity experiment over the
  `project` operation), a quick-reference appendix (syntax skeleton,
  wire-stable diagnostic code inventory, digest domains, xtask verbs), and a
  wider-world positioning appendix with a suggested reading order.
- Added guarded recursive CDDL admission to the manifest-bound provider schema
  registry. Productive recursion through map key/value and array-element child
  values now admits the published Core schema, while alias-only cycles,
  choice-only cycles, ambiguous recursive alternatives, and non-progressing
  repetitions still fail before a registry exists. Recursive variable
  occurrences and tagged choices use an Edict-owned specialization pass;
  tagged choices dispatch by a required literal map key without depending on
  declaration or encoded-entry order. A two-arm recursive map choice may also
  dispatch on one exact required text key that the other closed arm cannot
  accept, admitting the closed-versus-legacy Target IR compatibility union
  without weakening ambiguous same-tag choices. Optional or wildcard overlap
  still rejects. Construction rejects any recursive shape the finite
  specializer cannot preserve exactly, including ambiguous map-key assignment
  and multiple or non-final variable array members. Scalar map-key predicates
  retain exact pinned-validator semantics, including `.regexp`. Specialized
  values select an arm before child traversal, then cross canonical encoding
  and the exact 50-container limit before `cddl-cat 0.7.1` validation; duplicate
  keys and one-over-limit values return the stable schema mismatch.

- Added a deterministic Apache-2.0 provider contract pack for runtime-owned
  generators. The checked manifest binds one self-contained CDDL document,
  every logical and artifact-domain root, and the exact bytes, raw and
  coordinate-framed digests, and provenance of all five Edict-owned
  target-profile resources. The new `target-ir-artifact` root is checked
  against both reviewed canonical Target IR fixtures, and
  `cargo xtask provider-contract-pack --check` detects schema or manifest drift
  without rewriting either artifact. Schema controls whose nested rule graph
  cannot be inspected reject with a distinct stable failure.

- Added canonical, content-addressed contract resources for all five
  Edict-owned target-profile slots: encoding, component sandbox, fuel,
  diagnostics, and deterministic execution. Runtime-owned generators pass the
  exact bytes, digest, coordinate, and review provenance explicitly through an
  all-or-nothing validator before a sealed resource set can bind a target
  profile. Reviewed byte/digest fixtures are checked by
  `cargo xtask target-profile-resource-goldens` and the full local gate.

- Added the Edict-owned `edict.authority-facts/v1` canonical-CBOR ABI and CDDL
  root. Canonical fact maps use coordinate keys, source digests use typed
  SHA-256 bytes, write-class sets normalize independent of declaration order,
  and stable byte/shape/duplicate/semantic failures protect the existing
  `AuthorityFactsDocument` to `CompilerContext` path. A reviewed neutral
  byte/digest fixture is checked by `cargo xtask authority-facts-goldens` and
  the full local verification gate.
- Added the generic provider artifact kind `generationProvenance` for a
  generator's deterministic build-provenance document. Provider manifest
  validation treats it as generated metadata with digest-locked semantic-source
  and generator provenance; Edict routes the envelope without interpreting the
  provider-owned evidence schema.
- Added the first runtime-neutral provider manifest boundary:
  `TargetProviderManifest`, provider artifact provenance types, stable
  provider-manifest validation failure kinds, a checked Echo-shaped provider
  manifest fixture, and provider topic/design documentation. This models
  lawpacks, target profiles, authority facts, and provider manifests as
  generated provider artifacts with digest-locked semantic-source and generator
  provenance, while keeping lowerer/verifier entries as provider-owned
  components. It does not load providers, execute WIT components, interpret Echo
  semantics, run verifiers, or perform runtime execution/admission.
- Added an explicit built-in lowerer compatibility seam for the current
  Echo and git-warp lowerers. The borrowed request API distinguishes
  target-profile selection incompatibility from the existing structured target
  refusal report, while parity tests prove direct and compatibility paths retain
  identical Target IR values, canonical bytes, and digests, plus identical
  bundle identities under identical explicit assembly inputs. This is an
  in-process migration adapter, not manifest-backed resolution, WIT component
  loading, or a public Rust provider plugin trait.
- Added the parser-checked `edict:target-provider@1.0.0` WIT transport ABI for
  external lowerer and verifier components. Explicit versioned requests carry
  digest-bound Core, target-profile, and semantic artifacts, world-specific
  requested output roles, and deterministic response limits. Provider outputs
  carry role-tagged bytes and optional logical paths without authoritative
  digests. The private host described below now loads, executes, validates, and
  replays this transport contract; target runtime execution remains separate.
  The new package identity explicitly supersedes the previously shipped but
  unhosted `edict:target-profile@1.0.0` WIT direction rather than changing its
  meaning.
- Added pure provider invocation-envelope validation. Owned Rust values mirror
  the WIT lowerer and verifier contracts; host-authored bindings constrain every
  input before protocol, canonical bytes, owning-schema compatibility,
  domain-framed digests, roles, outputs, paths, diagnostics, success/refusal
  limits, and pairwise limit independence are checked. The required explicit
  schema validator is a deterministic host capability retained by opaque
  validated-request wrappers. Only a fully valid success produces a sealed
  host-authored output manifest binding its inputs, requested outputs, and
  recomputed output digests; limits and diagnostics stay outside the manifest,
  and valid refusal remains distinct from host failure. The pure validator adds
  no component instantiation, ambient I/O, or Echo-specific semantic
  interpretation.
- Completed the hostable provider-manifest v1 authority boundary with exact
  `providerAbi`, domain-to-schema bindings, selected component contract identity,
  generated schema provenance, and an immutable concrete CDDL registry built
  only from the exact manifest-bound closure of explicit digest-locked bytes.
  The registry proves required-domain closure, rejects structurally unusable or
  non-progressing schema roots before invocation, and performs real
  canonical-CBOR schema-instance validation without discovery or lazy loading.
- Added the capability-denied Wasmtime component host for the frozen lowerer and
  verifier worlds. It independently checks component digest, exact digest-covered
  contract attestation, callable-import denial, and structural WIT compatibility;
  binds prepared components to their creating engine; creates a fresh bounded
  store per invocation; distinguishes stable host-owned digest, decode,
  contract, instantiation, fuel, resource, lifting, trap, and admission
  failures; and exposes only pure-validator-admitted outcomes.
- Added sealed provider replay and failure-isolation evidence. Lowerer and
  verifier replay execute identical authority through distinct fresh stores,
  compare complete admitted outcomes or stable failure identities, and return
  structured mismatch categories without treating opaque Wasmtime diagnostics
  as semantic identity. Tests cover concurrent calls, failure recovery,
  cross-provider isolation, named filesystem/network/environment/clock/random
  capability denial, noncanonical and unauthorized outputs, and independent
  process parity with the reviewed Echo-shaped Target IR bytes and digest.
- Added checked conforming and malicious provider component fixtures plus
  `cargo xtask provider-component-fixtures --check/--write`. The inventory binds
  source and component digests, while fixtures cover typed success/refusal,
  infinite work, memory pressure, output and diagnostic floods, schema-invalid
  output, guest traps, instantiation failure, instantiation-time fuel exhaustion,
  and malformed canonical-ABI lifting. Both Rust CI matrix jobs check the
  inventory explicitly.

## [v0.11.0-alpha.1] - 2026-06-30

### Added

- `edict_syntax::check(&str) -> CheckOutcome`: a one-call front-end entry point
  that parses and surface-validates a source string, returning `Valid`,
  `ParseFailed`, or `SemanticFailed`. The `edict` CLI now routes its check
  pipeline through it (single owner for the parse→validate sequence), and the
  crate docs declare the supported alpha API surface.
- README "Build & Run" and "Using the library" onboarding: how to build the
  `edict` CLI, a copy-pasteable `edict check` example with expected output and
  the exit-code contract, and a runnable `edict_syntax` parse/validate snippet
  (with a matching `cargo test --doc` example in `edict-syntax`). The hero
  diagram now marks shipping-today versus envisioned stages.
- Standard repository files: `SECURITY.md` (private vulnerability reporting +
  supported alpha versions), `NOTICE` (Apache-2.0 attribution), and
  `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1).
- The `edict` CLI now supports `--help`/`-h` and `--version`/`-V`, which emit a
  single `edict.cli.info/v1` JSONL record on stdout (the `help` topic carries the
  usage summary, accepted request schemas, and exit-code contract) and exit 0.
  The new record family has a checked-in JSON Schema and contract-guard test
  (`CLI-REQ-009`, `CLI-TP-012`..`CLI-TP-014`).
- Contract bundle assembly now builds `ContractBundleManifest` values from a
  real `CoreModule` plus supplied digest-locked references, computes the
  semantic and release bundle digests with the v0.11 preimage order, validates
  the assembled manifest before returning it, rejects assembly inputs that would
  produce invalid required bundle structure, and checks a reviewed
  semantic/release digest golden through `cargo xtask bundle-goldens --check`.
  The low-level bundle preimage helper also rejects invalid machine-local source
  paths before hashing. This freezes bundle preimage/digest values without
  freezing canonical `ContractBundleManifest` bytes.
- Canonical Target IR artifact bytes and digests now cover the current Echo and
  git-warp Target IR envelope with the `edict.target-ir.artifact/v1` digest
  frame, reviewed byte/digest goldens under `fixtures/target-ir/canonical/`,
  and `cargo xtask target-ir-goldens --check` wired into `cargo xtask verify`.
  Bundle assembly also has a computed Target IR path that derives
  `targetIrDigest` from a real `TargetIrArtifact` instead of a caller-supplied
  digest reference, rejecting Target IR artifacts whose source Core coordinate
  does not match the supplied Core module and reporting invalid embedded target
  profile digest references with a stable field.

### Changed

- The CLI now rejects compiler input records that the published
  `edict.compiler.input/v1` schema rejects — unrecognized fields and records
  that mix fields from two input kinds both fail with `InvalidInputRecord` —
  so the binary accepts exactly what the schema accepts. Added golden cases
  `10-input-extra-field` and `11-input-hybrid-kind` (`CLI-TP-015`).
- The CLI `InvalidArguments` diagnostic now gives actionable guidance, pointing
  at `edict --help` and `docs/topics/cli/README.md` instead of a bare statement.
- Marked `v0.10.0-alpha.1` as published in the release-process contract and
  recorded durable release evidence for its tag, workflow runs, milestone
  closure, and no-crates publication boundary.

## [v0.10.0-alpha.1] - 2026-06-29

### Added

- Added the first JSONL-only public `edict` CLI surface in `edict-cli`: the
  `check` operation reads compiler settings and compiler input records from
  stdin as JSON Lines, accepts inline source, file paths, directories, ordered
  path lists, and glob patterns, and emits only JSONL records on stdout and
  stderr with stable status, result, and diagnostic fields. Added the CLI topic
  shelf and the checked `edict.compiler.settings/v1` JSON Schema artifact.
- Added checked-in JSON Schema contract artifacts for the remaining CLI stream
  record families — `edict.compiler.input/v1`, `edict.cli.check-result/v1`,
  `edict.cli.diagnostic/v1`, and `edict.cli.event/v1` — so every record on the
  CLI boundary has a stable schema. Added matching contract-artifact guard tests
  (`CLI-TP-006`..`CLI-TP-009`) and documented all five schemas in the CLI topic
  shelf. Hoisted the CLI stream schema identifiers into `edict_cli` as the single
  source of truth and added a test that pins each runtime constant to its
  checked-in JSON Schema artifact, guarding against record/schema drift. Made
  the compiler-input schema's input kinds mutually exclusive (`oneOf`) and
  coupled the event schema's terminal `status` to its `exitCode`, with xtask
  guards pinning both invariants, so the artifacts reject hybrid input records
  and contradictory terminal status records.
- Added a checked-in golden CLI fixture corpus under `fixtures/cli/`, replayed
  end-to-end through the `edict` binary by `golden_cli_fixtures_replay_exactly`,
  matching stdout, stderr, and exit code byte-for-byte across success, parse
  rejection, semantic rejection, CLI-input rejection, and the deterministic
  path, directory, path-list, and glob expansion paths (`CLI-TP-010`,
  `CLI-TP-011`).

### Changed

- Derived the CLI diagnostic `kind` field from explicit, exhaustive
  `ParseErrorKind::code` / `SemanticErrorKind::code` mappings instead of `Debug`
  formatting, so the `edict.cli.diagnostic/v1` wire contract cannot change when a
  variant is renamed and a new variant forces a compile error until it is given a
  stable code. The emitted strings are unchanged.
- Marked `v0.9.0-alpha.1` as published in the release-process contract and
  recorded durable release evidence for its tag, workflow runs, milestone
  closure, and no-crates publication boundary.

## [v0.9.0-alpha.1] - 2026-06-28

### Added

- Added the first Target IR lowering surface in `edict_syntax`: explicit
  `echo.dpo@1` target facts can lower the supported effectful Core shape into a
  deterministic in-memory `echo.span-ir/v1` review artifact, while unsupported
  targets and unsupported Core nodes reject with stable target-lowering failure
  kinds before any artifact is emitted. Target IR preserves effect result
  bindings, effect inputs, obstruction failure keys, obstruction arm values, and
  intent result expressions. Target IR lowering facts can also be derived from
  selected native lowerability results, keeping target artifact paths
  tied to the lowerability report's target profile, operation profile, and
  selected native effect support. The lowerer rejects unsupported Core ABI
  versions, unsupported Core capability flags, undigested target-profile
  references, non-Echo target intrinsics, operation profiles unsupported by the
  selected target facts, and intents with no target-owned steps before Target IR
  emission. Target IR intents also preserve Core input constraints and Core
  evaluation budgets so supported artifacts do not drop preconditions or
  evaluation limits. Added the second supported target slice:
  `gitwarp.ref_crdt@1` can lower the same supported effectful Core shape into a
  deterministic in-memory `gitwarp.commit-reducer-ir/v1` review artifact without
  runtime execution, commit creation, reducer verification, or general target
  plugin dispatch.

### Changed

- Marked `v0.8.0-alpha.1` as published in the release-process contract and
  recorded durable release evidence for its tag, workflow runs, milestone
  closure, and no-crates publication boundary.

## [v0.8.0-alpha.1] - 2026-06-28

### Added

- Added the first minimal effectful compiler-spine path: an annotated
  `let ... = effect(arg) else { failure(binder) => Obstruction }` source shape
  can lower through file-backed authority facts into typed Core with a semantic
  effect node and a source-order-stable obstruction map. Unsupported effectful
  branch-yield, chained effect calls, typed effect calls, and duplicate
  obstruction failure keys still fail before Core lowering with stable compiler
  error kinds.

### Changed

- Marked `v0.7.0-alpha.1` as published in the release-process contract and
  recorded durable release evidence for its tag, workflow runs, milestone
  closure, and no-crates publication boundary.

## [v0.7.0-alpha.1] - 2026-06-27

### Added

- Added the Authority Fact Governance design note and planned
  `v0.7.0-alpha.1` through `v0.15.0-alpha.1` roadmap train.
- Added the first file-backed authority-facts loader in `edict_syntax`, covering
  digest-bound `lawpack` and `targetProfile` source identity, operation-profile
  facts, profile write-class allowances, effect write classes, budgets,
  deterministic merging, and stable load failure kinds.
- Added the authority-facts topic shelf and connected lawpack, target-profile,
  and compiler-spine test plans to the new file-backed compiler context path.
- Added the v2 design boundary topic shelf and non-topic obligation-closure
  design note, while preserving the v1 direct-adapter lowerability boundary.
- Added compiler-spine enforcement for operation-profile write-class
  compatibility with effectful source bodies.
- Added the Rust standards topic shelf, tightened release-prep policy around
  release thesis, previous-tag diff reconciliation, durable release reports, and
  no-crates publication evidence, and promoted missing `Debug` implementations
  to a deny-level workspace lint.
- Added the review-process topic shelf and structured CodeRabbit-to-Codex
  fallback policy for review-bot outages, rate limits, and credit exhaustion.

## [v0.6.0-alpha.1] - 2026-06-26

### Added

- Added editor-facing lexical highlighting in `edict_syntax`:
  `highlight_source`, `HighlightToken`, and stable `HighlightRole` values for
  comments, identifiers, keywords, numbers, operators, punctuation, strings, and
  type identifiers. The highlighter keeps comments visible for editor adapters
  while leaving parsing, resolution, Core lowering, and admission behavior
  unchanged.
- Added the developer-tooling topic shelf and a deterministic highlighting
  fixture for the `v0.6.0-alpha.1` tooling milestone.
- Added initial Tree-sitter artifacts for the developer-tooling milestone:
  grammar source, generated parser source, node metadata, highlight queries, and
  a current-subset corpus aligned with Edict's reference parser.
- Added a TextMate grammar artifact for `.edict` lexical scopes aligned with the
  public editor-facing highlight roles.
- Added a thin VS Code/Cursor extension package that registers `.edict` files
  and uses the canonical TextMate grammar for syntax highlighting.
- Added fixture, lawpack, and assurance topic shelves so the cross-cutting
  contract surfaces have current-truth verification maps.
- Added a release-prep topic-shelf audit gate requiring `docs/topics/` coverage
  and accuracy to both meet at least 90% before release.

## [v0.5.0-alpha.1] - 2026-06-25

### Added

- Added typed Gate C admission-boundary checks in `edict_syntax`:
  `AdmissionRequest`, `AdmissionReceiptBody`, `GateCInvocation`,
  `digest_admission_request`, `validate_admission_request`,
  `validate_admission_receipt`, and `check_gate_c_invocation`. The checks
  validate Edict-owned bundle-subject, operation-requirement, hidden execution
  input, request-digest echoing, receipt echoing, receipt acyclicity,
  invoked-operation, admitted capability scope, participant-matched capability,
  and invocation evidence semantics while leaving participant policy, identity,
  delegation, and
  revocation to Continuum.
- Added the admission topic shelf for the Edict/Continuum admission-boundary
  contract and verification matrix.

## [v0.4.0-alpha.1] - 2026-06-25

### Added

- Added typed v1 lowerability checks in `edict_syntax`: `LoweringRequirements`,
  `TargetProfileFacts`, `check_lowerability`, native/direct-adapter/unsupported
  classifications, and stable lowerability failure kinds. The checker rejects
  ambiguous native support, floating adapter references, chained/composite
  adapter claims, and ambiguous direct adapters, checks required guards on
  selected native/direct support facts, and does not produce Target IR or
  admission artifacts.
- Added typed v1 target-profile manifest conformance checks in `edict_syntax`:
  `TargetProfileManifest`, `validate_target_profile_manifest`, runtime-neutral
  Echo/KV profile acceptance, SHA-256 digest-locked component validation, Core
  ABI validation, deferred lawpack-adapter ABI rejection, and atomic
  application doctrine validation. Composite `multiTarget` profile validation
  remains deferred, so `multiTarget: true` is rejected in v1 conformance.
- Added typed v1 contract-bundle manifest validation in `edict_syntax`:
  `ContractBundleManifest`, `validate_contract_bundle_manifest`,
  runtime-neutral Echo/KV bundle acceptance, SHA-256 digest-locked artifact
  validation, lowercase digest review rendering, release-only provenance input
  binding, canonicalization-profile pinning, logical source path validation,
  optional HOLMES/Watson/Moriarty evidence binding, and explicit rejection of
  admission artifacts from the participant-neutral bundle.
- Added the lowerability topic shelf and the `edict.lowering-requirements/v1`
  CDDL shape in the target-profile ABI.
- Added the target-profiles topic shelf for the manifest conformance contract
  and verification matrix.
- Added the contract-bundles topic shelf for the participant-neutral bundle and
  assurance evidence validation contract.

### Changed

- Clarified the language and target-profile specs so v1 lowerability uses only
  native support, exactly one direct adapter, or unsupported. General composite
  adapter-chain search remains future v2 design work.

## [v0.3.0-alpha.1] - 2026-06-24

### Added

- Added the first reference `edict.canonical-cbor/v1` Core encoder for the
  current in-memory Core module model, plus canonical byte validation through
  decode/re-encode stability checks.
- Added domain-separated `edict.core.module/v1` SHA-256 digest computation,
  reviewed Core golden bytes, exact digest fixtures, and
  `cargo xtask core-goldens --check/--write` for deterministic fixture
  regeneration.
- Added the first executable compiler-spine slice for `v0.3.0-alpha.1`:
  explicit `resolve_module`, `type_check`, `lower_core`, and `compile_to_core`
  APIs; deterministic `CompilerContext` profile/budget facts; a typed module
  boundary distinct from source AST; and in-memory Core IR lowering for the
  initial pure local-record subset. The slice intentionally makes no canonical
  byte, exact digest, target lowering, or admission claim.
- Added `validate_surface` as the explicit source/surface semantic-validation
  compiler stage, with deterministic tests proving that import/name resolution,
  contextual typing, loop-bound proof, and target/lawpack obstruction
  exhaustiveness remain downstream of this pass. `validate_module` remains a
  compatibility alias for the same stage.
- Added publish-ready v0.3 release notes, repeatable release runbook, and
  structured release policy metadata for alpha release preparation, tagging,
  publication, and non-mutating tag recovery.
- Added the repository rule that issue-closing PRs must include GitHub
  auto-close text such as `Closes #123` in the pull request body.

### Fixed

- Preserve nested conditional literal context in effect diagnostics and prevent recursive peer-probe work multiplication.

- Rejected Core canonical encoding when an import resource digest is unresolved,
  preventing floating imports from entering the canonical preimage.
- Excluded source-local import alias spelling from Core canonical bytes.
- Sorted resolved Core imports before canonical encoding so source import order
  does not affect canonical bytes.
- Excluded source binder spelling from canonical local references while keeping
  compiler-owned local IDs, normalized `alphaName`, and type references in the
  Core byte identity.
- Canonicalized `requiredCoreCapabilities` as a sorted set before encoding.
- Rejected oversized CBOR declared lengths before allocation in the canonical
  decode validation path.
- Normalized uppercase SHA-256 hex review forms to the same canonical digest
  bytes as lowercase hex.
- Sorted Core input constraints before canonical encoding so constraint vector
  order does not affect canonical bytes.
- Stabilized the compiler-generated input binding ID as `arg.0`, so source
  parameter renaming stays hash-invariant while Core local identity mutations
  still change canonical bytes and digests.

## [v0.2.0-alpha.1] - 2026-06-21

### Added

- Added the `edict.core/v1` Core IR topic shelf and normative CDDL schema for
  the `v0.2.0-alpha.1` Core semantic-model milestone, with local `xtask`
  regressions proving required schema declarations and the explicit no-byte/hash
  freeze boundary.
- Added a repo-local `AGENTS.md` topic-shelf policy, a release-process topic
  shelf, and a structured release-tag recovery policy covering tag-triggered
  GitHub Release publication.

### Changed

- Extended `cargo xtask contract-check` evidence discovery to include `xtask`
  tests, so workflow/process shelves can cite executable `xtask` regressions.
- Relaxed Markdown heading duplication checks to allow changelog section
  headings to repeat across different release versions.

## [v0.1.0-alpha.1] - 2026-06-21

### Added

- **Release roadmap.** Added `ROADMAP.md` as the scheduled alpha-release plan,
  linked it from the README/docs index, and mapped GitHub milestones, release
  labels, and issue #16 for the `v0.1.0-alpha.1` release-prep checklist.
- **Phase 2 — source-AST semantic validation (`edict-syntax`).** Added
  `validate_module`, stable `SemanticErrorKind` categories, deterministic tests,
  and a semantic-validation topic shelf for checks that do not require Core IR:
  bounded runtime `String`/`Bytes`, intent operation-mode/budget/basis
  requiredness, duplicate singleton intent clauses, module namespace collision
  checks, and scoped binder shadowing checks.
- **Topic shelf pilot (`docs/topics/syntax/`).** Added the first current-truth
  topic chapter and verification matrix for the Phase 1 syntax front end,
  library-hosted doctest coverage for the external Markdown example, and
  `cargo xtask verify` / `cargo xtask contract-check` as the local contract
  graph gate.
- **Phase 1 — first executable slice (`crates/edict-syntax`).** A standalone,
  std-only Rust workspace with a hand-written deterministic lexer and a
  recursive-descent parser for the `edict.implementation/minimal-v1` surface.
  Now parses: package/imports (shape/lawpack/target/core, optional `digest`);
  `type` records and refined scalars; `enum` declarations; `variant` types with
  optional payloads; `intent`s with their clauses; `let`/`return`; calls and
  type-calls (`echo.ref<T>(...)`); effect statements with single- and
  map-form `else` obstruction handlers; `require`/`guarantee`/`assert`; the full
  `if` family (ternary `if … then … else …`, effectful branch-yield in
  `let`-rhs, and `if`/`else if`/`else` control flow); bounded
  `for … in … bounded …` loops; variant-literal constructors
  (`Qual.Type::Case(payload)`); boolean and `digest("sha256:…")` literals; and
  `match` expressions. Keywords are reserved as bare identifiers but remain
  legal as member names after `.` (§1510-1511). Conformance fixtures under
  `fixtures/lang/`; 55 tests green under
  `cargo fmt --check`, `clippy` deny-all + pedantic, and CI. See
  `docs/RETRO_phase1-parser.md`.
- `SPEC_edict-lawpack-abi-v1.md`: the Lawpack ABI (manifest, dependency graph,
  exported types/constants, pure helper and semantic effect signatures,
  `executionClass` × `writeClass` classification, typed obstruction payloads,
  footprint/cost obligations, target adapters, compatibility matrix, the v1
  direct-adapter resolution rule).
- `docs/abi/`: machine-readable schemas as the single source of truth —
  `edict-common.cddl` (shared types), `edict-target-profile.cddl`,
  `edict-target-lowerer.wit`, `edict-lawpack.cddl`.
- `docs/REQUIREMENTS.md`: the Fixture Constitution — every normative requirement
  gets a stable ID bound to its owner spec and positive/negative/golden fixtures.
- `spec.lock.json` (schema/registry digest lock for a doc-build gate);
  `fixtures/` Phase 0 corpus layout and conventions.
- Minimal normative **optic contract** in Core (`opticKind`, `basis`,
  `boundaryKind`, `apertureRequirement`, `supportPolicy`, `lossDisposition`),
  each with one deterministic source; richer Observer Geometry evidence
  (Aperture Ledger, witness debt, degeneracy) as derived verifier evidence.
- **Partial Lowerability** section: lowering is a partial, semantics-preserving
  relation classified `native` / `adapted` / `composite` / `unsupported`;
  unsupported is a compiler error, never a silent approximation. README gains the
  lowerability value-proposition statement.
- Language semantics: refined scalar types `String<max=,canonical=>` /
  `Bytes<max=>` (bytes max-only) and pinned `len` units; typed integer-literal
  elaboration with propagation contexts; closed minimal-v1 prelude with pinned
  **integer safety** (overflow-safe, `checked*`, no wrap/saturate/trap);
  `where` input refinement; `basis` clause (pure/effect-free); bounded `for`
  loops; short-circuit booleans; Option-only refinement; typed obstruction
  payloads with failure binders + exhaustive matching; `CapabilityRef<T>`.
- Profiles & packaging: `edict.language/v1` vs `edict.implementation/minimal-v1`
  capability flags (source vs Core split); Core/target/admitted budget split with
  pinned units; semantic vs release bundle digests; logical source-path rules;
  namespace/shadowing and enum-vs-variant rules; `postconditionSupport` target
  field.
- Assurance guide: hash ladder, Aperture Ledger, Lawfulness Certificate,
  obstruction coverage, two-lowerer differential trial.

### Changed

- Roadmap correction: inserted the explicit compiler-spine milestone between
  Core schema work and target/admission work, split the Core IR issue scope
  across schema, compiler-spine, encoder, and golden-digest artifacts, and moved
  developer tooling to `v0.6.0-alpha.1`.
- Updated the `edict-syntax` package description to include source-level
  semantic validation, not only the Phase 1 lexer/parser.
- Purified Core IR: removed the Core self-hash (now `canonicalizationProfile`);
  removed lowerer/verifier digests and packaging fields from the preimage; moved
  `verifiedOperationMode` to the verifier report (Core keeps
  `requiredOperationProfile`); demoted `preconditions`/`postconditions` to derived
  indices and `diagnosticPolicy` to a compile option; reconciled I-010; added a
  positive exhaustive preimage inclusion list and excluded human `name` fields.
- Turned the Target Profile ABI into a real ABI (CDDL manifest + WIT plugin
  boundary + exchange types); enforced `pure`/`effect` intrinsic union;
  named/typed `effectFailures`; intrinsics corpus-document shape; classified
  lawpack verifier (executable ⇒ sandbox+fuel); removed the duplicated manifest
  from the language spec; extracted shared types to `edict-common.cddl`.
- Canonical digest is the typed pair `[algorithm, bytes]` everywhere;
  `"sha256:<hex>"` is review-JSON only.
- Made the artifact graph explicitly acyclic: split compile vs admission
  explanations; split admission receipt body from its DSSE signature; defined
  exact `semanticBundleDigest`/`releaseBundleDigest` preimages (toolchain identity
  in release, not semantic); requests/receipts/explanations carry
  `bundleSubject {kind,digest}`; split semantic vs nonsemantic compile options.
- `require` always carries `else` (grammar + semantics); `where`/`require`/
  `assert` roles disjoint; CoreGuard is `targetAtomic` and always carries an
  obstruction, with verifier proofs as separate `CoreProofObligation` nodes.
- README/docs drift fixes: `edict` code fences, corrected ER-diagram cardinality,
  bounded `hello`/`repo` examples, fixed the alias-shadowing example.
- Design baseline marked non-normative historical context.

### Fixed

- Applied the external Phase 0 design review and two follow-up review rounds
  (Codex + CodeRabbit): closed every flagged contradiction and normative hole as
  bounded clarifications, one commit per finding. Notable: lowerer compares
  cost/footprint vs the **declared** ceiling (admission is external); lawpack
  adapters map failures by **coordinate**; `acceptedLawpackAdapterAbi`
  schema-enforced empty until its ABI exists; `targetBudget` carries both the
  hash-significant `costAlgebra` ref and resolved `ceiling`; bound violations are
  integrity/internal faults, never silent truncation; defined
  `CanonicalEncodedMax<T>` and `edict.core-cost/v1`; deduped requirement IDs.
- Self-review nits: dropped an unused WIT import; de-duplicated the
  `basis`-requiredness wording; locked `edict-common.cddl` in `spec.lock.json`;
  corrected the `edict-common.cddl` header.
- Second-order ripples from the above (Codex + CodeRabbit round): an intent may
  carry **both** `profile` and `implements` (was wrongly "exactly one"); pure
  expressions may call **pure** target/lawpack constructors (only effect
  intrinsics forbidden); integer-literal propagation reaches binary operands;
  field-constraint and refined-type bounds are both valid; `requiredCoreCapabilities`
  is a hash-significant Core module field; operation-profile records get a
  publication slot in the target/lawpack ABIs; exported pure helpers require a
  hash-bound implementation; residual singular bundle-digest references replaced
  with `bundleSubject`; Core/README examples updated to the new rules
  (ObstructionConstruct, `basis` clauses); registry `deferred` status defined and
  the int-literal-mismatch ID numbered (`EDICT-LANG-INTLIT-002`).
- Further ripple round: `edict`-source pure helpers must carry an inline body
  (CDDL union); `operationProfiles` added to the target-profile manifest example;
  `optic-template` can publish `apertureRequirement`; target adapters digest-lock
  their accepted target profile + Target IR; GREEN fixtures use syntactically
  valid dummy digests (the prose `sha256:...` is an un-lexable ellipsis).
- Schema/example/prose alignment round (+ proactive same-class sweep): lawpack
  manifest example carries adapter target-locks; export-surface summary lists
  `operationProfiles`; component pure helpers carry their own digest-locked
  `implementation`; language operation-mode `custom` bullet mirrors the ABI;
  README fixture promise accounts for digest substitution; compile explanation
  surfaces `apertureRequirement`; LawfulnessCertificate proves only core+target
  declared ceilings (never `admitted`); obstruction coverage includes lawpack
  effects; portable example gains a `basis`; Appendix A scoped as exploratory
  non-fixtures; `effectFailures` coordinates must be unique per effect.
- **jedit appendix brought to clause-conformance** (it is the intended first
  real-world use case): added correct `basis` clauses to all 12 rope-package and
  structural-history intents; the Product Text Buffer Optic sketch remains the
  one deliberate non-v1 example (uses rejected `invoke`/`use capability` to show
  design pressure). Appendix note rewritten accordingly.

### Deferred

- The complete `edict.core/v1` CoreExpr/CorePredicate CDDL and canonical encoding
  → issue #3. The spec marks JSON expression examples illustrative and forbids
  freezing any Core hash golden before that schema lands. Adapter
  obligation-closure composition → issue #4; `edict explain lowerability` CLI →
  issue #5.

### Notes

Applies the Phase 0 design review (external "ChatGPT" feedback): SHOULD/COULD
treated as MUST. Grammar and Core schema remain **unfrozen** but the five
yellow-light joints are now determined; next step is Phase 0 implementation
(parser fixtures, Core CDDL, canonical-CBOR goldens, tiny KV target). v1 is not
yet stable.
