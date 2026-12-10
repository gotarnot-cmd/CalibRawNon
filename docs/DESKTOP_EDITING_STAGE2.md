# Desktop editing stage 2: Auto Tone, curves and sensor calibration

## Behaviour

### B1: Auto Tone

The Light card's **Auto** button makes a conservative relative correction from
its current display-encoded luminance histogram (0.5%, 50%, 99.5% percentiles).
It adjusts Exposure, Contrast, Blacks and Whites, not the RAW black-level
calibration. Exposure moves by at most one EV per invocation, with highlight
headroom limiting positive movement. This is a heuristic for the rendered
image, not a scene-referred exposure meter: clipped radiance cannot be recovered
from a display histogram. Repeating Auto after the preview settles refines the
result. Empty, nearly constant, wholly clipped, stale and Original-view
histograms do not offer a suggestion. The histogram is requested even when its
plot is collapsed. No Auto settings need to be serialized: the resulting
ordinary Light controls are saved and undoable as usual.

### B3: Tone Curve

**Copy curve / Paste curve** use a typed session-local clipboard shared between
photos. They transfer the master and three channel point curves, ToneResponse
and the four parametric values, not exposure, brightness or other edits. This
is not an OS text clipboard/import format.

**Point / Parametric** selects the visible controls without baking or replacing
the point curve. Parametric mode offers Highlights, Lights, Darks and Shadows.
The four values are serialized separately in `exposure.parametric_tone`, in
Shadows/Darks/Lights/Highlights order, each in -100..100. The parametric input
mapping precedes the master point curve in its existing scene-curve coordinate
system, then the existing per-channel curves apply. Each quarter has a smooth,
endpoint-preserving `sin²` bump of at most 0.04, with derivative zero at quarter
boundaries. This keeps the input mapping monotonic; the point curve itself can
still be inverted deliberately. This is CalibRaw's own regional curve, not a
claim of Lightroom's proprietary curve parity.

Values occupy previously zero/reserved metadata z components of the four global
packed curves. Rust and WGSL retain the same buffer sizes, offsets and bindings;
`common.wgsl`, `stage_params.rs` and `tonemap.wgsl` document the contract. Zero
values retain the old shader path and identity handling. Local-mask curves and
XMP preset import behaviour are unchanged. Curve reset, card disable, preset/
adjustment transfer, preset strength and edit-history labels include the new
values. The point editor continues to display the point curve, not a baked
combined curve.

### B2: Dead pixels / dark-frame calibration

The desktop adjustment panel adds **Dead pixels** for native sensor mosaics.
Enter zero-based native decoded-RAW X/Y coordinates (before orientation, crop,
lens correction or preview reduction), then **Mark pixel**. Individual marks
can be removed; **Clear calibration** removes the whole map. This is explicit
coordinate entry, not a click-to-mark overlay on the transformed preview.

**Import dark frame** opens a native file picker and decodes the covered-lens
RAW on a worker behind the existing decode gate. It requires matching make,
model, CFA and native dimensions, rejects visibly illuminated frames, and uses
the existing isolated-hot-pixel detector to build a portable coordinate map.
It merges that map with existing marks. A stale worker result is discarded when
the document generation or previous map has changed. Import cancellation leaves
the map unchanged. Dark-frame bytes and external paths are not stored or needed
for later exports. This is defect calibration, **not dark-current subtraction**.
A dark exposure cannot identify nonresponsive photosites: mark those manually
using an illuminated image.

**Current limit: 32 photosites total per photo**, including manual and imported
marks. Oversize imports fail atomically with an explicit message; they are not
silently truncated. This intentionally bounded first implementation keeps the
existing Copy-based ExposureParams model; it is not an unlimited camera-wide
calibration database. Maps are bound to camera make/model and native extent,
not a body serial number. The UI is offered only on desktop; no Android service,
JNI, manifest, picker implementation or publishing code was changed.

