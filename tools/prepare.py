"""Prepare a pinned, disposable source tree without modifying an existing checkout."""
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TREE = ROOT / "runtime"
REV = "14e5786904727f8438600741e6b74b65be5e9f42"
URL = "https://github.com/fearkov/zakuro.git"


def git(*args):
    subprocess.run(["git", *args], cwd=TREE, check=True)


def main():
    TREE.mkdir()
    git("init", "-q")
    git("config", "core.autocrlf", "false")
    git("fetch", "--depth=1", URL, REV)
    git("checkout", "--detach", REV)
    patch = str(ROOT / "tools/victor.patch")
    git("apply", "--check", patch)
    git("apply", patch)
    git("diff", "--check")
    for ext in ("png", "ico", "rc"):
        shutil.copy(ROOT / f"assets/victor.{ext}", TREE / "crates/zakuro")


if __name__ == "__main__":
    main()
