# Validation status

## Engine workspace refactor — 2026-10-29

Validated locally on Rust 1.98.1, macOS 27.0.1, Apple M3 Pro (12 CPU cores, 18 GB memory), Metal, at native 1920 × 1080. Baseline revision: `6266140c52be39d53c41de6b1492954d07cca649`.

- Before extraction: 35 Rust tests and eight shader-composition tests passed.
- After extraction: 41 Rust tests (36 engine, five application), eight shader-composition tests, and the Python provenance regression test passed. Coverage includes headless streaming/cancellation, probe slot reuse, CPU/GPU layouts, CLI translation, warm-up/capture timing, and command visibility between scheduling sets.
- Workspace formatting, Clippy with warnings denied, documentation generation with warnings denied, locked offline release build, and diff whitespace checks passed. The release binary's help command also works from outside the checkout.
- Both native GPU smoke runs completed 720 frames with wind/terrain parity, all 40 cloud checks, 441 generated patches, and no pending generation at completion. Logs: `captures/refactor-before-smoke-native.log` and `captures/refactor-after-smoke-native.log`. Sandboxed GPU launches failed to discover an adapter; native runs passed.
- Shader sources and dependency versions are unchanged. Engine source has no application imports, process-argument reads, or keyboard bindings.
- GitHub Actions was added for CPU/headless/shader checks. The hosted Linux workflow and Windows/RTX hardware have not been run in this local session.

Capture evidence uses `captures/refactor-{before,after}-{baseline,ethereal}` for all four viewpoints and `captures/refactor-{before,after}-{baseline,ethereal}-transition` for eight-second clear-to-rain sequences at one captured frame per second. Pre-refactor captures used the preserved baseline executable while source extraction was underway; their metadata explicitly separates baseline executable source hashes from the updated capture tooling. These captures are regression evidence, not performance measurements.

Comparison of 24 matched frames found 23 byte-identical PNGs. The remaining baseline-look grove frame has SSIM 1.000000 (rounded by FFmpeg) and PSNR 97.15 dB. All 16 weather-transition frames are byte-identical. Detailed comparison: `captures/refactor-comparison.json`. No visible rendering regression was found in this sample; it is not the full 64-case review matrix.

### Refactor performance comparison

The quick suite used one repeat per build, without captures or GPU profiling. Initial stationary p95 values were 74.94 → 76.80 ms for meadow and 92.09 → 96.07 ms for woodland. Two after-refactor traversal attempts were interrupted by monitor removal and window closure; no CSV was produced, so those interrupted runs are not performance results. A final run with display sleep inhibited completed the full sample.

A separate sequential woodland comparison of the saved original executable and the refactored executable produced:

| Build | Median | p95 | p99 |
| --- | ---: | ---: | ---: |
| Before | 71.54 ms | 91.12 ms | 99.64 ms |
| After | 73.46 ms | 90.90 ms | 95.82 ms |

The completed traversal comparison was 66.19 → 66.09 ms median, 79.63 → 80.96 ms p95, and 104.19 → 83.75 ms p99. Final traversal evidence: `captures/refactor-after-traversal-awake/`. Command: `/usr/bin/caffeinate -d -i python3 scripts/benchmark.py --no-build --suite quick --case traversal --repeats 1 --output captures/refactor-after-traversal-awake`. Display-sleep inhibition lasted only for that process.

The initial woodland p95 increase did not reproduce. These limited runs do not establish a statistically significant performance change. Both builds remain well above the existing 16.67-ms acceptance target. No claim of 1080p/60-fps acceptance is made. The benchmark scripts return nonzero for this existing performance-gate failure even when they complete and write all requested measurements.

Evidence: `captures/refactor-before-quick/`, `captures/refactor-after-quick/`, and `captures/refactor-repeat-{before,after}-woodland.{csv,log}`. The repeat metadata records both executable hashes, source hashes, commands, and environment in `captures/refactor-repeat-woodland-metadata.json`.

> Historical results below include the removed thunderstorm/lightning mode. Current review matrices contain 64 cases across clear, cloudy, foggy, and rain; historical measurements and capture paths are retained as recorded.

