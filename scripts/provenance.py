"""Shared, recursive source provenance for capture and performance evidence."""
import hashlib
from pathlib import Path


def source_hashes(root: Path) -> dict[str, str]:
    paths = set()
    for folder in ("src", "crates", "assets/shaders", "scripts"):
        for path in (root / folder).rglob("*"):
            if path.is_file() and path.suffix in (".rs", ".wgsl", ".py", ".toml"):
                paths.add(path)
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        path = root / name
        if path.is_file():
            paths.add(path)
    return {
        path.relative_to(root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(paths)
    }
