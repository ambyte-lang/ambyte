# Echo Provider Package Fixture

`v1/` is Echo's provider package, copied unchanged. The public application
build test `crates/amblicit-cli/tests/echo_package_build.rs` builds the
retained `node-atom-read` program (`fixtures/lang/bounded-read/`) through it:
the package's own lowerer and verifier components run in the compiler's
provider host. `fixtures/providers/echo-generated/` stays the provider-envelope
fixture; it is not a loadable package.

## Provenance

| Field | Value |
| --- | --- |
| Repository | `flyingrobots/echo` |
| Source commit `P` | `dd8e2af13eca9d9d5085a2c65540805287cff3a7` (merge of Echo PR #1208, which closed flyingrobots/echo#1052) |
| Source path | `schemas/edict-provider/package/v1` |
| Git tree of the source path at `P` | `7904167642185d73e2eb9aef25bf7dce8aba1b13` |
| Copy | `git archive P schemas/edict-provider/package/v1`, extracted into `v1/` with no byte changed |

`P` is an ancestor of Echo's `main`. To recheck the copy, in an Echo clone and
then in this repository:

```sh
git merge-base --is-ancestor dd8e2af13eca9d9d5085a2c65540805287cff3a7 origin/main
git rev-parse dd8e2af13eca9d9d5085a2c65540805287cff3a7:schemas/edict-provider/package/v1
git rev-parse HEAD:fixtures/providers/echo-package/v1
```

Both `rev-parse` commands print `7904167642185d73e2eb9aef25bf7dce8aba1b13`.

## Components

Each component's raw SHA-256 equals the digest that
`v1/provider-manifest.echo.json` binds for its role. The provider host checks
this before it instantiates a component, so a changed byte refuses the build
with `ComponentDigestMismatch` (test `a_changed_component_byte_is_refused`).

| Role | File | Raw SHA-256 |
| --- | --- | --- |
| `lowerer.echo-dpo` | `v1/components/lowerer.echo-dpo.component.wasm` | `53994814def677ae3fb0616f57662c076f0035fe7c383208b1f9f2c637120b01` |
| `verifier.echo-dpo` | `v1/components/verifier.echo-dpo.component.wasm` | `25bbbf8c0756e68fecdca5364051e4e7488ce6cf27a45f43576658c04eb531a8` |

## Manifest bindings

`v1/provider-manifest.echo.json` names provider `echo.edict-provider@1`
(`sha256:422514fd53eac6cbf0677c61e6239a3f447b04e9a8a17ef3032e12cfa30d1b98`),
ABI `edict:target-provider@1.0.0`, and these artifacts:

| Role | Kind | Digest |
| --- | --- | --- |
| `authority-facts.echo-dpo` | `authorityFacts` | `sha256:0347dd3ef916b20314c9d33fbd028432dfb53043fcb333390d8825dce72d7388` |
| `authority-facts.echo-lawpack` | `authorityFacts` | `sha256:0e74b34fa901809f3cfe2aacd52f4dea708aa6d8481761193d7e1cd1afeca879` |
| `generated-artifact-profile.echo-dpo-registration` | `generatedArtifactProfile` | `sha256:ff88be93c26cc533948d8a93601954dc391912d593ca1e96115c846cbf2c5b5d` |
| `lawpack.echo-dpo` | `lawpack` | `sha256:8abe773a94945fe1f46573bf4dc166a10ef723f5f5479e27ad03f7c891b77330` |
| `lowerer.echo-dpo` | `lowerer` | `sha256:53994814def677ae3fb0616f57662c076f0035fe7c383208b1f9f2c637120b01` |
| `provenance.provider-generation` | `generationProvenance` | `sha256:9de9444e9849be41c030cafc59ba0c8ccaab1d278f0ffcc0ec5dbdf9c0c6d99f` |
| `review.provider-generation` | `reviewArtifact` | `sha256:fcc6edc9dfa10e83dbc57c91eec54614e62187c5a3374fddb8a4f3b709d8af21` |
| `schema.echo-provider-artifacts` | `artifactSchema` | `sha256:6ae6046e025829cde9d4ddb068480a8971487dd91152c600a2243c9cee27b0f3` |
| `target-profile.echo-dpo` | `targetProfile` | `sha256:2e2494121aecf5e6a2d920f5fb85408825d394765fad41484c416397c920fb04` |
| `target-profile.echo-dpo-2` | `targetProfile` | `sha256:7cadb97e7e2d3f586f3e16ebfe5b357346a33a4e27f3beeb63f0b8889835cc50` |
| `verifier.echo-dpo` | `verifier` | `sha256:25bbbf8c0756e68fecdca5364051e4e7488ce6cf27a45f43576658c04eb531a8` |

The manifest's 34 `schemaBindings` all name `schema.echo-provider-artifacts`
in format `selfContainedCddlV1`; the manifest file is the authority for their
domains and root rules.

The `target-profile.echo-dpo` bytes here equal
`fixtures/providers/echo-target-profile/generated/primary/target-profile.echo-dpo.cbor`.

## Updating

Replace `v1/` only with another merged Echo commit's
`schemas/edict-provider/package/v1`, whole, and update every value above. Keep
no older package beside it.