`exposure.sensor_defects` stores extent, a stable camera-model key and the bounded
coordinate map. Shared `SourceCorrections` repairs it with the existing
same-colour neighbour interpolation before automatic hot-pixel removal and lens
correction. All source-preparation callers carry the map: open, preview rebuild,
export, batch, thumbnails, CLI and parity. It participates in source-cache keys
and undo-triggered source rebuilds. Failure suppression is keyed to the failed
map as well as automatic-hot-pixel state, so failure of an older in-flight
request cannot suppress a different calibration. Defect maps are photo-specific:
ordinary Detail preset/paste/reset operations do not copy them to another photo.
They are independent of the Detail card switch; clear the calibration to disable
it. A mismatched saved map warns on open and fails export rather than applying
coordinates to a different sensor.

## Sidecar compatibility

Both new fields have `#[serde(default)]`; all-zero parametric values and empty
maps are skipped on serialization. Old sidecars therefore keep their rendering
and default fingerprints without rewriting older fields. No old layout is
transformed, renamed or reinterpreted, so no version migration or removal marker
is needed for these additive identity-default fields. Existing migration code
still runs unchanged. Validation rejects invalid region values, oversized maps
and coordinates outside the declared calibrated extent. Existing format fixtures
exercise files without the new fields; new rejection fixtures cover malformed
new data. Render fixtures cover nonzero parametric values and sensor maps on
Bayer, X-Trans, monochrome and a binned preview source.

## Verification status

Native cargo/rustc/rustfmt are absent from the editing sandbox. **Compilation,
clippy, arch-check, ui-lint, shader/layout contracts, format-fixture execution,
GPU render parity and interactive Linux verification remain pending.** No new
unit tests, production unwrap()/expect(), dependencies or target_os conditions
were added. Dependencies retain their existing ownership: numerical algorithms
and calibration live in core; GPU packing/shaders in gpu; dialogs, workers and
controls in ui.

Available checks performed here: git whitespace checks, JSON parsing, Rust
syntax parsing with tree-sitter, and source formatting with a temporary
WebAssembly rustfmt wrapper. The wrapper is not the repository's pinned native
Rust toolchain; run cargo fmt on Linux too. Verification tools are local ignored
cache files, not product dependencies. New PNG goldens are not generated here.

## Linux Mint commands

Use Rust 1.95 and the native dependencies/pinned LibRaw and Lensfun setup from
DEVELOPMENT.md. From the repository root:

```sh
cargo fmt --all -- --check
cargo check --locked -p calibraw-ui --bin calibraw
cargo check --locked -p calibraw-cli --bins
cargo test --locked -p calibraw-core
cargo test --locked -p calibraw-gpu
cargo test --locked -p calibraw-ui --lib
cargo xtask arch-check
cargo xtask cfg-ratchet
cargo xtask ui-lint
cargo xtask migrations
cargo clippy --locked --workspace --all-targets --all-features -- \
  -D warnings -W clippy::perf -W clippy::large_stack_arrays \
  -W clippy::redundant_clone -W unreachable-pub
cargo test --locked --workspace --all-targets
cargo build --locked --release -p calibraw-ui --bin calibraw
cargo run --locked --release -p calibraw-ui --bin calibraw
```

For fixtures specifically:

```sh
cargo test --locked -p calibraw-core --test formats
cargo test --locked -p calibraw-gpu --test render_parity
```

New parametric/calibration cases intentionally produce new images; generate and
review their local PNG goldens with the existing `CALIBRAW_PARITY_BLESS=1`
workflow. Review the complete golden diff: existing zero/default cases must not
be re-blessed to hide a regression. The earlier Stage 1 LUT parity must still be
checked against its analytic reference, not approved incidentally by blessing
these new Stage 2 cases. CI skips missing render goldens; a green run without
local reference images is not visual validation.

### Manual checks

