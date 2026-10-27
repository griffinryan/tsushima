# Validation status

## Environment and automated checks

Validated on 2026-10-26/27 with Rust 1.98.1, Bevy 0.19.1, macOS 27.0.1,
Apple M3 Pro (18 GPU cores), 18 GB memory, and the Metal backend.

- 14 Rust tests and four Naga shader composition tests pass.
- Clippy passes with warnings denied; formatting and diff whitespace checks pass.
- Release build succeeds.
- Real GPU runs verify wind/terrain parity at six positions/times/directions
  covering calm, cinematic, and strong presets.
- The scene streaming test runs Bevy's actual automatic bounds calculation
  through four teleports and checks that shader-deformed grass retains its
  conservative bounds. Grass/tree entities use `NoAutoAabb`; otherwise Bevy
  replaces their bounds with undeformed mesh/template bounds.
- Grass LOD prefixes are deterministic and uniformly cover all 512 placement
  cells. Tree tests check matching branch attachment metadata in wood and canopy.
- Shader tests cover forward, depth/normal, shadow and leaf compute.

GPU access works when the native executable is launched outside the restricted
sandbox. Earlier “Unable to find a GPU” results described the sandbox, not a
hardware or renderer limitation.

## Visual evidence

Generated files are ignored by Git under `captures/`:

| Run | Evidence |
| --- | --- |
| `baseline/` | Original foliage, three eight-second/30 fps clips |
| `cinematic-v1/` | First denser/stronger iteration; exposed an existing culling defect |
| `cinematic-final/` | Three matched views after preserving procedural bounds |
| `verified/` and `verified-repeat/` | Fixed-lighting-noise meadow captures; 30/30 repeated PNGs byte-identical |
| `verified-calm/` | One-second calm motion check |
| `strong-check/` | Four-second strong-wind grove sequence |
| `cinematic-final/meadow-before-after.png` | Baseline left, corrected cinematic default right |

The baseline harness was recorded before changing wind or foliage. It used the
original 3.2 m/s wind defaults; the final cinematic preset uses 5.5 m/s. Cameras,
simulation sample times, lighting, world seed, and resolution match. This is an
art-direction comparison, not an isolated density-only experiment.

The corrected meadow removes the sharp missing-patch edges and fills the
foreground. Grove sequences show rolling grass motion and changing canopy
silhouettes. Tree trunk, branch and leaf responses use distinct scales; falling
leaves originate in the deformed canopy. The far landscape still uses coarse
terrain and crossed tree impostors, so this is not a claim of visual parity with
Ghost of Tsushima.

Capture completion waits for every PNG to be written. Logs include GPU/OS
information, camera and completion status; the script records settings, revision,
source hashes and tracked diff, and makes MP4s/contact sheets. Reproducibility
means fixed input/time on the same backend, not cross-vendor image identity.
The first repeat check exposed contact-shadow noise driven by Bevy's rendered
frame count. Capture mode now fixes only the global lighting-noise seed; it
preserves the engine frame counter for culling/change tracking. A layout test
checks the pinned Bevy uniform offset. After this fix, all 30 repeated frames
matched byte-for-byte. The calm foreground grass crop is identical between the
first and last frame (SSIM 1.0); detached leaves still fall under gravity. Earlier
eight-second clips retain normal temporal grain.

## Performance

Capture timings are intentionally excluded: screenshot readback, PNG encoding
and waiting make those frame times unsuitable for performance claims. The
uncaptured 15-second traversal is a quick performance sample. The earlier long
run was stopped at the user’s request and produced no final percentile report.
Longer benchmarks are opt-in through `--duration`; short results do not certify
performance across the entire world.

The 15-second uncaptured Metal sample, excluding the first three seconds:

| Metric | Result |
| --- | --- |
| Median | 24.39 ms (about 41 fps) |
| p95 | 35.87 ms |
| Maximum | 44.31 ms |
| Peak resident patches | 443 |

See `captures/quick-benchmark.log`. This cinematic default **does not meet the
60 fps target** on this sample. The extra foliage and corrected visibility cost
more than the original sparse scene; F2 remains available, but reduced-mode
performance was not measured here.

The target remains 1080p/60 fps (median ≤16.7 ms, p95 <20 ms). Cinematic quality is
the selected default; reduced grass draw distance remains available with F2.
Windows/Vulkan and DX12 hardware performance has not been measured in this session.

## Remaining limitations

The implementation retains CPU-generated blade buffers and patch culling rather
than GPU-generated indirect grass. Procedural seed heads are simple geometric
silhouettes, not authored pampas tufts. Very distant fields use the existing
terrain material. Full fluid simulation, character displacement, TAA motion
vectors and a multi-view tree impostor atlas remain outside this change.
