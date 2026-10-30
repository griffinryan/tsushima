# Game-development roadmap

This is an ordered capability roadmap, not a release-date commitment. Architecture documents what exists; this page describes what comes next. Owners are assigned per task/PR using the contributor workflow.

Milestone 1 is implemented; see [validation evidence and limitations](VALIDATION.md#engine-workspace-refactor--2026-10-29). Game lifecycle and UI are next.

| Milestone | Dependencies and deliverables | Acceptance |
| --- | --- | --- |
| 1. Structural foundation | Two-crate workspace, subsystem plugins, host timing/view contracts, contributor guidance, CI, recursive provenance | Workspace checks pass; GPU smoke and matched visual/performance evidence recorded; any limitations explicit |
| 2. Game lifecycle and UI | Build on runtime scheduling. Define loading/playing/paused transitions, input focus and cursor ownership before menus. Add keyboard/controller navigation, menu stack, settings and game HUD separate from tools | No input leaks through menus; pause/resume and loading transitions work; settings round-trip; capture/benchmarks remain usable |
| 3. Playable character foundation | Lifecycle first. Establish authored-asset loading, controller/collision policy, gameplay camera, character animation states and animation events | Character can load, move and transition animation in a playable scene; camera/control transitions and missing assets tested |
| 4. Audio | Lifecycle/settings and animation-event contracts. Add buses, persistent volume settings, ambience/weather blending and event-driven sounds | Mute/volume persist; pause policy is explicit; transitions do not duplicate or leak voices; unsupported/missing audio assets fail gracefully |
| 5. Gameplay vertical slice | Character, UI, audio and content pipeline. Choose and implement one complete gameplay interaction loop | A player can enter, understand, complete, and restart the slice with coherent visual/audio/UI feedback |
| 6. Distribution and release | Stable slice. Package assets without checkout paths, define settings/save locations, license inventory, platform builds and release checks | Clean-machine launch, saved settings compatibility, asset/license audit and native target-hardware validation |

## Parallel work and decision gates

After milestone 1, UI design and authored-content experiments can proceed independently; shared lifecycle/input decisions must land before production menu and character integration. Audio content preparation can run alongside character work, but animation-triggered playback waits for an agreed event contract.

Before milestone 2, decide the supported input devices, initial screen flow, pause behavior of each simulation clock, and persistence scope. Before milestone 3, choose controller/physics and authored asset requirements. Before milestone 4, choose audio assets and pause/mixing behavior. These are future product decisions, not implied implementation promises.

## Rendering and engine follow-up

Existing research on atmospheric Rayleigh basis, shared particle lighting, and focal vegetation remains in the research documents. Prioritize it against the vertical slice rather than treating every research idea as a release dependency. General world providers, multi-view support, independently packaged engine assets, and public API stability require separate decisions and evidence.

No menu, audio, animation, save, or gameplay system is created by milestone 1. Avoid empty folders/plugins for those future capabilities.