- Open an old sidecar, compare with its old render, save/reopen, and verify its
  defaults have not gained active controls.
- Auto on dark/bright/flat/clipped images; undo/redo and rapid control changes
  while histogram readback is pending. Auto should not consume old-image bins.
- Copy curves between photos, paste/undo, change Point/Parametric modes, disable/
  enable/reset Tone Curve, save/reopen and export in each output colour space.
- Mark an isolated dark and hot photosite and an edge photosite; check reduced
  preview, 1:1, export and thumbnail, with and without lens correction. Remove a
  mark and undo/redo it to exercise native-source rebuilding.
- Import a real covered-lens RAW, a mismatched RAW, a raster, an illuminated RAW
  and a frame exceeding the map capacity. Verify failures leave previous marks
  intact, and changing photos/undoing while import runs discards a stale result.
- The first calibrated source rebuild runs before demosaic; do not compare
  native RAW coordinates with rotated/cropped screen coordinates directly.

## Stage 2 files

- `crates/calibraw-cli/src/bin/calibraw-develop-export.rs`
- `crates/calibraw-core/src/pipeline/adjustment_blend.rs`
- `crates/calibraw-core/src/pipeline/adjustment_groups.rs`
- `crates/calibraw-core/src/pipeline/auto_tone.rs`
- `crates/calibraw-core/src/pipeline/basicadj.rs`
- `crates/calibraw-core/src/pipeline/mod.rs`
- `crates/calibraw-core/src/pipeline/processing.rs`
- `crates/calibraw-core/src/pipeline/sensor_defects.rs`
- `crates/calibraw-core/src/pipeline/source_corrections.rs`
- `crates/calibraw-core/src/sidecar/validation.rs`
- `crates/calibraw-gpu/src/pipeline/gpu/stage_params.rs`
- `crates/calibraw-gpu/src/shaders/common.wgsl`
- `crates/calibraw-gpu/src/shaders/tonemap.wgsl`
- `crates/calibraw-gpu/tests/render_parity.rs`
- `crates/calibraw-ui/src/app/develop_state.rs`
- `crates/calibraw-ui/src/app/edit_history/step_changes.rs`
- `crates/calibraw-ui/src/app/job_state.rs`
- `crates/calibraw-ui/src/app/lifecycle/document_load.rs`
- `crates/calibraw-ui/src/app/lifecycle/documents.rs`
- `crates/calibraw-ui/src/app/lifecycle/pickers.rs`
- `crates/calibraw-ui/src/app/lifecycle/startup.rs`
- `crates/calibraw-ui/src/app/preview_histogram.rs`
- `crates/calibraw-ui/src/app/processing_export/batch.rs`
- `crates/calibraw-ui/src/app/processing_export/lens.rs`
- `crates/calibraw-ui/src/app/saved_edits.rs`
- `crates/calibraw-ui/src/app/ui_state.rs`
- `crates/calibraw-ui/src/ui/sidebar/develop.rs`
- `crates/calibraw-ui/src/ui/sidebar/navigation.rs`
- `data/formats/sidecar/invalid-defect-coordinate.expected.json`
- `data/formats/sidecar/invalid-defect-coordinate.json`
- `data/formats/sidecar/invalid-defect-count.expected.json`
- `data/formats/sidecar/invalid-defect-count.json`
- `data/formats/sidecar/invalid-parametric-tone.expected.json`
- `data/formats/sidecar/invalid-parametric-tone.json`
- `data/render-parity/bayer-hot-binned/sensor-calibration.json`
- `data/render-parity/bayer-hot/sensor-calibration.json`
- `data/render-parity/mono-hot/sensor-calibration.json`
- `data/render-parity/scene/parametric-tone-extremes.json`
- `data/render-parity/scene/parametric-tone.json`
- `data/render-parity/xtrans-hot/sensor-calibration.json`
- `docs/DESKTOP_EDITING_STAGE2.md`
