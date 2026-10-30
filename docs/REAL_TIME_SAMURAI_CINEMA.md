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

## Current categorical audit — 2026-10-28

This table supersedes the implementation column in the historical cloud reading
map below. Source: the linked HTML presentation and its speaker notes; section
numbers use the existing one-based HTML index. Source algorithms and our
adaptations are intentionally distinguished.

| Sections | Category | Current implementation | Remaining work / acceptance |
| --- | --- | --- | --- |
| 1–11 | Art direction | Ethereal look, live F4 authoring and persistent profiles | Author the final style after performance recovery; fixed-exposure and full-look comparisons |
| 12–23 | Diffuse probe topology | Streamed regular grid | Tetrahedral location overrides are deferred; they are lighting volumes, not foliage LOD |
| 24–42 | Sky transfer and bounce | SH visibility and eight one-bounce transfer samples | Compare shaded canopy and cloud transitions; no multi-bounce claim |
| 43–49 | Directionality and deringing | Degree-two irradiance, negative-value clamps | Explicit directionality boost and nonlinear deringing remain absent |
| 50–60 | Leakage, limitations, performance | Outdoor static porous proxies | Interior masks deferred; inspect tile edges and thin occluders |
| 61–81 | Local specular relighting | Shared sky radiance cubemap and angular filtering | Captured local geometry, depth-cube shadows and parallax correction deferred |
| 82–94 | Atmospheric illumination and color | Bevy Earth medium, shared completed sky-view LUT | Fitted Rayleigh basis and shared phase-independent volume illumination remain absent |
| 95–102 | Clouds | Per-view march, mip/erosion filtering, depth-dependent phase | Inspect silver lining, interior contrast and moving cloud-shadow coherence |
| 103–120 | Haze | Terrain-relative froxels, cloud/geometric shadows, prefix integration | Sky-background termination, far aerosol layer and composition order remain outstanding |
| 121–126 | Particles | Rain still uses assigned color | Shared incident lighting and fog-particle scattering compensation remain outstanding |
| 127–147 | Exposure and local contrast | Illumination-driven exposure and bilateral/Gaussian contrast | Preserve material calibration; inspect halos and horizon gradients |
| 148–163 | Display color and white balance | Modified AP1, rational filmic curve, Bradford adaptation | Test hue trajectories and white adaptation independently of atmosphere |
| 164–177 | Low-light perception | Approximate rod/cone model | Retain documented calibration limits; inspect moonlit foliage and bright regions |
| 178–183 | References | Primary research trail retained | Companion grass research supplies vegetation geometry/shading evidence |

The fitted Rayleigh basis is a spectral approximation for atmospheric transport.
It is not the modified AP1 space already used by our display transform. Correct
implementation requires converting both radiance and transmittance operators;
merely substituting three scattering coefficients would be incorrect.

The new column integration computes each haze segment once, retaining the previous
prefix output and full-resolution composition. It does not implement the pending
background/shaft changes. The current quality defaults remain unchanged.

### Delivery gates

1. Establish a valid current baseline and pass quick performance cases at native
   1080p, 4× MSAA, half-resolution clouds and existing foliage coverage.
2. Implement atmosphere/color conversions, then shared cloud/haze/particle light.
3. Author the cinematic profiles and focal plume/flower habitats.
4. Pass matched visual/motion review and the repeated full performance matrix.

Only performance optimizations/infrastructure and authoring groundwork have been changed
so far; this document does not claim completion of the later gates.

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

## Woodland lighting dissection (2026-10)

The cloud milestone above is a historical baseline. The new implementation and
its current validation are documented in [Lighting and Woodland](LIGHTING_AND_WOODLAND.md).
In particular, the analytic environment sky has been replaced, time is no longer
fixed, and local haze now has its own froxel pass.

### Read the illumination equation before copying the probe layout

For a diffuse surface at position `p`, outgoing radiance is approximately

```text
Lo(p,n) = albedo / pi * integral_sphere Lsky(w) V(p,w) max(dot(n,w),0) dw
          + shadowed directional lighting + indirect bounce
```

`Lsky` changes with weather and time. `V` describes geometry and should not change
when exposure or the camera changes. The cosine lobe describes the receiving
surface. Confusing those quantities creates familiar errors: darkening direct
sunlight with ambient occlusion, treating cloudy weather as a blue ambient color,
or making an enclosed forest as bright as an open meadow.

[Slides 24–49](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/23)
separate visibility, bounce, directional detail, and negative-lobe repair. The
engineering consequence is more important than copying their grid dimensions:
keep geometric transfer separate from radiance and make each inspectable.

