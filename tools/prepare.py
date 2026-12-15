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


def quiet_compiler():
    """Use the exact locked compiler revision with console-less Windows children."""
    url = "https://github.com/fearkov/3dsrecomp"
    rev = "730fbac3b104a904d1a3d2faab8b3c903fad7a09"
    compiler = TREE / "compiler"
    git("init", "-q", "compiler")
    git("-C", "compiler", "fetch", "--depth=1", url, rev)
    git("-C", "compiler", "checkout", "--detach", rev)
    source = compiler / "src/compile.rs"
    code = source.read_text(encoding="utf8")
    # lower() already sets BELOW_NORMAL_PRIORITY_CLASS. CommandExt overwrites
    # earlier flags, so include CREATE_NO_WINDOW there and on compiler probes.
    for name in ("self.program", "ar"):
        anchor = f"let mut command = Command::new(&{name});"
        assert code.count(anchor) == 1
        code = code.replace(anchor, anchor + """
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);""")
    code = code.replace("creation_flags(BELOW_NORMAL_PRIORITY_CLASS)",
                        "creation_flags(BELOW_NORMAL_PRIORITY_CLASS | 0x0800_0000)")
    source.write_text(code, encoding="utf8", newline="\n")

    manifest = TREE / "Cargo.toml"
    with manifest.open("a", encoding="utf8") as f:
        f.write(f'\n[patch."{url}"]\n')
        f.write('recomp3ds = { path = "compiler" }\n')
        f.write('recomp-abi = { path = "compiler/abi" }\n')
    lock = TREE / "Cargo.lock"
    locked = lock.read_text()
    entry = f'source = "git+{url}#{rev}"\n'
    assert locked.count(entry) == 2
    lock.write_text(locked.replace(entry, ""), newline="\n")


def main():
    TREE.mkdir()
    git("init", "-q")
    git("config", "core.autocrlf", "false")
    git("fetch", "--depth=1", URL, REV)
    git("checkout", "--detach", REV)
    patch = str(ROOT / "patches/runtime.patch")
    git("apply", "--check", patch)
    git("apply", patch)
    git("diff", "--check")
    quiet_compiler()
    app = TREE / "crates/zakuro"
    for source in (ROOT / "src/launcher").glob("*.rs"):
        shutil.copy(source, app / "src")
    for scene in (ROOT / "assets/scenes").glob("*.png"):
        shutil.copy(scene, app)
    shutil.copy(ROOT / "assets/fonts/Baloo2-SemiBold.ttf", app)
    shader = (ROOT / "src/graphics/easu.glsl").read_text()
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