## Lightning removal — 2026-10-27

- 31 Rust tests and eight shader composition tests pass; Clippy with warnings
  denied, formatting, diff whitespace checks, and the offline release build pass.
- The 720-frame GPU smoke run passes, including wind/terrain parity and 40 cloud checks.
- `captures/no-lightning-baseline/` and `captures/no-lightning-ethereal/` each
  contain all 64 unique view/time/weather combinations and four 4×4 contact sheets.
  Meadow sheets were inspected for daytime and nighttime rain and fog.
- Eight-second clear↔rain sequences at one captured frame per second pass in
  baseline daytime and ethereal midnight looks. Outputs are in
  `captures/no-lightning-{baseline,ethereal}-to-{rain,clear}/`; contact sheets
  were inspected. These are visual checks, not performance measurements.

## Historical environment and automated checks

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


## Weather revision: Metal validation

Validated on Apple M3 Pro / macOS 27.0.1 / Metal at 1920 × 1080, default half-resolution
clouds and full grass quality. `cargo test --offline` passes 18 CPU/scene tests and
five shader-composition tests, and Clippy passes with warnings denied. Native GPU
smoke runs complete 720 frames with wind/terrain parity, including nonzero wind
phase corrections. The final smoke log is `captures/weather-review/smoke.log`.

The [weather gallery](../captures/weather-review/index.html) contains all five
presets at meadow, grove, and vista, plus all five adjacent cycle transitions.
The [contact sheet](../captures/weather-review/contact.png) has one row per preset
(clear, cloudy, foggy, rain, thunderstorm) and columns meadow, grove, vista.
Transitions hold for two seconds, blend for five, and hold for three; the diagnostic
clips contain 100 frames at 10 fps. These are sampled review clips, not 60-fps video.

Storm-to-clear was captured twice: 98/100 PNGs matched byte-for-byte. The two other
frames differed in just three color-channel values total, by at most 2/255. This
supports repeatable progression, with tiny raster rounding differences; it does
not establish universal bit identity.

### Capture pauses versus real-time transitions

The user noticed pronounced live-window stutters during transition recording.
Visual capture intentionally sets simulation delta to zero while each screenshot
is read back and written to disk. That window is an offline capture preview, not
a real-time performance measurement. The renderer now also accepts scheduled
transitions outside capture mode and provides `--benchmark-stationary` with
separate initial/transition/settled timing reports. Benchmark transitions begin
after five simulation seconds to leave time for startup; normal/visual transitions
begin after two.

Uncaptured stationary 15-second runs, with the first three wall-clock seconds
excluded, produced:

| Transition | Initial median | Blend median | Blend p95 | Blend max | Settled median | Blend frames >50 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Clear → thunderstorm | 19.79 ms | 20.37 ms | 38.42 ms | 43.03 ms | 20.32 ms | 0 |
| Thunderstorm → clear | 20.51 ms | 20.15 ms | 38.64 ms | 43.49 ms | 19.54 ms | 0 |
| Clear → cloudy | 19.18 ms | 19.84 ms | 38.88 ms | 42.20 ms | 20.85 ms | 0 |

Logs: `captures/weather-review/live-*.log`. These short tests found no
transition-specific hitch spike. They **do not meet a consistent 60-fps target**:
median is about 20 ms and p95 about 39 ms, including the established scene cost.
They also do not exclude hitches on other hardware or during longer traversals.

Separate uncaptured traversal samples:

| Weather | Median | p95 | Max | Peak resident patches |
| --- | ---: | ---: | ---: | ---: |
| Clear | 19.03 ms | 36.45 ms | 42.15 ms | 443 |
| Thunderstorm | 19.76 ms | 37.76 ms | 42.46 ms | 443 |

Logs: `captures/weather-review/benchmark-*.log`. The prior foliage benchmark is
historical context rather than a controlled before/after performance comparison.
Windows/Vulkan and DX12 remain unmeasured. Quarter-resolution clouds are available,
but the numbers above all use the default half-resolution setting.

### Visual review and limits

