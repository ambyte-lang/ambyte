# Using Studio with Ambyte

[Studio](https://github.com/flyingrobots/studio) is a separate Apache-2.0 library. Its programs use ordinary Ambyte lawpack imports. A host needs the pinned bundles and a matching provider for `echo.dpo@1`. Bounded values alone do not establish compatibility.

- [Track composition](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/synth/track.ambyte) uses `studio.synth@1` to describe up to eight patches and 64 notes.
- [Voice design](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/instrument/sub-pad.ambyte) uses `studio.instrument@1` to describe an instrument.
- [Ambient presets](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/ambient/mood.ambyte) use `studio.ambient@1` to configure background synthesis.

The [Studio checker](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/scripts/check.mjs) rebuilds all three bundles and verifies the example imports before compilation. Playback and waveform mapping belong to the host. Studio's Rust renderer assigns IDs 0 through 5 to melodic voices and 6 through 9 to percussion.

Existing programs keep their original coordinates and digests. To migrate a program, update its import and bundle together and verify the resulting artifact again.

## Convert an ambient preset

The host converts the [pinned mood preset](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/ambient/mood.ambyte#L12-L31) to the [renderer parameters](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/lib.rs#L21-L41) before playback.

- Divide `intensity`, `tension`, `bassWeight`, `space`, `brightness` and `masterGain` by 1000.0. The preset uses integer thousandths, so 650 maps to 0.65. The renderer uses floating-point values from 0.0 to 1.0.
- Pass `bpm` as beats per minute and `rootMidi` as a MIDI note number without scaling. The example limits tempo to 40–120 BPM and sets the root to 38.
