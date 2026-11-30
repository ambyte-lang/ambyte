# Retained typed-read source

`ReplaceRange.amblicit` and `edict.lawpack.json` are copied byte for byte from
Echo (GitHub `flyingrobots/echo`) commit
`40a962a61cebcd312bc07884d5e76ab9aa11d2d5`,
`crates/echo-edict-provider-lowerer/tests/fixtures/node-atom-read/source/`
(`ReplaceRange.edict` and `edict.lawpack.json`). They are the authored source
of Echo's retained `node-atom-read` package. Their SHA-256 digests are
`4ec3cbf32fd5d98987cbeeaff95d7c9c5ab734dac555e443aac52e8ab02bfbc5` and
`db0d6b921f97d81616eb278008cf050de69771a51417584233efc6d596ac5e90`.

The source imports the lawpack by the manifest digest that this compiler
authors from `edict.lawpack.json`, so it compiles unchanged. The `lawpack`
member of the build document is the authoring definition; its local resource
`echo-config` selects Echo's `compiler-produced-bounded-read/v1`. The
application build and the `echo-bounded-read` golden producer classify that
configuration (Echo ruling C012); it declares no `graphReads`, so the
retained intent carries `semanticBound`.

`crates/amblicit-syntax/tests/semantic_bound_emission.rs` and the
`echo-bounded-read` case of `cargo xtask target-ir-goldens` compile these files
under `echo.dpo@1`. No Target IR is written by hand.
