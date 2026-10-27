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