The preset sheet shows distinct warm clear light, diffuse cloud cover, fog depth,
and cool wet storm shading. Review led to correcting a dark horizon band,
reducing stacked fog extinction, and compositing clouds before rain with per-sample
MSAA depth tests. Wet materials and cloud shadows share state across terrain,
near vegetation, and impostors. Existing coarse distant geometry and tree/grass
silhouettes remain visible limitations of the original scene.

Cloud lighting and environment-map convolution are approximations; this is not
visual or algorithmic parity with Ghost of Tsushima. There is no rain occlusion
beneath tree canopies, puddle accumulation, or weather audio in this implementation.

## Fluffier clouds: Real-Time Samurai Cinema adaptation (2026-10-27)

Research and implementation rationale: [Real-Time Samurai Cinema](REAL_TIME_SAMURAI_CINEMA.md).
The baseline was rebuilt before editing. Final captures use the same camera,
exposure, weather selection, simulation timing, and backend as the baseline.
All measurements here are Apple M3 Pro / Metal, 1920×1080, default half-resolution
clouds unless explicitly labeled quarter. Source and executable hashes, command
settings, revision, and working-tree diffs accompany each capture directory.

### Automated checks

- `cargo test --offline`: 20 CPU tests and 5 shader-composition tests passed.
- `cargo clippy --offline --all-targets -- -D warnings`: passed.
- Release build and GPU smoke: passed; 720-frame completion, wind/terrain parity,
  and the new cloud checks were observed. A duplicate asynchronous readback
  callback warning found during development was corrected with an already-verified
  guard; final capture logs verify each cloud check once.
- The one-time GPU suite checks eight known cloud-layer intersections, including
  horizontal rays and cameras below/inside/above the layer, plus 32 finite/bounded
  density, light-transmittance, and phase-function samples. Capture startup and
  smoke completion require GPU validation. These checks do not constitute a full
  physical accuracy test or image-quality proof.
- CPU cloud tests cover periodicity across all three axes, negative coordinates,
  channel-wise mip averaging, and constant-field preservation through the full chain.

### Visual evidence

Baseline directories: `captures/cloud-baseline-clear` and
`captures/cloud-baseline-cloudy` (vista, one second, one frame per second).
Final clear/cloudy directories contain all three bookmarks; remaining presets
and the quarter-resolution comparison use vista.

| Artifact | Purpose |
| --- | --- |
| [Clear before/after](../captures/cloud-clear-before-after.png) | Matched vista; baseline on left, updated clouds on right |
| [Cloudy before/after](../captures/cloud-cloudy-before-after.png) | Cloud bodies and blue-sky gaps replacing broad smooth cover |
| `captures/cloud-final-clear/` | Meadow, grove, vista; rounded shapes, lit rims, shaded bodies, foreground occlusion |
| `captures/cloud-final-cloudy/` | Larger clusters and stronger shadowing without collapsing fair-weather cover into a uniform sheet |
| `captures/cloud-final-foggy/`, `cloud-final-rain/`, `cloud-final-thunderstorm/` | Dense wet-weather cover and preserved fog/rain compositing |
| `captures/cloud-final-quarter/` | Same density field and large-scale appearance at reduced resolution |
| `captures/cloud-final-clear-to-cloudy/`, `cloud-final-cloudy-to-clear/` | Ten-second sequences at six captured frames per second |
| `captures/cloud-final-clear-to-thunderstorm/`, `cloud-final-thunderstorm-to-clear/` | Ten-second sequences covering both storm transition directions |

The revision produces round silhouettes and differentiated interiors. Development
captures exposed regular slab-sampling bands; fixed spatial offsets and a small
premultiplied reconstruction filter reduce them. Fine distant detail remains soft,
and some spatial sampling texture can remain, especially at quarter resolution.
These are original procedural clouds, not visual parity with the source game's
more detailed modeling and complete atmospheric lighting pipeline.

The GPU intersection tests cover unusual camera elevations numerically. Interactive
flight through the layer, live window resizing, and manual pause/resume have not
been separately exercised in this revision. Existing weather/wind continuity unit
tests pass. The far-depth compositor still cannot correctly obscure opaque geometry
located inside cloud volumes. Windows/Vulkan/DX12 remain unmeasured.

