# Desktop export: stage 1 (A1, A4, A5)

## Changes

- **A1:** Settings → Performance → Export timing displays the last finished
  timed export's GPU phase spans, stage counts, untimed pass counts and passes
  sorted by descending GPU duration. It warns when stages are missing timestamps.
  Start the desktop app with `CALIBRAW_GPU_STAGE_TIMING=1`. This must be set before
  device creation; unsupported adapters show an unavailable message. Timing
  remains off by default. These are GPU timestamps, not CPU/readback/encoder or
  wall-clock export times. Adjacent GPU passes can overlap, so their durations
  must not be interpreted as an additive breakdown of wall-clock time.
- **A4:** `srgb_encode` uses a lazy 4096-interval cubic Hermite LUT above the
  sRGB knee, with the exact linear branch below it. The signed/unclamped
  intermediate encoder remains analytic. Gamut compression in
  `pipeline/color_profile.rs` uses another 4096-interval Hermite LUT for
  `x / cbrt(1 + x³)` over `[0, 8]`, falling back to the original formula above
  that range. Gamut scale constants are computed once per output transform,
  rather than once per pixel. Thresholds, brightness compression, colour-space
  matrices, out-of-range clamps and WGSL remain unchanged. Each table stores
  values and exact slopes (about 32 KiB per table), shared across threads.
  These numerical helpers belong to shared core; no Android-specific code or
  platform configuration is changed.
- **A5:** The desktop library batch worker coalesces progress, item-start and
  item-finish repaint requests using a 1/30-second delay, compensating for
  egui's predicted frame time. Whole-batch completion still wakes immediately;
  cancellation keeps its existing immediate wakeup. Export chips no longer
  draw egui's continuously repainting spinner; their text/progress remains.
  Moduwu's progress bar already animates at 30 Hz. This limits export-driven
  idle redraws, not user input, preview rendering or other independent tasks.
  The existing 80 ms worker polling fallback stays in place. Android foreground
  services, JNI, manifests and publishing paths are untouched.

## Verification status

No Rust toolchain (`cargo`, `rustc`, `rustfmt`) is installed in the editing
sandbox. Compilation, rustfmt, clippy, architecture checks, GPU render parity
and interactive UI verification are **pending**, not claimed as passed.
No dependencies, crate boundaries, serialized settings or shader bindings changed;
no new `unwrap()`/`expect()` calls or unit tests were added.

An auxiliary Python/ctypes sweep reproducing float32 operations and libm curves
at 100,001 positions per LUT found maximum absolute interpolation differences
of approximately `2.38418579e-7` (0.015625 of a 16-bit step) for both curve shapes.
This is a sampled numerical sanity check, not a proof for the whole pipeline or
an executed Rust test. Small rounding changes are possible; output is not claimed
bit-identical. GPU parity must still pass against pre-change goldens.

New parity cases cover saturated shadows around the sRGB knee, saturated HDR
highlights and Display P3 highlights:

- `data/render-parity/scene/output-lut-shadows.json`
- `data/render-parity/scene/output-lut-highlights.json`
- `data/render-parity/scene-display-p3/output-lut-highlights.json`

Golden PNGs are local-only by repository convention. Generate reference goldens
with the **original analytic implementation** (base commit
`f17bb73c32062d7ba9ac87021534c9b3e8908372`) and the same fixtures/adapter, then
compare this implementation without `CALIBRAW_PARITY_BLESS`. Do not bless changed
output to make this optimization pass. Existing cases must also keep passing
against their existing goldens. Missing goldens cause the local parity test to
fail; CI skips missing goldens, so a green CI run alone is not numerical validation.

## Linux Mint commands

Use the repository's Rust 1.95 toolchain and Linux native dependencies described
in [DEVELOPMENT.md](DEVELOPMENT.md), including the pinned Lensfun build and LibRaw.
On a supported Vulkan GPU (or Mesa lavapipe), from the repository root:

```sh
cargo fmt --all -- --check
cargo check --locked -p calibraw-ui --bin calibraw
cargo test --locked -p calibraw-core
cargo test --locked -p calibraw-gpu --test render_parity
cargo xtask arch-check
cargo xtask cfg-ratchet
cargo xtask ui-lint
cargo xtask migrations

# Full host-side checks (no Android build is needed):
cargo clippy --locked --workspace --all-targets --all-features -- \
  -D warnings -W clippy::perf -W clippy::large_stack_arrays \
  -W clippy::redundant_clone -W unreachable-pub
cargo test --locked --workspace --all-targets
cargo deny check
cargo build --locked --release -p calibraw-ui --bin calibraw

CALIBRAW_GPU_STAGE_TIMING=1 cargo run --locked --release \
  -p calibraw-ui --bin calibraw
```

For manual verification, run a batch of large RAWs, open Performance settings
and expand Export timing after a file finishes. Confirm that phases/pass times
update, cancellation remains responsive and completion is shown immediately.
Repeat without the environment variable and confirm the panel explains how to
turn collection on. Compare idle export UI CPU usage on a 60/120 Hz monitor
without concurrent thumbnail loading or editing; unrelated animations/input can
legitimately request additional frames. Measure export speed separately with
stage timing disabled, because timestamp instrumentation itself adds overhead.
