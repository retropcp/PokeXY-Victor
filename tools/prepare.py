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
    shutil.copy(ROOT / "tools/victor.rs", TREE / "crates/zakuro/src")
    shader = (ROOT / "tools/easu.glsl").read_text()
    gpu = TREE / "crates/zakuro-gpu"
    for path, mode, bounds in [
        (gpu / "shaders/present.frag", "crop.mode", "bounds"),
        (gpu / "src/backend/gl.rs", "mode", "vec4(0.5 / size, 1.0 - 0.5 / size)"),
    ]:
        source = path.read_text(encoding="utf8")
        anchor = "vec3 shown(sampler2D image"
        branch = f"if ({mode} == 1)"
        assert source.count(anchor) == source.count(branch) == 1
        source = source.replace(anchor, shader + "\n" + anchor)
        source = source.replace(branch, f"if ({mode} == 3) return easu(image, texel, size, {bounds});\n        " + branch)
        path.write_text(source, encoding="utf8", newline="\n")
    for ext in ("png", "ico", "rc"):
        shutil.copy(ROOT / f"assets/victor.{ext}", TREE / "crates/zakuro")


if __name__ == "__main__":
    main()