### Uncaptured performance

Fresh 15-second runs, excluding the existing three-second warm-up, with no parallel
renderer or build workload. Stationary transitions start after five simulation
seconds. These are whole-frame measurements, not isolated GPU cloud-pass timings.

| Run | Baseline median / p95 | Updated median / p95 | Updated max |
| --- | --- | --- | --- |
| Stationary clear → cloudy, whole sample | 20.17 / 38.80 ms | 24.01 / 38.28 ms | 44.96 ms |
| Stationary initial clear | 18.98 / 37.23 ms | 22.20 / 40.01 ms | 41.87 ms |
| Stationary transition | 20.35 / 38.70 ms | 24.69 / 38.69 ms | 43.21 ms |
| Stationary settled cloudy | 20.54 / 39.39 ms | 23.65 / 37.52 ms | 44.96 ms |
| Cloudy traversal | 20.14 / 38.85 ms | 23.05 / 38.61 ms | 42.90 ms |

No measured frames exceeded 50 ms in these samples. The additional median cost is
3.84 ms (19.0%) for the stationary sample and 2.91 ms (14.4%) for traversal. Resident
patch peaks remained 441 stationary / 443 traversal. Procedural noise is generated
once; empty density samples and opaque ray tails terminate early. Higher sampling
and more structured lighting still cost more than the old mostly smooth field.
The 60-fps target is **not met**. Quarter resolution remains available as a quality
tradeoff; its appearance was checked, but its performance was not separately timed.

Logs: `captures/cloud-baseline-benchmark.log`, `cloud-baseline-traversal.log`,
`cloud-final-stationary.log`, and `cloud-final-traversal.log`. All 14 final visual
runs completed and logged one successful cloud-validation result each, without
shader errors or panics. Four transition sequences each contain 60 frames spanning
ten simulation seconds. Contact-sheet inspection shows continuous weather-driven
coverage and lighting changes; it cannot rule out every motion artifact at higher
playback rates. Capture readback pauses are not included in the benchmarks.

Final smoke log: `captures/cloud-final-smoke.log` (720 frames, 441 generated
patches, both GPU validations passed). The final executable and every source hash
match the final capture metadata. No render-source changes were made after those
captures.


## Sky-driven woodland milestone (2026-10-27)

