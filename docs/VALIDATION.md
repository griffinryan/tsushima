# Validation status

Validated in the restricted macOS workspace on 2026-10-26, using Rust 1.98.1 and cached Bevy 0.19.1. Host hardware reports Apple M3 Pro (18 GPU cores), 18 GB memory.

## Completed

- Native development build.
- Ten Rust tests: finite/deterministic sampling; shared terrain edges; grass root placement; tree bounds; nonempty impostor alpha silhouettes; calm wind; continuous wind; tile coordinates; the complete CPU scene/control setup with asynchronous streaming and asset reclamation across four teleports; and leaf compute binding access/offset validation against the production layout.
- Four offline Naga shader composition/validation tests against the actual Bevy 0.19.1 shader sources: forward vegetation, shadow vegetation, depth/normal vegetation, and leaf compute.
- Clippy with warnings denied and rustfmt checking.

The shader suite requires the downloaded Bevy crate sources under Cargo's registry cache. It resolves `CARGO_HOME`, falling back to the user's home directory.

The leaf layout regression test reproduced the reported pipeline mismatch before the fix. Bindings 0 and 2 now use `storage_buffer_read_only(false)`; binding 1 retains `storage_buffer(false)`. All three disable dynamic offsets to match dispatch. Offline shader compilation alone does not validate this Rust/WGSL binding contract.

## Blocked by this execution environment

Both default-backend and explicit `WGPU_BACKEND=metal` smoke launches stop during Bevy renderer initialization with:

```text
Unable to find a GPU! Make sure you have installed required drivers!
```

The sandbox does not expose a graphics adapter. No scene screenshot, GPU execution result, visual approval, or measured frame-rate claim is available. The compute shaders compile offline, but actual device pipeline validation and GPU/CPU readback parity still need a graphics-enabled run.

## Hardware acceptance still required

Run `cargo run --release -- --smoke --capture` on macOS/Metal and Windows/Vulkan; test DX12 separately as a fallback. Expect a clean exit, a GPU parity success log, and `captures/overview.png`.

Then inspect the three viewpoints while changing wind direction and speed. Check rooted grass, coherent gusts, moving shadows, fading grass density, canopy/impostor transitions, occasional canopy-origin leaves, and terrain-aligned settling. Check calm wind, pause/resume, camera movement, and screenshots.

Run `cargo run --release -- --benchmark` on both reference machines. The ten-minute route reports frame-time percentiles and peak patch count. Targets are median ≤16.7 ms and p95 <20 ms at a 1920 × 1080 render resolution. Inspect maximum frame time and streaming behavior separately. These targets are not yet certified.

## Current implementation boundaries

- Terrain detail and grass are streamed. The modest tree placement list and shared tree assets remain resident; visibility ranges and frustum culling select their rendered detail.
- Tree impostors use two crossed orthographic views, not a full view-dependent atlas. They are intended for distant silhouettes.
- Grass uses CPU-generated static blade buffers, GPU deformation, and patch-level culling. Indirect GPU culling is not required for this first finite world.
- Shadows use matching deformation in all passes. MSAA is the baseline; motion-vector/TAA support is not enabled.
- Quality controls currently adjust grass range. Dynamic resolution and automatic quality selection are not implemented.
