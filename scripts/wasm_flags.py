"""Rust flags of every wasm build: opt-level=z for every crate, and local paths (they hold the Windows user name) are replaced by short neutral ones, because
the panic locations of std and of the dependencies are stored inside the .wasm files and travel with every published page.

Prints the value of CARGO_ENCODED_RUSTFLAGS (flags separated by 0x1f, so paths may hold spaces). Used by web/build.sh,
editor/build.ps1, scripts/budgets.py and scripts/local/check-all.sh."""
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def flags():
    cargo = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
    rustup = Path(os.environ.get("RUSTUP_HOME") or Path.home() / ".rustup")
    sysroot = Path(subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT / "lang0", check=True, capture_output=True,
                                  encoding="utf-8", timeout=60).stdout.strip())
    target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "lang0" / "target")
    # rustc takes the last prefix that matches: the general ones come first
    pairs = [(ROOT, "/src"), (target, "/target"), (cargo, "/cargo"), (rustup, "/rustup"),
             (sysroot / "lib" / "rustlib" / "src" / "rust", "/rust")]
    pairs += [(d, "/cargo") for d in sorted((cargo / "registry" / "src").glob("*"))]
    remaps = [f"--remap-path-prefix={old}={new}" for old, new in pairs]
    # size-optimise the dependencies too (indexmap, hashbrown, num-bigint, unicode-segmentation): the build commands only pass
    # `-C opt-level=z` to the final crate. Measured: the core wasm 1081 -> 1061 KB, same behaviour. (The native build is not affected.)
    return "\x1f".join(remaps + ["-C", "opt-level=z"])


if __name__ == "__main__":
    sys.stdout.buffer.write(flags().encode("utf-8"))
