# Contributing

Start with the [architecture](docs/ARCHITECTURE.md) and [roadmap](docs/ROADMAP.md). Runtime options and visual/performance review procedures live in the [development guide](docs/DEVELOPMENT.md). Historical evidence stays in [validation](docs/VALIDATION.md).

## Setup and checks

Use Rust 1.98.1 with rustfmt and Clippy. The lockfile pins the dependency graph; Bevy is 0.19.1 and wgpu is 29.0.4. Native runs need a graphics adapter. Linux builds need X11/udev development packages, a C compiler, and pkg-config. Python 3 runs the review scripts; FFmpeg is required for capture videos/contact sheets.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo doc --workspace --no-deps --locked
cargo build --release --locked
python3 -m unittest discover -s scripts -p 'test_*.py'
```

Add `--offline` to Cargo commands when dependencies are cached. CI runs CPU, headless scene, and shader-composition tests. It does not validate GPU execution or performance.

For renderer, timing, streaming, material, or schedule changes, also run the GPU smoke check and matched visual/performance comparisons described in the development guide. Keep graphics workloads sequential. A capture is not a performance measurement. Store evidence under a new ignored `captures/` directory; record commands, revision/source hashes, hardware, result, and limitations in validation documentation.

## Independent and collaborative work

- Claim a subsystem and concrete task in the issue/PR or team handoff before editing. Identify shared interfaces, shaders, and scheduling sets the work touches. Ownership is by responsibility, not permanently assigned people.
- Coordinate interface changes with dependent contributors before implementing them. Keep application dependencies out of the engine. Avoid opportunistic changes to shared manifests, plugin composition, or GPU layouts.
- Prefer focused branches/worktrees and buildable commits. Separate mechanical moves from behavior changes where practical. Preserve other contributors' uncommitted work.
- A handoff records the goal, changed interfaces, validation performed, unresolved issues, and next action. Do not require a shared mutable task ledger in the repository.
- Review descriptions explain the concrete behavior, boundaries affected, and evidence. Include visual comparisons for visible changes and raw timings for performance claims.

## Documentation practice

Update documentation in the same change that changes behavior. README covers entry points; architecture describes current implementation; the development guide owns controls and CLI recipes; roadmap contains future work; validation records observations. Link rather than duplicate instructions.

Use Rust module/type documentation for invariants and public contracts. Add a short decision record for changes to crate boundaries, lifecycle, timing, asset contracts, or other consequential architecture. Record context, decision, consequences, and superseding decisions. Historical research and measurements are evidence, not a promise that a feature is implemented today.
