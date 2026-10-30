# Repository instructions for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before changing subsystem boundaries. The [roadmap](docs/ROADMAP.md) distinguishes implemented capabilities from planned work.

- Keep engine dependencies one-way: the application depends on `autumn_engine`; the engine must not depend on application CLI, controls, UI, or automation types.
- Coordinate shared interface, schedule, shader-layout, or manifest changes with active contributors. State the task/subsystem in the handoff; preserve unrelated edits.
- Keep behavioral changes separate from structural refactors. Preserve CPU/GPU parity, explicit ordering, readiness fences, and existing output formats unless the task explicitly changes them.
- Run the relevant checks in CONTRIBUTING.md. Report actual results and unavailable checks. Do not claim GPU or performance validation from CPU tests or screenshot timing.
- Update the owning documentation in the same change. Keep historical evidence intact and add new validation records with source provenance.
- Do not create speculative placeholder systems or broadly expose internals to bypass crate boundaries. New capabilities belong to concrete roadmap milestones.
