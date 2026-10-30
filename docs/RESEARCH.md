# Rendering references and decisions

Research performed on 2026-10-26. These references inform an original environment, rather than a reconstruction of Ghost of Tsushima's assets or complete proprietary renderer.

## Bevy

- [Bevy 0.19 release](https://bevy.org/news/bevy-0-19/): current baseline researched; the implementation pins locally available 0.19.1. Rendering, contact shadows, and material API details were also checked against the actual cached crate source.
- [Extended material](https://bevy.org/examples/shaders/extended-material/): retaining Bevy's PBR lighting while supplying custom deformation.
- [Storage buffers](https://bevy.org/examples/shaders/storage-buffer/): shared wind and compact per-blade data.
- [Custom instancing](https://bevy.org/examples/shaders/custom-shader-instancing/): low-level alternative. This implementation instead reuses batched geometry templates and material-bound blade buffers, preserving Bevy's standard depth and shadow integration.
- [Atmosphere](https://bevy.org/examples/3d-rendering/atmosphere/): atmospheric sky and environment lighting.
- [wgpu backends](https://docs.rs/wgpu/latest/wgpu/struct.Backends.html): Metal, Vulkan, and DX12 platform paths.

## Ghost of Tsushima

- Matt Vainio, [How stunning visual effects bring Ghost of Tsushima to life](https://blog.playstation.com/2021/01/12/how-stunning-visual-effects-bring-ghost-of-tsushima-to-life/). Shared wind inputs coordinate foliage and particles. Broad gust patterns carry motion across the landscape, while finer detail adds variation. Separate response scales suit trunks, branches, and leaves. Our wind is an inexpensive analytic field; it does not reproduce the complete original simulation.
- Joanna Wang, [Crafting the world of Tsushima](https://blog.playstation.com/2020/07/09/crafting-the-world-of-tsushima/). Restricted foliage variety, reduced texture noise, deliberate color, and translucency support clear visual identity. Our palette uses green/straw meadow patches and clustered amber/red trees.
- Eric Wohllaib, [Procedural Grass in Ghost of Tsushima](https://gdcvault.com/play/1027214/) and [official GDC video](https://www.youtube.com/watch?v=Ibe1JBF5i5Y). Dense fields require procedural placement, animation, and controlled memory/performance budgets. The public session description was accessible; the large slide PDF could not be fetched by the research browser.
- Jasmin Patry, [Real-Time Samurai Cinema](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html), SIGGRAPH 2021. Physically based lighting combined with artistic control, atmosphere, and tonemapping. The accessible HTML presentation was used when the PDF exceeded the browser's size limit.
- Bill Rockenbeck, [Blowing from the West](https://media.gdcvault.com/GDC%2B2021/Rockenbeck-Bill-Blowing%2Bfrom%2Bthe%2BWest.pdf). Identified as a relevant primary reference, but access returned 403. No implementation detail is attributed to unseen slides.

## Supporting geometry reference

[AMD GPUOpen: Procedural grass rendering](https://gpuopen.com/learn/mesh_shaders/mesh_shaders-procedural_grass_rendering/) explains Bézier blade construction and patches. This project's quadratic blade curves are evaluated in ordinary vertex shaders; AMD's mesh-shader backend is not required.

## Deliberate initial tradeoffs

- Finite 2 × 2 km world, resident coarse terrain and streamed nearby detail; no floating origin is needed at this extent.
- Analytic, world-anchored gust field with a CPU equivalent, rather than a numerical fluid grid.
- GPU fixed-step leaf integration, using the same terrain equation for settling.
- Two geometric canopy LODs crossfade into crossed impostors baked at startup from the original procedural meshes. View-dependent impostor atlases could improve distant silhouettes further.
- Fixed late-afternoon lighting and forward MSAA; no TAA motion-vector approximation for animated foliage.
- GPU blade data, reusable templates, and ordinary Bevy draws rather than an indirect GPU-culling pipeline. Frustum culling works at conservative patch bounds.

## Foliage revision: evidence and implementation

The original release was captured on the M3 Pro with Metal outside the restricted
sandbox. GPU parity and the 720-frame smoke run passed. The image showed exposed
ground between individual foreground blades and rapidly thinning middle-distance
coverage. A still image cannot establish animation quality.

The 55-page [Eric Wohllaib slide deck](https://archive.thedatadungeon.com/ghost_of_tsushima_2020/documents/gdc_2021/gdc_2021_procedural_grass_in_got.pdf)
was downloaded and its text extracted with macOS PDFKit after the browser rejected
its size. Slides 11–14 describe placement, culling, clump facing/color, and blade
parameters. Slides 24–30 show geometry LOD and cubic Bézier construction with
derivative-based normals. Slides 33–37 cover rounded normals, glancing-angle
adjustment, and clump-normal specular filtering. Some slides contain placeholders
for animated examples; extracted text alone does not establish their precise
implementation. GDC Vault redirected to maintenance and the separate wind slide
deck returned HTTP 403.

[Vainio's primary-source article](https://blog.playstation.com/2021/01/12/how-stunning-visual-effects-bring-ghost-of-tsushima-to-life/)
explicitly describes a broad scrolling gust noise shared with trees, a second
detail layer for grass, independently controlled trunk/branch joints, and leaf
surface noise. It also distinguishes procedural grass from modeled pampas assets.
Those are the strongest directly accessible references for coherent motion.

[AMD's procedural grass article](https://gpuopen.com/learn/mesh_shaders/mesh_shaders-procedural_grass_rendering/)
provides supporting geometry/coverage techniques, including fractional density
and geometry compensation. It is not evidence that Tsushima uses AMD's backend.

The intended adaptation retains ordinary Bevy vertex shaders, patch streaming,
and forward PBR. The goal is cinematic, coherent wind and denser coverage; it is
not a reproduction of Sucker Punch's proprietary renderer. Paired deterministic
captures, rather than a successful build alone, are the visual acceptance evidence.


## Weather and lighting revision

The five weather presets are our adaptation, not a verified list of Sucker Punch's
internal presets. The approved scope holds afternoon sun angle fixed, cycles every
120 seconds, and blends for five seconds. Snow and day/night progression are excluded.

### Visual reference index

| Reference | Review target |
| --- | --- |
| [Backlit clouds, SIGGRAPH presentation](https://advances.realtimerendering.com/s2021/jpatry_advances2021/advances2021/2f7db1f25e38c2d69a2f02db39ee2e41.jpg) | Bright edges, dark cloud interiors, substantial silhouettes |
| [Haze example, SIGGRAPH presentation](https://advances.realtimerendering.com/s2021/jpatry_advances2021/advances2021/9444bdf72d78952c2248c6ff3b9b3e73.png) | Foreground readability and separation of distant layers |
| [Official landscape screenshot](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2215430/ss_d60e16422fc1605181e0fedee3e2cfc1e02c750e.1920x1080.jpg) | Warm foliage against cool distance |
| [Rob Simpson: location lighting](https://robsimpson.artstation.com/projects/L34VkR) | Local contrast and composition; credits separate time-of-day/weather work |
| [Gaby Soto: location lighting](https://gabysoto.artstation.com/projects/ELvYKN) | Location-specific lighting; distinct lighting sets in caves |
| [Storm screenshot, Game Informer](https://gameinformer.com/sites/default/files/styles/content_header_l/public/2020/07/16/4d11d34d/ghost-of-tsushima-new-3-copy.jpg.webp) | Pale vegetation beneath dark clouds and lightning |

These links are reference imagery, not assets redistributed with the renderer.

Patry's [presentation](https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html)
describes runtime indirect illumination from sky and local light-transfer data,
HDR artistic lighting controls, raymarched clouds, and height-dependent volumetric
haze. It presents forward/backscattering for cloud edges and interior shading,
and a cached paraboloid cloud representation. Our half-resolution per-view cloud
pass and low-resolution cubemaps are different implementations of those visual goals.
The large PDF exceeded the browser fetch limit; the HTML deck and its linked images
were available.

Wang's [environment article](https://blog.playstation.com/2020/07/09/crafting-the-world-of-tsushima/)
describes distant storms and cloud cover preceding rain, and emphasizes color,
translucency, and moving nature. Vainio's [VFX article](https://blog.playstation.com/2021/01/12/how-stunning-visual-effects-bring-ghost-of-tsushima-to-life/)
describes sharing wind, terrain, and wetness data across effects. These support
coordinated weather parameters rather than independently animated effects.

### Implementation choices

- A single evaluated weather state drives clouds, sunlight, fog, rain and wetness.
  Linear-light color blending and smoothstep parameter transitions preserve continuity.
- Cloud coverage/density morph within one persistent noise field. Integrated wind
  displacement preserves gust phase while speed changes; CPU/GPU parity includes
  nonzero phase corrections.
- Dynamic 32-pixel specular cubemaps and 8-pixel diffuse cubemaps sample the cloud
  field. Specular mip filtering is a small angular sampling approximation, not
  a full GGX convolution. Clear-sky ambient radiance is an analytic approximation
  to the displayed Bevy atmosphere.
- A 128-pixel cloud transmittance map covers the whole scene. Terrain and vegetation
  multiply only directional direct/transmitted light by this map; ambient remains
  available beneath clouds. The project-local weather lighting module is derived
  from Bevy 0.19.1's MIT/Apache-2.0 PBR shader; retain its attribution and re-review
  it when upgrading Bevy.
- Low mist uses Bevy fog volumes with a density texture; broad distance haze remains.
  Rain uses stable analytic GPU particle identities and terrain height sampling,
  without an entity per raindrop. Wetness modifies existing PBR material parameters.
- Initial preset values are art-direction parameters, not measured Tsushima values.
  Existing dense foliage already exceeded the 60-fps target before weather; report
  uncaptured weather benchmarks separately from screenshot timings.

Clouds composite as a far-depth transparent quad, sorted ahead of rain. This keeps
Bevy atmosphere rendering first and uses MSAA depth testing at landscape silhouettes,
while the expensive volume integration runs at half/quarter resolution. Broad haze
is included at the cloud/atmosphere horizon to avoid a dark band as sunlight dims.
Fog density textures drift with the integrated wind displacement.

## Cloud shape and scattering revision

The complete [Real-Time Samurai Cinema research and adaptation](REAL_TIME_SAMURAI_CINEMA.md)
now includes the HTML presentation’s embedded speaker notes, bonus topics,
slide references, and an explicit source-versus-adaptation comparison. It supersedes
the earlier brief cloud summary without changing the historical weather validation.
Our renderer now combines periodic gradient/cellular noise, filtered erosion,
and depth-dependent Henyey–Greenstein scattering. The per-view compute pass remains;
the presentation’s scrolling paraboloid cache and atmosphere LUT architecture are
not implemented. See [validation](VALIDATION.md) for measured results.

## Sky-driven woodland lighting

See [lighting, woodland controls, reference analysis, and the vegetation roadmap](LIGHTING_AND_WOODLAND.md) and the expanded Patry slide dissection.
