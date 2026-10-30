# Architecture

Autumn is a Bevy application backed by the `autumn_engine` workspace library. The engine is a landscape-game foundation, not yet a general world engine. Both crates use the same pinned Bevy/wgpu dependencies.

## Dependency and ownership boundaries

```mermaid
flowchart TD
    App[Application: CLI and composition] --> Game[Explorer and scene]
    App --> UI[HUD]
    App --> Tools[Capture, benchmark, authoring]
    Game --> Engine[autumn_engine public contracts]
    UI --> Engine
    Tools --> Engine
    Engine --> Environment[Environment state]
    Engine --> World[World generation and streaming]
    Engine --> Render[Rendering and GPU simulation]
    Render --> Diagnostics[Readiness and profiling]
```

| Owner | Responsibilities | Extension point |
| --- | --- | --- |
| Application `app` | CLI, window, asset root, plugin composition, automation timing bridge | Translate user options into engine resources |
| Application `game` | Explorer movement, bookmarks, scene camera and sun | Replace with game camera/player systems later |
| Application `ui` | Existing title and controls HUD | Add game navigation after lifecycle/input policy exists |
| Application `devtools` | Capture, benchmarks, debug shortcuts, lighting panel | Read engine diagnostics; write documented settings |
| Engine `runtime` | Host resources and scheduling contracts | `PrimaryView`, `RuntimeSettings`, `DeterministicStep` |
| Engine `environment` | Wind/weather, celestial lighting, look evaluation and profile data | Settings and state resources |
| Engine `world` | Procedural terrain/vegetation, streaming, probe baking | Terrain sampling, streaming statistics/quality |
| Engine `render` | GPU buffers, materials, clouds, haze, look, particles, probe upload | `LandscapeRenderPlugin`; internals stay crate-private |
| Engine `diagnostics` | Parity, live readiness and optional profiling | Read-only `ParityStatus` and `RenderStatus` |

The engine must never import application code, inspect process arguments, or assign keyboard shortcuts. Bevy ECS resources are the boundary; do not add a parallel service container. Private root aliases are internal conveniences, not public compatibility APIs.

## Composition and scheduling

Add `AutumnEnginePlugin` after Bevy `DefaultPlugins`. It composes runtime, diagnostics, environment, rendering, and world plugins. Insert host configuration first; engine defaults do not overwrite supplied resources. The host supplies one camera marked `PrimaryView`, one directional sun/moon light, and atmospheric resources in `StartupSet::Scene`.

Startup ordering: wind resources → host scene → weather GPU resources → sun tagging → vegetation assets → world → rain → leaves. Sets are chained so deferred entity/resource commands are visible to the next dependent stage.

Update ordering: input → automation → capture → timing bridge → weather input → weather → lighting input → lighting → wind → render upload → emitters → streaming → diagnostic isolation → overlays. Lighting-panel edits occur before lighting evaluation. Preserve this ordering until a separately validated scheduling change is proposed. Render extraction, compute, camera driver, post-processing, and timestamp resolve retain their existing explicit dependencies.

`RuntimePlugin` can be used independently in headless fixtures. Full render plugins require Bevy render resources; a headless streaming test initializes the needed asset types and registers actual generation systems without GPU execution.

## Timing and diagnostics

Normal stepping caps simulation delta at 0.1 seconds. `DeterministicStep` supplies capture delta, including zero while PNG readback is outstanding. The host updates it after capture and before environment evaluation.

The clocks intentionally differ:

- Wind pauses with the environment pause toggle but continues during benchmark warm-up.
- Weather and celestial progression hold during benchmark warm-up. Weather's deterministic capture delta retains its existing precedence over pause.
- Exposure adaptation uses frame/capture delta even when celestial progression is held.
- Probe residency fades advance at 1/60 during capture preparation, then use capture delta. They continue independently of the environment pause toggle.

`ParityStatus` reports completed GPU checks. `RenderStatus` reads shared render-thread readiness atomics and upload counts; it does not expose mutable buffers. Streaming statistics describe residency, pending work, generations, and budgets. Capture and benchmark readiness must continue to require the corresponding probe generation, not merely a pipeline-created flag.

## Current constraints and assets

One primary view, the current two-kilometre deterministic landscape, terrain seed, authored procedural tree/rock placement, and CPU/GPU terrain agreement remain explicit assumptions. Probe baking uses those same world functions. Do not claim arbitrary world providers, multiple cameras, physics, audio, or animation support yet.

Shader files remain under the root asset directory, with unchanged `shaders/...` paths and WGSL import identifiers. The host configures Bevy's asset root; a second application must supply these engine shader assets too. Development resolves assets from the source checkout. Packaged assets and independently distributable engine assets are a roadmap milestone.

Cross-subsystem changes involving GPU layouts, world sampling, scheduling, or asset paths require coordinated review and matching validation. See [contributing](../CONTRIBUTING.md), [decisions](decisions/0001-workspace-and-runtime.md), and [roadmap](ROADMAP.md).