Implementation and research: [LIGHTING_AND_WOODLAND.md](LIGHTING_AND_WOODLAND.md),
[Patry dissection](REAL_TIME_SAMURAI_CINEMA.md#woodland-lighting-dissection-2026-10).

`cargo test` passes 24 Rust tests and seven composed-shader tests. Coverage includes
celestial periodicity/horizon continuity, finite visibility coefficients, forward-only
proxy intersections, scene streaming, and forward/depth/shadow foliage variants.
The shader suite also composes haze with single/multisampled depth and the sky
relighting compute shader. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
and `git diff --check` pass.

The interactive foliage regression was addressed by restoring visible/depth blade
coverage agreement and prior two-sided transmission behavior. Directional grass
casters now fade over 36–52 m instead of casting to 160 m. The camera uses Gaussian
shadow filtering explicitly. These choices supersede the initial plan where
necessary; see the implementation document for the reasoning.

`captures/lighting-verified-meadow/` records four seconds at 20 fps with wind,
the celestial clock, and normal frame-varying lighting noise enabled. All 80 frames
completed without renderer errors. A downsampled lower-grass ROI has a median
consecutive-frame absolute difference of 2.20 gray levels (maximum 3.29), with
maximum mean-luminance change 0.36 on a 0–255 scale. This checks broad brightness
pulsing; it is not proof that every fine shadow edge is temporally alias-free.

Early `lighting-final-*`, `woodland-review*`, and `woodland-night-review` captures
are development comparisons, not the final source state. The authoritative
captures use the `lighting-verified-*` prefix and include source hashes, binary
hash, source diff, and per-view `lighting.txt` settings.

Final fixed-view coverage includes dawn (06:00), noon, golden hour (16:30),
dusk (18:00), and midnight, plus cloudy, foggy, rainy, and storm conditions.
Every run completed its wind/terrain parity checks, 40 cloud GPU checks, haze
readiness fence, and screenshot write without shader errors. The foggy comparison
confirmed the correction to double-applied weather dimming: low forest layers
retain sky-colored haze rather than falling to black.

`lighting-verified-traversal` contains 100 frames over ten seconds, moving roughly
40 m through the woodland with live lighting noise. The path approaches the rock
receiver and crosses grass caster-fade/cascade regions. Contact sheets and sampled
frames show continuous lighting and persistent rock shadows; the movie is retained
for fine edge inspection. Fixed-view and traversal capture metadata hashes match
the final executable and all render source files.

### Frame cost

Stationary 20-second runs on Apple M3 Pro / Metal, 1920×1080, 4× MSAA, half-resolution
clouds, held clear weather/time, with the first three seconds excluded:

| View | Samples | Median | p95 | Maximum | Frames over 50 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Meadow | 767 | 22.02 ms | 38.12 ms | 47.20 ms | 0 |
| Woodland | 454 | 37.26 ms | 53.23 ms | 60.72 ms | 48 |

Both peaked at 441 resident patches. Screenshot readback is excluded. Logs are
`captures/lighting-verified-benchmark-meadow.log` and
`captures/lighting-verified-benchmark-woodland.log`. The preceding cloud milestone
reported approximately 24 ms stationary / 23 ms traversal, but its weather and
benchmark sequence differ; those are context, not a controlled speedup claim.
The woodland costs substantially more and neither view meets a consistent 60 fps
target. Per-pass GPU timestamps and actual resident GPU memory were not collected;
the allocation estimates in the implementation document are not residency measurements.

The final woodland smoke run completed 720 frames, generated 441 patches, passed
wind/terrain and cloud GPU checks, and verified haze readiness. Log:
`captures/lighting-verified-smoke.log`; its screenshot is `captures/overview.png`.

Fifteen final capture runs were checked for renderer errors and matching source /
executable hashes. Additional coverage includes the original grove, quarter-resolution
clouds at the vista, a ten-second clear-to-storm transition, and a complete day/night
cycle accelerated to 24 seconds. The accelerated-cycle exposure deliberately still
adapts in real seconds, so it lags rapid illumination changes more than the normal
24-minute cycle; use held-time captures when comparing material response.

Remaining visual limits are documented rather than hidden: coarse froxels can alias
thin shafts, procedural probe proxies cannot capture leaf-scale indirect occlusion,
and fine moving shadow edges are not guaranteed alias-free. The next content stage
is still separate from this lighting milestone.

## Ethereal look and streamed transfer (2026-10-27)

The new default is `--look ethereal`; `--look baseline` retains the previous
woodland visibility and ACES path. All validation below uses the Apple M3 Pro,
Metal, 1920×1080, 4× MSAA, and half-resolution clouds.

### Automated coverage

- 30 CPU/scene tests pass, including interrupted generation, teleports, bounded
  task/upload counts, slot-directory consistency, shared border transport, finite
  passive transfer data, white adaptation, periodic look evaluation, and fixed EV.
- Eight shader composition tests pass, including the new display pipeline and
  streamed relighting, plus foliage/depth/shadow, weather, rain, and both haze paths.
- `cargo clippy --offline --all-targets -- -D warnings` passes.
- Capture fences require stable geometry, faded resident probes, a matching relight
  generation, custom display pipeline readiness, and existing GPU wind/cloud checks.

### Image review

`captures/ethereal-review-baseline/` contains the 80 baseline cases.
`captures/ethereal-accepted-matrix/` contains the corresponding optimized ethereal
cases: meadow, grove, vista, woodland × 06:30, 12:00, 17:00, 00:00 × clear, cloudy,
foggy, rain, thunderstorm. Each case has a PNG and settings text; source/binary
hashes and diffs are in the capture root. Four contact sheets group each view's
20 cases. Matrix movies are slideshows, not motion validation.

Visual review found softer broad contrast, more readable shaded rock/trunk forms,
preserved red foliage, and atmospheric depth. An initial night treatment was too
bright and was revised to preserve nighttime darkness. Existing procedural canopy
silhouettes, coarse haze shafts, and rain's separate lighting remain visible limits;
these captures do not establish parity with Ghost of Tsushima's authored scenes.

Reducing the bilateral grid from 256×128×16 to 128×64×16 and using four-fetch
B-spline reconstruction produced 66.24 dB average PSNR over the matrix, with a
61.51 dB minimum. This is agreement with the larger-grid implementation, not an
artistic-quality metric. Intermediate contrast texture allocation dropped from
approximately 12 MiB to 3 MiB. Streamed transfer and irradiance buffers allocate
approximately 20.9 MiB and 4.3 MiB; GPU residency has not been instrumented.

Transition testing caught two issues beyond the still matrix: nighttime lightning
retained daylight-strength cloud radiance, and accelerated sunrise outran exposure
adaptation. Flash scaling now applies consistently to direct light, ambient light,
and cloud/environment radiance. Exposure adaptation scales with accelerated clock
speed. A woodland travel path that entered rock geometry now follows the existing
procedural path. These changes leave held-time, flash-free matrix cases unchanged.

Local bounce uses static proxy geometry, eight transfer directions, and approximate
six-axis sunlight visibility. It does not model moving indirect shadows, multiple
bounces, or local specular reflections. Probe publication currently uploads the
entire fixed transfer buffer; traversal performance must be considered separately
from settled views. Cross-vendor GPU validation remains outstanding.

### Final motion and runtime checks

- `captures/ethereal-final-path-storm/woodland.mp4`: 12 seconds of path travel,
  accelerated time, and clear-to-thunderstorm transition. The corrected flash
  preserves scene detail.
- `captures/ethereal-final-sunrise/grove.mp4`: eight seconds of accelerated cloudy
  sunrise. Exposure overshoot is resolved; a brief brightness dip remains at the
  existing single-source sun/moon handoff.
- `captures/ethereal-final-probe-check/woodland/000000.png`: final shader check
  after expanding the SH accumulators into explicit coefficients.
- `captures/ethereal-verified-smoke.log`: 720 frames, 441 generated patches,
  completed wind/terrain and cloud GPU checks, and no pending transport work.

### Frame cost

Uncaptured runs use held clear weather at 16:00. Stationary runs last 20 seconds;
the traversal lasts 30 seconds. The existing three-second warmup is excluded, but
remaining streaming can still contribute. These are whole-frame measurements,
not isolated GPU pass timings.

| Look / workload | Median | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Baseline meadow | 22.43 ms | 28.10 ms | 43.19 ms |
| Ethereal meadow | 41.27 ms | 53.96 ms | 59.12 ms |
| Baseline woodland | 41.66 ms | 50.66 ms | 58.98 ms |
| Ethereal woodland | 58.36 ms | 67.52 ms | 74.87 ms |
| Ethereal traversal | 41.83 ms | 62.43 ms | 91.31 ms |

Baseline logs are `captures/ethereal-benchmark-baseline-{meadow,woodland}.log`;
final ethereal logs are
`captures/ethereal-probe-optimized-{meadow,woodland,streaming}.log`.
Stationary runs peak at 441 patches and traversal at 442. Traversal ends at
transport generation 160, with six queued tasks and two uploads in its last frame,
within the eight-task/two-upload limits.

The new look reaches approximately 24 fps in the meadow and 17 fps in woodland
on this machine. It does not meet the 60 fps target. Further work should measure
per-pass GPU cost and replace whole-buffer probe publication with partial updates;
the baseline remains available for reproducible comparisons.


## 60 fps performance work — 2026-10-27 (UTC logs October 28)

**The consistent-60-fps milestone remains open.** The acceptance target is now
native 1920×1080 with p95 ≤16.67 ms on the M3 Pro, including traversal and weather
transitions. Windows/RTX 3060 performance remains unverified.

### Implemented and checked

- Persistent, coalesced partial transport uploads; resident-only relighting with
  shared sky samples; shared material query metadata and explicit coefficient reads.
- One per-frame environment radiance field reused by specular/diffuse filters;
  cached haze prefix integration. No temporal history, density reduction, resolution
  reduction, or change to the ethereal color/exposure controls.
- Conservative CPU bake rejection, invisible-blade deformation rejection, and
  shadow-membership updates only on boundary crossings.
- Wall-clock benchmark CSVs, startup/residency/pipeline fencing, continuous updates
  regardless of window focus, per-phase distributions, and hitch counts. The final
  harness requires a fixed minimum 30-second startup warm-up in addition to readiness.
- Capability-checked asynchronous GPU pass-boundary timestamps and CPU preparation/
  submission timings. Metal supports the custom timestamps on this adapter; Bevy's
  ordinary GPU diagnostics can report zero for unsupported spans. CPU preparation
  can include swapchain waiting. GPU spans overlap and must not be added together.
- 33 Rust tests and eight shader-composition tests pass. Tests compare partial
  publication to the full pool after teleports/slot reuse, verify shadow membership
  across camera moves, and compare conservative visibility rejection against the
  original exact intersection calculation. Clippy with warnings denied passes.

### Visual evidence

`captures/performance-before-matrix/` contains the fresh pre-optimization 64-case
reference. `captures/performance-radiance-matrix/` contains all 64 cases with the
shared radiance, query, relighting, upload, and haze changes. GPU wind/terrain and
cloud parity checks pass during these captures. The woodland sheet and the worst
numerical case (rainy meadow at dawn) were inspected against the reference.

Across the 64 cases, aggregate PSNR is 46.64 dB, with a minimum of 39.30 dB.
The worst case retains its silhouettes, composition, atmosphere, and palette, with
small surface-lighting differences. These metrics measure image agreement, not
artistic quality or motion stability. The earlier haze/partial-upload comparison
with original material evaluation measured 68.03 dB aggregate / 65.64 dB minimum.

An experimental combined-lobe shader produced black woodland matrix frames and was
removed. The retained implementation shares query metadata while keeping separate
lobe evaluation. Capture now rejects fully black outdoor review frames, and readiness
also waits for pending shader pipelines.

The later CPU bake acceleration, fully faded blade exit, and shadow-membership
change still require a final GPU visual/motion review. Existing still captures do
not certify those later changes or cached-environment behavior in motion.

### Runtime evidence, not final certification

All rows below are native 1080p / 4× MSAA / half-resolution clouds on M3 Pro Metal.
No screenshots were saved during these timing samples.

| Workload / implementation stage | Median | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Original ethereal woodland, original benchmark warm-up | 57.88 ms | 66.98 ms | 74.02 ms |
| Shared radiance cache, meadow, 20-second sample | 9.52 ms | 34.77 ms | 48.79 ms |
| Shared radiance cache, woodland, 20-second sample | 11.01 ms | 12.55 ms | 24.25 ms |
| Shared radiance cache, traversal, 60-second sample | 22.25 ms | 43.11 ms | 246.41 ms |
| Later traversal with GPU/CPU profiling enabled | 27.98 ms | 43.33 ms | 49.62 ms |

Original log: `captures/performance-before/woodland-isolated.log`.
Unprofiled cache results and raw frames: `captures/performance-radiance-cache/`.
Profiled traversal: `captures/performance-traversal-profile/`.

The original and cache runs used different readiness/warm-up rules; do not turn
these rows into a controlled speedup claim. The meadow run has substantial early
slow frames, motivating the fixed 30-second warm-up now in the harness. Profiling
adds overhead and cannot certify the target. The woodland row passes the frame-time
bar for one sample, but traversal clearly fails; the full repeated acceptance matrix
has not passed or been completed.

Isolation identified repeated environment-map raymarching as a major cost: before
sharing radiance, the woodland diagnostic without environment generation measured
9.36 ms median versus 33.46 ms for the full renderer. Isolation changes the image
and is evidence for investigation only. The later traversal trace also shows
significant preparation/wait time; it does not establish that async generation is
the sole remaining bottleneck.

### Interrupted validation and next checks

The latest trial in `captures/performance-faded-blades/` has no valid result:
macOS emitted `Monitor removed` and `No windows are open, exiting` before measurement
completed. A subsequent display query reported no active display. Final native GPU
smoke, motion sequences, and performance runs need an active display again.

After restoring it, run the final release smoke and matched motion captures, then
repeat uncaptured quick cases. Use the existing isolation switches for grass, trees,
shadow maps, contact shadows, and probes on the same traversal. Separate swapchain
waiting from asset/phase preparation before changing streaming budgets. If GPU
geometry/shading dominates, prioritize invisible vertex work and conservative
current-depth rejection of cloud pixels hidden by opaque geometry; keep the current
quality defaults. Do not run the full acceptance sweep until the quick cases pass.

```sh
cargo run --release --offline -- --smoke --capture
python3 scripts/benchmark.py --suite quick --output captures/perf-final-quick
python3 scripts/benchmark.py --suite quick --case traversal --repeats 1 \
  --profile-gpu --output captures/perf-final-profile
python3 scripts/benchmark.py --suite quick --case traversal --repeats 1 \
  --skip grass --output captures/perf-final-without-grass
python3 scripts/benchmark.py --suite acceptance --output captures/perf-final-acceptance
```

The acceptance suite runs the 64 stationary combinations plus traversal, woodland
travel, clear↔rain transitions, and a day/night cycle three times each. Both whole-run
and weather-phase p95 must pass. It writes provenance, raw CSVs, and JSON results;
profiling/isolation results are never marked as acceptance passes.


## Lighting review groundwork — 2026-10-28 (UTC logs October 29)

The full cinematic lighting plan is **not complete**, and 60 fps is **not achieved**.
Native runs were deferred at the user's request after the diagnostics below.

Implemented groundwork:

- Haze integration now evaluates each column once in compute: 64 segments instead
  of 2,080 repeated segment evaluations per column. Density, grid dimensions,
  integration order, half-float output and composition are retained.
- Weather, haze and display bind groups are cached by resource identity. Haze
  invalidation covers depth, sky, cloud, weather, visibility and irradiance resources.
- Grass rejects conservative full-blade bounds outside the active pass frustum
  before wind/curve deformation. Coverage, density, distance and shadows remain enabled.
- F4 authoring separates saved profiles and transient overrides from evaluated look
  values. Cyclic time keys and continuous weather weights include interrupted blends.
  Capture metadata and benchmark logs preserve profiles; benchmark scripts now
  report premature renderer exits as failed runs instead of missing-file tracebacks.

Automated checks: 35 Rust tests and eight shader-composition tests pass; Clippy
with warnings denied passes. Shader tests cover visible, depth and shadow grass
variants, both haze MSAA paths, and the column integration compute shader.

An intermediate native build completed the 720-frame GPU smoke run, all existing
GPU parity checks and a screenshot. The screenshot was inspected. This run predates
conservative grass rejection and display-binding caching; those later changes still
need native visual/motion validation. No performance claim comes from smoke timing.

All diagnostic cases below used woodland, clear weather, 16:00, native 1080p,
4× MSAA and half-resolution clouds, with 30-second warm-up and 20-second measurement.

| Case | Median | p95 | Evidence |
| --- | ---: | ---: | --- |
| Full renderer, unprofiled | 33.14 ms | 42.89 ms | `captures/lighting-column-full/` |
| Grass hidden (diagnostic only) | 25.11 ms | 34.93 ms | `captures/lighting-column-without-grass/` |
| Haze skipped (diagnostic only) | 33.22 ms | 42.19 ms | `captures/lighting-column-without-haze/` |
| Shadows disabled (diagnostic only) | 25.85 ms | 43.21 ms | `captures/lighting-column-without-shadows/` |
| Full renderer with profiling | 33.84 ms | 49.24 ms | `captures/lighting-column-profile/` |

These are single short samples, not repeated acceptance results. They precede the
last display-binding and grass-culling changes. Profiling reports the new integration
pass near 0.16 ms mean; overlapping Metal render spans must not be summed.
The initial baseline attempt was interrupted by an incompatible in-progress shader
edit; its successor closed before warm-up. Neither is a complete baseline suite.

Remaining gates: final native smoke and F4 interaction checks, matched motion/stills,
then quick benchmarks before the repeated full matrix. Rayleigh-basis transport,
shared particle lighting, background shafts and focal flowers remain unimplemented.
