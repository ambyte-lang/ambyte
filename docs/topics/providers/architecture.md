# Provider Host Architecture

Status: current branch structure for the external provider authority boundary.

## Authority Flow

```text
validated provider manifest
  -> selected component role and exact world identity
  -> resolver-supplied bytes
  -> digest and top-level contract-attestation verification
  -> Wasmtime decode plus exact import/export/type preflight
  -> prepared typed component
  -> validated request proof + identical concrete schema registry authority
  -> invoke once, or replay twice through distinct fresh bounded Stores
  -> typed lower or verify call per Store
  -> bounded result lifting per call
  -> pure canonical/schema/envelope admission per call
  -> sealed provider outcome or sealed replay observation
```

Wasmtime is an enforcement mechanism, never an Ambyte authority source. The
validated manifest authorizes one digest and world. A resolver obtains bytes, but
the host independently reproduces the digest before parsing them. Structural
component compatibility does not prove the nominal contract: exactly one
top-level custom section named `edict:target-provider-contract` must contain the
selected `edict:target-provider/{lowerer|verifier}@1.0.0` identity. Because the
section is inside the already verified bytes, it is digest-covered.

Standard componentization exposes the protocol's named types through the exact
type-only `edict:target-provider/protocol@1.0.0` instance import. The host permits
that import only when every member is a type. Every callable or unknown import
rejects before instantiation. No WASI dependency, WASI linker, filesystem,
network, environment, clock, randomness, registry, or callback capability is
present.

## Engine And Store

`ProviderComponentHost` owns one Wasmtime 48.0.12 engine. The configuration
enables the component model and fuel, disables epochs, SIMD, relaxed SIMD, tail
calls, memory64, multi-memory, and copy-on-write initialization, canonicalizes
NaNs, and fixes the maximum Wasm stack. Epoch interruption is absent, so this
slice makes no wall-time or watchdog determinism claim.

Every invocation uses `Store::try_new` to create a fresh store containing only a
resource limiter. Generated typed bindings call exactly one `lower` or `verify`
export. A prepared lowerer cannot be passed to the verifier path or vice versa.
The prepared value retains its creating engine, and invocation rejects a
different host engine during authority preflight rather than reclassifying that
host misuse as a provider instantiation failure.
The validated request retains its schema-validator capability, and invocation
requires that object to be the same concrete registry whose manifest equals the
prepared component's manifest. This prevents independently valid authority
objects from being mixed at the final call.

## Replay And Isolation

Replay is a host operation, not a provider assertion. `replay_lowerer` and
`replay_verifier` call the existing invocation path twice with the same prepared
component, opaque validated request, concrete schema authority, and limits.
Because the invocation path creates its store internally, neither run can reuse
guest memory, tables, resources, or instance state from the other.

A completed replay observation is equal only when the complete sealed outcomes
are equal. A rejected observation uses `ProviderHostFailureIdentity`, which
contains the stable kind, phase, and structured validation report while
excluding bounded engine diagnostic prose. Replay mismatch distinguishes a
completed-versus-rejected disposition change, a changed completed outcome, and
a changed stable host-failure identity.

Executable evidence covers concurrent calls through one host and prepared
component, recovery after trap, fuel, memory denial, malformed lifting, and
response rejection, isolation between two prepared providers, repeated
preparation, and equivalent completed and rejected replays. Two independent
test processes also reproduce the reviewed Echo-shaped Target IR bytes and
domain-framed digest through the generic fixture lowerer. The host has no
compiled-component cache, so repeated preparation exercises the current
cache-free path.

## Limit Units

The host keeps distinct limits because their units and replay meaning differ:

| Limit | Unit and enforcement point |
| --- | --- |
| `max_input_bytes` | Checked sum of provider request WIT-logical strings and byte lists before instantiation. |
| `max_output_bytes` | Maximum logical response bytes the validated request may authorize, checked before instantiation. |
| `max_diagnostic_bytes` | Checked provider-authored diagnostic UTF-8 bytes after lifting. |
| `max_wasm_memory_bytes` | Guest linear-memory allocation enforced by the store resource limiter. |
| table/instance/memory counts | Store resource counts enforced by the resource limiter. |
| `max_wasm_fuel` | Deterministic Wasm guest-work fuel shared by instantiation and the exported call. The application build sizes it from the input cap; see [Application-Build Fuel](#application-build-fuel). |
| `max_hostcall_bytes` | Wasmtime host-call fuel for guest-to-host list/string lifting; approximately byte-scaled and separate from Ambyte logical accounting. |
| `max_host_diagnostic_bytes` | Maximum engine diagnostic bytes retained by the host-owned error adapter. |

The pure response validator separately applies the request's exact output count,
diagnostic count, and logical response-byte limits. Post-lift validation alone is
not treated as allocation containment; guest memory and Wasmtime host-call fuel
bound the earlier phases.

## Application-Build Fuel

`ProviderHostLimits::APPLICATION_BUILD` is the policy the application build
applies to every lowerer and verifier call. Its fuel ceiling is derived from
its input cap:

```text
max_wasm_fuel = max_input_bytes × WASM_FUEL_PER_INPUT_BYTE
              = 1,048,576 × 16,384
              = 17,179,869,184
```

The rate comes from Echo's `echo.dpo@2` lowerer and verifier, measured as
fuel used per WIT logical input byte in issue #326 and, for the revised
ReplaceRange, in issue #417:

| Request | Input bytes | Fuel used | Fuel per byte |
| --- | ---: | ---: | ---: |
| Precondition fixture, lower / verify | 9,607 / 15,699 | 18,293,130 / 22,578,227 | 1,904 / 1,438 |
| Step fixture, lower / verify | 14,120 / 28,799 | 28,425,715 / 34,389,523 | 2,013 / 1,194 |
| Structured fixture, lower / verify | 15,554 / 31,643 | 32,392,681 / 39,078,521 | 2,083 / 1,235 |
| Mutation fixture, lower / verify | 18,263 / 37,090 | 37,379,698 / 45,240,394 | 2,047 / 1,220 |
| Identity fixture (echo#972), lower / verify | 29,930 / 59,969 | 69,752,721 / 83,485,303 | 2,330 / 1,392 |
| Largest lowerer request that fit the pre-#333 16 MiB guest memory | 546,592 | 1,393,523,207 | 2,549 |
| Revised ReplaceRange (jedit `67a85dc4`, Echo `fc3fae38`), lower | 778,115 | 6,570,330,187 | 8,444 |

Fuel is not linear in request size. Issue #326 saw the per-byte rate rise
slowly with size across its fixtures and set 4,096 per byte, at least 1.6
times the highest rate it measured. The revised ReplaceRange request then
needed about 8,444 per byte, and the build stopped with `FuelExhausted`. Issue #417 set
16,384 per byte, about 2.6 times that need. The rate is a way to state the
ceiling, not a model of provider work: a different program shape can need
more per byte. The old fixed ceiling, 50,000,000, refused the identity
fixture.

The ceiling is one fixed constant, not a per-request or per-profile budget.
Fuel exhaustion is part of the build verdict, so the same request must
succeed or fail with `FuelExhausted` on every host. A guest that never stops
still fails with `FuelExhausted`; at this ceiling that takes several seconds
of guest execution. The whole revised ReplaceRange build, whose lowering
uses about 38% of the ceiling, ran in 2.4 seconds of wall time. No other application-build limit changed.

## Application-Build Guest Memory

The application-build policy caps guest linear memory at its input cap times
64 bytes per input byte:

```text
max_wasm_memory_bytes = max_input_bytes × 64 = 1,048,576 × 64 = 67,108,864 (64 MiB)
```

Issue #333 measured Echo's `echo.dpo@2` components' peak guest memory (the
largest size any memory grew to) in bytes:

| Request | Lowerer input | Lowerer peak | Verifier input | Verifier peak |
| --- | ---: | ---: | ---: | ---: |
| Precondition fixture | 9,607 | 1,376,256 | 15,699 | 1,310,720 |
| Step fixture | 14,120 | 1,441,792 | 28,799 | 1,441,792 |
| Structured fixture | 15,554 | 1,507,328 | 31,643 | 1,441,792 |
| Mutation fixture | 18,263 | 1,572,864 | 37,090 | 1,507,328 |
| Identity fixture (echo#972) | 29,930 | 1,966,080 | 59,969 | 1,835,008 |
| Synthetic 16-leaf tree | 33,418 | 2,097,152 | 67,371 | 1,966,080 |
| Synthetic 64-leaf tree | 97,763 | 4,390,912 | 196,065 | 3,932,160 |
| Synthetic 128-leaf tree | 184,450 | 7,405,568 | 369,443 | 6,488,064 |
| Synthetic 256-leaf tree | 359,455 | 13,434,880 | 719,453 | 11,862,016 |
| jedit#410 ReplaceRange plan | 516,815 | 18,284,544 | not reached | not reached |
| Synthetic 512-leaf tree | 711,997 | 25,427,968 | not reached | not reached |

Growth is linear, not superlinear. The lowerer uses about 1 MiB plus 34 to
35 bytes per input byte: the slope is 34.8 between the 16- and 256-leaf
trees and 34.0 between the 256- and 512-leaf trees. The verifier uses about
15 bytes per input byte. At the 1 MiB input cap the lowerer would need about
36 MiB, so 64 MiB leaves about 1.8 times headroom. The old 16 MiB limit
refused every lowerer request above about 450 KB, including the ReplaceRange
plan.

The limit is fixed, like fuel, because exhaustion is part of the build
verdict: growth past it is refused with `ResourceLimitExceeded` on every
host.

## Application-Build Response Limit

`APPLICATION_BUILD_RESPONSE_LIMITS` is the response limit the application
build puts in every lowerer and verifier request: one output, eight
diagnostics, and 2,097,152 provider-authored response bytes. The verifier
runs under `ProviderHostLimits::APPLICATION_BUILD_VERIFICATION`, which is the
lowerer's policy with a larger input cap. Both caps are derived from the
lowering input cap `L` (issue #419):

```text
L                       = 1,048,576   lowering input cap
max_total_response_bytes = 2 × L       = 2,097,152   response bound
verifier max_input_bytes = L + 2 × L + 4,096 = 3,149,824
max_total_response_bytes ≤ max_output_bytes = 3,145,728
verifier max_input_bytes ≤ max_hostcall_bytes = 4,194,304
```

### Response accounting

Let `P` be the encoded package length in bytes. Count every embedded artifact
at its encoded size, including any copies. Add the package's own fields
(graph schema, footprint law, closure, identifiers and version), the encoded
typing certificate and all CBOR framing. Count map keys, container headers,
and byte-string length headers exactly once. For example,
a certificate carried as a byte string of 65,536 to 2,097,152 bytes takes
five more bytes for the CBOR header. The bytes inside that string already
include the certificate's own encoding.

The response validator counts the complete artifact bytes. It also counts
the UTF-8 bytes of the returned role (33), domain (25), any logical path
and each diagnostic's code, message and optional repair. The application
requires a single package and no diagnostics. Even with no path, the largest
admitted package is therefore `P = 2,097,152 − 58 = 2,097,094`. One more
byte fails response validation with `ResponseByteLimitExceeded`, reported
by the host as `ResponseLimitExceeded`.

This is an admission bound. A particular encoding of the certificate need
not fit for every Core input. The remaining certificate budget is the package
limit less all other encoded bytes, including the certificate field name and
its enclosing framing. Measure the final encoding even when the certificate
size is linear in Core.

### Verifier input accounting

Let `R` be the actual lowering request size, at most `L`. The host counts
WIT string and byte-list contents, including the 32-byte digests. It adds
no wire length prefixes, list descriptors, enum discriminants or fixed
numeric limits. CBOR headers inside an artifact still count as artifact bytes.

| Change from the lowering request | Logical bytes |
| --- | ---: |
| Keep Core, target profile, adapter, exports, lawpack, source, configuration and projection, including all bindings. Renumbered roles retain their widths. | 0 |
| Move Target IR to a top-level binding. Drop `06-target-ir` and `target-ir`. | −12 − 9 |
| Drop the requested package role and domain. | −33 − 25 |
| Add `02-executable-operation-package`, its auxiliary kind, coordinate, digest, domain and encoded bytes. | 31 + 28 + 33 + 32 + 25 + P |
| Request the verifier report by role and domain. | 30 + 41 |

The application build therefore sends `R + P + 141` logical bytes. At both
limits that is `1,048,576 + 2,097,094 + 141 = 3,145,811`, leaving 4,013
bytes below the verifier cap. The 4,096-byte envelope allowance covers the
141-byte change even using the entire response bound for `P`. This proof
depends on the application routing above. It does not cover arbitrary
provider requests, or guarantee guest fuel, memory or successful verification.

The [boundary tests](../../../crates/ambyte-cli/src/application_build/tests/provider_boundary.rs)
use a test-only schema and a canonical package containing Core, a format
field and a synthetic certificate. They exercise the host’s real response
validator, both logical byte counters and application verifier admission.
They make no claim about whether Echo would accept that package.

### Historical measurements

A historical build used 100 envelope bytes. The current application roles
and domains determine the 141-byte increase derived above.

The revised ReplaceRange (jedit `67a85dc4`, Echo `fc3fae38`, issue #419) is
the first request that needed this. Its verification request is 1,556,413
bytes:

| Part | Bytes | Share |
| --- | ---: | ---: |
| Lowering request: Core | 598,007 | 38.4% |
| Lowering request: source closure | 121,215 | 7.8% |
| Lowering request: Target IR, configuration, lawpack, profile, projection | 57,853 | 3.7% |
| Lowering request: envelope | 1,040 | 0.1% |
| Package: embedded Core | 598,012 | 38.4% |
| Package: embedded source, Target IR, intrinsic catalog and other lowering inputs | 176,068 | 11.3% |
| Package: its own fields (graph schema, footprint law, closure, ids) and framing | 4,118 | 0.3% |
| Verification envelope | 100 | 0.0% |

Core appears twice and makes up 77% of the request. The verifier used
6,005,912,878 fuel (35% of the ceiling) and at most 28,639,232 bytes of guest
memory (43% of the limit); the lowerer used at most 36,306,944 bytes. Fuel
and memory are not rescaled by the larger verifier input. Scaled linearly to
a verification request at the full 3,149,824-byte cap, this verifier would
use about 71% of the fuel and about 58 MB, 87% of guest memory; scaled to a
lowering request at the full `L`, the lowerer would use about 49 MB, 73%.
These are projections, not measurements: provider work is not linear in
size. Going over either is a deterministic refusal (`FuelExhausted` or
`ResourceLimitExceeded`), not a safety problem.

Before issue #419, the response cap and the verifier input cap were both the
1 MiB input cap, so the verifier input was the binding limit.

Issue #329 measured Echo's components (bytes):

| Request | Lowerer input | Package response | Verifier input | Report response |
| --- | ---: | ---: | ---: | ---: |
| Precondition fixture | 9,607 | 6,009 | 15,699 | 987 |
| Step fixture | 14,120 | 14,596 | 28,799 | 985 |
| Structured fixture | 15,554 | 16,006 | 31,643 | 1,003 |
| Mutation fixture | 18,263 | 18,744 | 37,090 | 985 |
| Identity fixture (echo#972) | 29,930 | 29,956 | 59,969 | 985 |
| Synthetic 64-leaf branch tree | 97,763 | 98,219 | 196,065 | 1,003 |
| Synthetic 256-leaf branch tree | 359,455 | 359,915 | 719,453 | 1,003 |

The verifier input is the lowerer input plus the package plus 80 to 100
bytes. Under the issue #329 caps, a package could fit the response cap and
still make the verification request too large. The build
checks the request's WIT logical size before it invokes the verifier, and
refuses with `ProviderPackageExceedsVerifierInput`, naming both sizes. On
Echo's current lowerer this case is not reachable: the 512-leaf tree
exhausted the lowerer's former 16 MiB guest memory first. With the derived
caps above, the case is not reachable for a request within `L`; the check
stays as a guard.

## Failure Boundary

`ProviderHostFailureKind` owns stable categories for component digest, decode,
contract, instantiation, input, fuel, resources, response lifting, guest traps,
malformed responses, logical response limits, diagnostics, response admission,
and host invariants. `ProviderHostPhase` identifies configuration, preflight,
compile, instantiate, lower, verify, or response validation. Wasmtime errors are
retained only as bounded opaque diagnostics and do not define public failure
identity. Pure admission failures preserve their structured validation report.
Wasmtime 46 exposes store count-limit exhaustion through a pinned diagnostic
adapter rather than a public typed error; the exact runtime version and a zero
instance-budget regression test ratchet that mapping.

Checked malicious fixtures witness each execution boundary, including an invalid
canonical-ABI result discriminant, an instantiation-only data-segment failure,
and fuel exhaustion from a core start function. The fixture inventory binds
source inputs and component SHA-256 digests. The `provider-runtime-dependencies`
xtask also pins the direct and resolved Wasmtime feature closure and rejects
`wasmtime-wasi` or a second workspace owner.

## Residual Boundary

The modeled guest failure classes return stable host failures and leave later
invocations and the compiler test process usable. This is an in-process native
Wasmtime host, not an operating-system process sandbox: it does not claim
containment from an implementation fault in Wasmtime or trusted Ambyte host code.
There is also no manifest-backed resolver, package loader, mutable component
cache, browser component runtime, Echo-owned production provider, target runtime
execution, or admission execution in this crate.