Our local volume stores nine monochrome SH coefficients per probe. A compute pass
samples the actual cloud-lit sky cubemap in 64 deterministic directions, evaluates
clamped visibility in each direction, and projects their product into nine RGB
coefficients. Cosine convolution scales bands by `1`, `2/3`, and `1/4` when the
Lambertian `1/pi` is included. Shading interpolates eight surrounding probes,
evaluates the receiving normal, and clamps negative irradiance. The back-facing
leaf lobe evaluates the opposite normal. This makes a warm low sky illuminate a
leaf differently from cool overhead sky.

This numerical projection is an original adaptation. It is not Sucker Punch's SH
product implementation, transfer bake, or nonlinear deringing solver. Clamping
negative values is robust but can change energy. At only three height layers,
visibility near a narrow trunk or thin rock edge is intentionally approximate;
directional and contact shadows supply those finer details.

### Bounce is not a minimum ambient brightness

[Slides 25–42](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/24)
show why visibility alone cannot account for indirect illumination. A useful
implementation must decide whether it represents sky visibility, bounced sky,
or bounced directional light. Adding an arbitrary ambient constant hides that
decision and makes night and overcast tuning fragile.

Our lower-hemisphere term is a bounded warm ground response to the current sky,
attenuated by local openness. It gives readable canopy interiors without adding a
second unoccluded ambient light. It does **not** reproduce colored multiple bounces,
sunlit-wall bounce, interiors, or changing geometry. The procedural canopy proxies
are porous ellipsoids with opaque trunk and rock approximations; they do not bake
individual animated leaves. Inspect the visibility view before tuning brightness.

### Shadows and vegetation: distinguish source evidence from adaptation

Patry's deck does not specify this project's cascaded-shadow stabilization or a
complete vegetation shader. Bevy already snaps cascade projections to shadow texels.
Our work therefore concerns caster consistency, overlap, bias, and range rather
than a replacement shadow algorithm. Visual canopy LODs no longer determine the
shadow silhouette: a separate wind-deformed canopy mesh occupies a shadow-only
render layer. Cloud occlusion affects both leaf lobes. Following interactive regression feedback,
thin foliage retains its previous geometric transmission behavior rather than adding
unstable back-lobe shadow-map reception.

