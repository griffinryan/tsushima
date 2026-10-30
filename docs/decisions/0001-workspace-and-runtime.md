# 0001: Landscape engine workspace and explicit host contracts

Status: accepted, 2026-10-29.

## Context

The renderer is becoming a game with multiple human and agent contributors. The original flat source tree coupled explorer movement, HUD, benchmarks, and CLI state to simulation and GPU systems. Future menu/audio/animation work needs boundaries without destabilizing the validated image.

## Decision

Retain the root `tsushima` application and extract one `autumn_engine` library. Keep dependency versions shared and preserve the binary name. The application owns composition, input, UI, scene selection, and developer tooling; the engine owns the existing landscape foundation.

Use Bevy plugins, explicit startup/update sets, a primary-view marker, typed runtime configuration, and read-only diagnostics. Preserve the previous serial ordering and distinct clock semantics. Do not introduce an ECS abstraction, new scheduler, workspace crate per subsystem, or a general terrain provider during this refactor.

Keep the current procedural world and shader asset contract. The engine has no application dependency but is not yet a standalone packaged SDK. Keep publishing disabled for the engine until asset distribution and compatibility policy exist.

## Consequences

Contributors can work within subsystem folders without editing the entrypoint for every system. Interface changes still require coordination. The application can replace its controller and presentation without teaching the engine about menus or keyboard bindings.

A new world, multiple views, or independently shipped engine assets will require a subsequent design decision. Scheduling optimization must include visual, timing, and streaming evidence. No promise of a stable external engine API is made before those requirements exist.
