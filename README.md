# Autumn

A native Rust/Bevy landscape game foundation: a two-kilometre early-autumn meadow with procedural trees, shared wind, weather, and sky-driven lighting. The existing exploration demo runs on the reusable `autumn_engine` workspace library. Game menus, character animation, and audio are upcoming milestones.

```sh
cargo run --release
```

Use Rust 1.98.1 and a GPU with compute/storage-buffer support. The application uses Metal on macOS and native wgpu backends on other platforms. Assets currently resolve from the source checkout. The binary remains `tsushima`.

WASD moves, right mouse drag looks, Shift accelerates, 1–4 select viewpoints, F toggles flight, F1 toggles controls, F4 opens lighting authoring, and Escape exits. See the development guide for all controls and options.

- [Development guide](docs/DEVELOPMENT.md): controls, CLI, lighting profiles, capture and benchmarks.
- [Architecture](docs/ARCHITECTURE.md): crate boundaries, subsystem ownership and scheduling.
- [Contributing](CONTRIBUTING.md): human/agent collaboration, setup and validation.
- [Game roadmap](docs/ROADMAP.md): lifecycle/UI, character/animation, audio and release milestones.
- [Architecture decision](docs/decisions/0001-workspace-and-runtime.md): why these boundaries exist.
- [Validation](docs/VALIDATION.md): measured results and remaining checks.
- [Research](docs/RESEARCH.md), [lighting and woodland](docs/LIGHTING_AND_WOODLAND.md), and [rendering research](docs/REAL_TIME_SAMURAI_CINEMA.md).

```sh
cargo test --workspace --offline
cargo clippy --workspace --offline --all-targets -- -D warnings
```

CPU and shader checks run in CI. GPU smoke, image review, and performance checks run on native hardware. The 1080p/60-fps target remains a target until the documented acceptance suite passes on target machines.