[Wohllaib's grass presentation](https://archive.thedatadungeon.com/ghost_of_tsushima_2020/documents/gdc_2021/gdc_2021_procedural_grass_in_got.pdf)
is the vegetation-specific companion: read slides 24–30 for curve geometry and
33–37 for shading normals and filtering. In our adaptation, curve derivatives
orient the blade, rounded normals soften its cross-section, and root occlusion
reduces indirect light rather than tinting every illumination term. Camera-facing
width compensation is shared by visible and depth geometry. An initial attempt
to exclude it from prepasses caused a contact-shadow coverage mismatch and was
reverted. A directional-shadow specialization fades grass casters without changing
camera-depth coverage.

### Atmosphere: shared inputs are necessary, not sufficient

[Slides 82–94](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/81)
connect sky and atmospheric illumination. Sharing a sun direction alone does not
achieve this: visible sky, environment lighting, cloud ambient light, and haze
must consume consistent radiance. Otherwise a cloud can appear dark while the
world remains lit by an unrelated clear sky.

The weather compute pass reads Bevy's completed sky-view LUT, projects it into
world directions, adds our volumetric clouds, and builds the environment maps.
The sky-view mapping is adapted from Bevy 0.19.1; it assumes this scene's Earth
surface tangent frame. It has a deliberate one-frame atmosphere latency because
Bevy updates the LUT during camera rendering. SH relighting follows the cloud
compute dispatch; opaque materials and haze then read the resulting maps and
probe coefficients. This ordering avoids partially written environment textures.
The cubemap filter remains a small angular approximation, not a full GGX filter.

### Haze integration and what density antialiasing actually solves

For a homogeneous segment of length `ds`, extinction `sigma`, and source radiance
`S`, the front-to-back integration is

```text
Tsegment = exp(-sigma * ds)
L += Taccumulated * (1 - Tsegment) * S
Taccumulated *= Tsegment
```

Scattering color and extinction must remain separate. Multiplying fog color by
opacity twice produces dark fog; using transmittance as opacity reverses blending.
A shadow changes incident lighting, not the amount of matter in the air. Directional
scattering depends on the angle between view ray and incoming light; it must not
be replaced by a camera-independent bright-fog color.

[Slides 103–120](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/102)
address a different aliasing source from cloud-noise filtering: coarse frustum
cells integrating a rapidly varying density. Their analytic density treatment
requires an integrable density model. It cannot be transplanted unchanged onto
arbitrary noisy cloud density. Our implementation uses exponential terrain-relative
height falloff, a logarithmic depth grid, and per-pixel segment lengths. It stores
incident lighting and density separately, avoiding interpolation of already
composited opacity. The atlas uses filtered XY sampling and explicit depth slices.
It does not claim the presentation's tricubic reconstruction or temporal filtering.

The shadowed source combines cascade visibility, cloud transmittance, a forward HG
phase function (`g = 0.55`), and locally occluded sky contribution. Depth terminates
the integral at the visible surface. Existing distance fog and the previous fog
volume are removed from this path; Bevy's planetary aerial scattering remains.
The local atmosphere is denser near terrain and weather controls its extinction.

### Exposure, color, and night: separate artistic choices

[Slides 127–177](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html#/126)
should be read as three distinct systems: exposure/contrast, color reproduction,
and low-light perception. A blue night filter does not reproduce rod/cone response;
changing exposure cannot repair missing indirect lighting; local contrast can hide
an underlying light leak. Their material-independent exposure principle motivates
our smooth illumination-driven exposure, while ACES remains the display transform.
We do not implement their bilateral local tonemapper, custom primaries, Bradford
white-balance controls, or Purkinje model in this milestone.

Our full moon is an art-direction choice, not an astronomical calendar. One
shadowed celestial light switches direction at the horizon, where its direct
contribution smoothly reaches zero. This saves an atlas but cannot depict a sun
and moon both contributing direct light above the horizon. The 24-minute cycle
is a presentation default; deterministic captures hold it unless requested.

### What the remaining deck implies for future work

Relit local reflection probes (61–81) require captured scene geometry, not just a
sky cubemap. Shared particle illumination (121–126) requires sampling the same
incident-light field rather than tinting sprites to match a screenshot. Interior
classification and probe leakage mitigation require authored or generated spatial
semantics. These are useful next architectural boundaries; none follows merely
from increasing tree density or adding flowers.


## Ethereal look and streamed transfer

This revision supersedes historical statements above that local contrast, artistic
white balance, and local probes are unimplemented. The baseline look retains the
previous renderer for comparisons. The ethereal look adds original adaptations of
Patry's diffuse-lighting and display-mapping principles; it does not reconstruct
Sucker Punch's proprietary renderer.

### Streamed diffuse transport

Terrain generation now includes static probe baking for the ethereal look, sharing
the existing eight-task and two-upload-per-frame limits. Each 64 m tile contains
9×9×3 probes at 8 m spacing and terrain-relative heights 1.5, 10, and 30 m. Border
positions and sampling directions are identical. A fixed pool of 128 GPU slots and
a 32×32 world directory bounds allocation and makes fragment lookups constant-time.
Cancelled terrain jobs cannot publish obsolete probe data. Removed slots are
invalidated before reuse; capture readiness tracks the uploaded generation and
first queued relight.

Each probe stores nine monochrome sky-visibility coefficients and eight static
transfer samples. Samples contain a receiving position, normal, reflectance,
transport weight, sky openness, and six-axis directional visibility. CPU tracing
uses terrain and static porous canopy/trunk/rock proxies out to 128 m. The proxy
set includes neighboring geometry independent of terrain residency or visual LOD.
Grass and moving leaves are intentionally absent from the transport bake.

GPU relighting integrates the shared sky and adds one-bounce diffuse sky and
sun/moon contributions, with runtime cloud attenuation. The six-axis visibility
interpolation and eight transfer directions are coarse approximations: narrow
occluders and indirect shadows cannot match ray tracing. This is neither a full
light-transfer matrix nor multi-bounce GI. Terrain reflectance follows the actual
procedural palette; canopy and bark use representative diffuse reflectances.
Exposure never enters transport, and zero illumination yields zero bounced light.
The old constant warm ground term is absent in streamed probes.

Tiles fade in over 0.5 simulation seconds and taper toward the open environment
within 16 m of unavailable neighbors. Distant surfaces retain environment lighting.
Static geometry supplies bounce visibility while the existing directional shadow
path preserves animated foliage detail. Local specular reflections are deferred.

### HDR contrast and color

The HDR pass runs after bloom and before display mapping/UI. A 128×64×16 bilateral
grid stores weighted log luminance over a clamped −12 to +8 stop domain. Spatial
Gaussian filtering is blended 40/60 with a wide 64×32 Gaussian image, reconstructed
with bicubic B-spline weights. These choices adapt Patry's documented ringing
mitigation. The operator compresses broad contrast while keeping detail strength
at unity. It has no temporal image history and therefore no reprojection trails.

Bradford chromatic adaptation maps neutral white to the desired linear RGB white.
Highlight mapping uses AP1 primaries with red x=0.75, normalized to D65 for our scene
space, and a fitted rational filmic curve. This curve/white normalization is our
choice, not a claim about the game's exact output transform. Out-of-gamut colors
compress toward neutral. Bevy's ACES pass is disabled only in ethereal mode, avoiding
a second display transform; framebuffer encoding still supplies the final sRGB
conversion. Scene rendering already applies exposure, so this pass does not apply
it again.

Night adaptation uses the presentation's cone gain and opponent-space rod-delta
structure. Hunt-Pointer-Estevez cones and an approximate RGB rod response replace
the talk's spectral fit. A bounded luminance envelope and an artistic strength
scale make the contribution fade out in bright regions. This is an explicitly
approximate low-light model, not the published model's measured spectral calibration.
Its receptor input is reconstructed from scene-linear color before local contrast,
so fixed exposure does not redefine whether a surface is in low light.

LookSettings controls compensation, broad/detail contrast, destination white,
bloom, haze height/density/phase, diffuse bounce strength, and night response.
Continuous functions of solar elevation and weather avoid preset jumps at dawn,
dusk, and midnight. `--exposure-ev100` bypasses adaptation for controlled comparisons.

### Allocation and acceptance

The fixed transfer buffer uses approximately 20.9 MiB and diffuse SH approximately
4.3 MiB; the seven-pass local-contrast path allocates approximately 3 MiB of
RGBA16F intermediates. These are allocation estimates, not measured GPU residency.
Geometry and probe publication share an upload budget, but publishing a changed
transfer generation currently updates the whole fixed buffer. Benchmark streaming
stalls independently from settled rendering before increasing probe density.

Acceptance targets are luminous highlights, soft atmospheric depth, readable
shaded materials, and distinct nighttime lighting. Keep comparisons deterministic
and compare the complete look separately from fixed-exposure lighting comparisons.

The contrast grid was reduced from 256×128×16 after GPU measurements exposed its
cost. The filter radius scales with resolution, retaining the same screen-space
footprint. Detail remains full resolution.

The four-fetch hardware-bilinear formulation of bicubic B-spline reconstruction
replaces sixteen full-resolution texture fetches without changing its kernel.
Across the historical 80-case matrix (including the now-removed thunderstorm preset), the reduced grid plus reconstruction optimization
measured 66.24 dB average PSNR against the larger-grid version (minimum 61.51 dB).
This measures agreement between implementations, not artistic quality.


## Performance implementation follow-up (2026-10-27; UTC logs October 28)

The default still uses native 1080p, 4× MSAA, half-resolution clouds, the existing
foliage budgets, shadow ranges, and ethereal display transform. The changes below
supersede the whole-buffer publication description above.

- Static transport stays in a persistent GPU buffer. Publications coalesce changed
  header/tile ranges; later queued writes replace overlapping older ranges. A normal
  two-tile publication writes at most 360,592 bytes instead of 21,915,664 bytes.
  GPU readiness follows the uploaded generation, then its queued relight. The
  directory's X channel remains spatial lookup; its otherwise unused Y channel
  holds a compact resident-slot list, with the count in header word zero's Y.
- Probe lookup coordinates and boundary fades are shared across material lobes;
  coefficient reads are explicit. Per-probe clamping and the existing lighting
  equations remain intact. Relighting shares directional sky samples within each
  workgroup and dispatches resident slots. Bindings are rebuilt when resources change.
- A 32×32×6 RGBA16F radiance cubemap is raymarched once each frame. Existing rough
  specular and diffuse filters sample that shared field rather than independently
  raymarching their rays. This adds 48 KiB. It introduces spatial interpolation of
  environment radiance, not temporal history; weather, camera, and celestial inputs
  still update every frame. The visible cloud pass retains its original density,
  resolution, and scattering model.
- Haze stores an inclusive prefix integral in an additional 4 MiB froxel atlas.
  Full-resolution composition samples the prefix and evaluates only the final
  scene-depth-clipped segment. Filtering after integration is an approximation to
  the prior per-pixel integration of filtered cells; compare silhouettes and shafts
  in motion as well as still images.
- CPU baking reuses deterministic tree placements, rejects terrain-blocked rays
  early, and conservatively rejects proxy spheres before exact ellipsoid tests.
  Remaining intersections retain their original order and arithmetic.
- Fully faded/zero-height grass blades exit before wind and shape calculations.
  Grass shadow membership changes only when crossing the existing distance boundary.

The benchmark now uses wall-clock samples, a pipeline/residency fence, continuous
updates independent of focus, raw CSVs, and per-phase/hitch statistics. Startup is
reported separately. Optional pass-boundary timestamps work on the tested Metal
adapter; those GPU spans can overlap and cannot be summed. CPU preparation includes
possible swapchain waits and must not be equated with CPU computation alone.
See VALIDATION.md for measured progress and remaining acceptance work.
