# Real-Time Samurai Cinema: research and cloud adaptation

Research dates: 2026-10-26–27. Jasmin Patry, Sucker Punch Productions, SIGGRAPH 2021.
Primary source: [HTML presentation and embedded speaker notes](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html).
[PDF](https://advances.realtimerendering.com/s2021/jpatry_advances2021.pdf).

This document covers the complete presentation's technical topics, including bonus
material, and records an original adaptation for Autumn. Slide numbers below are
one-based HTML section numbers (183 sections, including progressive visual examples
and closing material); PDF pagination may differ. HTML links use zero-based slide
indices. The HTML and its speaker notes were downloaded and read; the large PDF
was not needed. Static cloud imagery was inspected directly. Animated examples
are described only to the extent supported by the notes, not claimed as independently
reviewed video. This is not source-code access or a reconstruction of proprietary assets.

## Reading map and implications for this renderer

The talk's architecture connects sky illumination, world lighting, atmospheric
volumes, and display mapping. Improving cloud noise alone cannot reproduce that
whole result. The following is a compact research index; follow each section's
slides for derivations, diagrams, numerical constants, and original examples.

| Slides | Topic and evidence | Implication for Autumn |
| --- | --- | --- |
| [1–11](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/8) | Cinematic art direction with physically based materials and artist-adjustable lighting. | Keep exposure fixed during cloud comparisons; otherwise brightness changes can hide shape defects. |
| [12–60](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/23) | Runtime diffuse probe relighting from baked visibility, approximate bounce, directionality, deringing, and interior masks. | Our sky cubemap has no local visibility transfer; outdoor cloud illumination remains an approximation. |
| [61–81](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/62) | Relit reflection probes, depth-based shadowing, horizon occlusion, and roughness/parallax compensation. | Our low-resolution sky environment maps cannot reproduce reflected local geometry. |
| [82–94](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/82) | Shared atmosphere LUTs, multiple scattering, and a fitted Rayleigh color space. | Bevy's displayed atmosphere and our analytic environment sky are still separate approximations. |
| [95–102](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/94) | Cached clouds, density antialiasing, and depth-dependent scattering. | Adopt the scattering idea; adapt filtering to our per-view compute pass. |
| [103–120](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/102) | Volumetric haze, analytic density integration, filtering, and performance. | Preserve existing fog; don't incorrectly apply analytic haze integration to arbitrary noisy cloud density. |
| [121–126](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/120) | Particle lighting shares haze illumination with opacity-dependent scattering compensation. | Rain/fog lighting would benefit from a shared incident-light volume in a future revision. |
| [127–147](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/127) | Exposure calibration and local contrast control, including ringing mitigation. | Don't use global exposure changes to compensate for weak cloud shading. |
| [148–163](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/147) | Tonemapping color space and artistic white balance. | Bright cloud highlights depend on the output transform as well as scattering. |
| [164–177](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/163) | Rod/cone response and Purkinje shift. | Relevant to future night rendering; excluded from fixed-afternoon cloud work. |
| 178–183 | Credits, bibliography, closing. | Follow primary references rather than attributing their full algorithms to this talk. |

### Indirect lighting: what the research resolves

Diffuse lighting separates baked geometric visibility from changing illumination.
The world grid is supplemented by streamed tetrahedral probes in detailed locations.
The notes explain why a full light-transfer matrix was rejected: storage and bake
cost. Bounced-sky and directional-bounce approximations trade accuracy for tractable
updates. Directionality restoration and deringing solve different problems: losing
spatial detail versus negative irradiance. Interior/exterior classification is an
authored mitigation for thin-wall light leakage, not general visibility tracing.
The limitations slide explicitly excludes indirect local lights and treats baked
geometry as static. These choices matter when judging applicability to our fully
procedural, streamed landscape: copying probe counts would not provide the missing
bake pipeline.

Specular relighting retains surface information in cubemaps and updates a probe
at a time. Depth in those captures provides inexpensive, imperfect occlusion.
Horizon occlusion addresses normal-map reflections crossing the underlying surface;
parallax compensation changes the sampled roughness when probe and eye distances
differ. They are separate corrections, neither a substitute for tracing reflections.
The bonus performance slides describe PS4 workloads; they are not performance
predictions for Bevy/Metal. Autumn currently samples a sky-only environment and
uses approximate angular filtering rather than full GGX convolution.

### Atmosphere, haze, and particles

Atmospheric LUTs distinguish phase-independent lighting from directional phase
functions. The notes specifically explain the additional irradiance tables as a
precision fix for lighting volumes, especially near the horizon. The custom Rayleigh
color space is a fit against spectral results, not a generic saturation adjustment.

The haze derivation separates slowly varying incident illumination from analytically
integrable opacity. Dividing accumulated radiance by opacity makes the stored signal
smoother; opacity is restored per pixel. That assumption is useful for smooth height
fog but does not make a noisy cloud field analytically integrable. Separate temporal
buffers for shadow/ambient fractions and local lighting also avoid banding and help
disocclusion. Tricubic filtering addresses remaining spatial sampling artifacts.
Particles sample related lighting and add approximate multiple scattering to keep
opaque front-lit fog readable. Implementing these systems would require a separate
render-graph and lighting project; this cloud change does not claim them.

### Exposure and tonemapping

Exposure calibration is tied to plausible material reflectance. The presentation
explains an albedo/exposure feedback problem and a preference for illuminance-driven
exposure with bright-highlight handling. Local tonemapping preserves fine detail
while compressing broad contrast, but bilateral filtering alone causes ringing in
smooth gradients such as clouds. A wide Gaussian contribution reduces that artifact.

Color-space selection changes highlight hue trajectories. Artistic white balance
is expressed as a desired destination for white and folded into a color transform.
The night model derives a rod contribution through LMSR and opponent-color spaces;
it is more specific than simply tinting a dark scene blue. None of these operations
are introduced here. Cloud comparisons must use the same existing exposure and
output transform on both sides.

## Cloud techniques: verified source versus adaptation

### Source: representation and filtering

Slides 84 and 95 describe three 768-square paraboloid textures: two scroll/blend
while the third is rendered over 60 frames. Channels encode Mie contribution,
Rayleigh contribution, and transmittance, with atmospheric irradiance applied later.
This is a hemisphere cache, not a half-resolution screen image or ordinary TAA.

The density antialiasing uses radial and angular position derivatives in polar
coordinates and reduces density at large footprints. The notes confirm use of the
maximum derivative, but do not provide complete shader code or thresholds. We do
not invent those missing constants. Our mip selection and erosion attenuation are
an analogous sampling treatment, not the same derivative formula.

### Source: scattering

Slide 98 and its notes use the product of sunlight transmittance and current
march-segment transmittance to estimate whether a sample is thin or deep. The
Henyey–Greenstein asymmetry shifts from about −0.15 in the dense limit to 0.85
in the thin limit. Backscattering is boosted by approximately 2.16 based on a
multiple-scattering experiment at albedo 0.9. This is an approximation, not a
full multiple-scattering solve. The notes explicitly distinguish it from the
powder heuristic in the earlier cloud reference.

Our interpretation uses:

```text
segmentT = exp(-density * stepLength)
u = clamp(sunT * segmentT, 0, 1)
g = mix(-0.15, 0.85, u)
phase = HG(dot(viewRay, sunDirection), g) * mix(2.16, 1, u)
HG(mu,g) = (1-g*g) / (4*pi*(1+g*g-2*g*mu)^(3/2))
```

The view ray points from camera into the scene; looking toward the sun gives
positive `mu`. The interpolation of the brightness multiplier is our explicit
implementation choice. Thin backlit edges brighten while denser regions respond
more broadly. Ambient fill and shadow integration still determine body brightness.

The [backlit example](https://advances.realtimerendering.com/s2021/jpatry_advances2021/advances2021/2f7db1f25e38c2d69a2f02db39ee2e41.jpg)
shows broad rounded lobes, subdued blue-gray interiors, a bright upper rim, and
small-scale edge breakup. It does not suggest uniformly white noise or a solid
overcast sheet. These are the visual acceptance targets, not redistributed assets.

### Supporting shape research

Patry cites Schneider 2015 and Hillaire 2016 rather than specifying a complete
cloud-density generator. Schneider's [primary presentation](https://advances.realtimerendering.com/s2015/The%20Real-time%20Volumetric%20Cloudscapes%20of%20Horizon%20-%20Zero%20Dawn%20-%20ARTR.pdf)
(slides 31 and 48) separates broad Perlin/Worley forms, higher-frequency erosion,
height profiles, and coverage. See also [Guerrilla's publication page](https://www.guerrilla-games.com/read/the-real-time-volumetric-cloudscapes-of-horizon-zero-dawn).
This supports the modeling strategy, not a claim that Ghost uses our exact noise.
Hillaire's [2016 course](https://blog.selfshadow.com/publications/s2016-shading-course/)
is a further primary reference for atmospheric/cloud integration; no unreviewed
implementation details from it are assumed here.

## Autumn implementation contract

| Concern | Previous renderer | This adaptation |
| --- | --- | --- |
| Shape | Three scales of interpolated random voxels | Periodic gradient noise, cellular billows, separate erosion and height shaping |
| Scale | Implicit texture coordinates | World-unit periods for coverage, body, and detail |
| Filtering | Base-level linear sampling only | Full averaged 3D mip chain; explicit compute-shader footprints |
| Lighting | Power-based bright-edge term | Normalized depth-dependent HG with bounded multiple-scattering compensation |
| Light integration | Fixed-distance six-sample shadow ray | Six quadratically spaced samples spanning the layer |
| View intersection | Upward rays only | Finite slab interval for below/inside/above-layer origins |
| Coherence | Shared density and wind | Retained for view, shadows, and sky environment lighting |
| Architecture | Per-view half/quarter resolution | Retained; no history cache or temporal accumulation |

`src/cloud_noise.rs` generates a 64³ RGBA8 texture once at startup, with seven mip
levels (1,198,372 bytes total). Red stores two gradient-noise octaves; the remaining
channels store inverted cellular distances at increasing frequencies. All lattice
hashing wraps before evaluation, including negative coordinates. Texels sample
voxel centers; 2×2×2 box averages produce each next mip. This is original procedural
data, requiring no downloaded assets.

`weather_common.wgsl` combines coverage (16 km period), body (3.2 km period), and
erosion (1.2 km period). Within each period, noise contains multiple cells; these
numbers are not individual cloud diameters. A subtractive top profile rounds lobes,
while the base fades smoothly. Existing weather cover/density and integrated wind
displacement remain continuous through transitions. These scales and coefficients
are art-direction choices, not values measured from Ghost.

Density uses a smooth threshold ramp; a separate overcast term closes coverage
only toward wet weather. The view march uses 64 samples and the environment approximation 24; sunlight uses
six nonuniform samples. Explicit world-space footprints choose mip levels and
attenuate unresolved erosion. Fixed per-pixel interleaved-gradient offsets break up slab banding; a 3×3 tent
filter reconstructs premultiplied color and transmittance together. There is no
frame-random jitter or temporal history. Residual spatial noise can remain at
low sampling rates. RGB remains premultiplied radiance and
alpha remains transmittance until final compositing. The cloud layer stays at
420–1070 m with an 18 km integration limit. Horizon fading is distance-based in the
march, and the existing ground-level haze overlay fades out before entering clouds.

## Limits and follow-up

The slab is not planetary geometry; density filtering after thresholding is only
approximate, and changing sample counts can change the segment-dependent lighting.
The low-resolution sky environment is not identical to the displayed Bevy sky.
Clouds remain a far-depth composite, so flying among clouds does not provide true
volumetric occlusion of intervening opaque objects. Fog and rainfall are unchanged.
The full cache, shared atmospheric LUTs, local light transfer, and custom tonemapping
are documented future work. See [validation](VALIDATION.md) for actual captures,
benchmark evidence, and checks that remain manual or platform-specific.

A one-time compute dispatch tests 40 cases against the production WGSL: eight
known layer intervals and 32 density/transmittance/phase probes covering different
heights, weather strengths, footprints, and angles. Readback validates finite
values and bounds. Both smoke completion and the capture warm-up fence require
these checks, alongside the existing wind/terrain parity check. CPU tests cover
periodicity in all axes and mip averaging.
