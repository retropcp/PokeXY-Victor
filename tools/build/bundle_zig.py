"""Stage the matching PokeLA-Victor Zig distribution for the native package."""
import hashlib
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

VERSION = "0.17.0"
RELEASES = {
    "win32": ("windows", "zip", "b5663f69581dcf391293fbf16c06cb80d81d806545ce618b4d0bab7f0eb8c428"),
    "linux": ("linux", "tar.xz", "1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026"),
}


PROBE = """#include <stdint.h>
#include <string.h>
#include <math.h>
__declspec(dllexport) float probe(float x) { return sqrtf(x); }
"""


def slim_windows(full, out):
    """Keep the generated C headers and prebuild the MinGW runtime as in PokeLA."""
    full, out = full.resolve(), out.resolve()
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=out.parent) as tmp:
        work = Path(tmp).resolve()
        (work / "probe.c").write_text(PROBE)

        def zig(root, *args):
            cache = str(work / ("full-cache" if root == full else "empty-cache"))
            env = dict(os.environ, ZIG_GLOBAL_CACHE_DIR=cache, ZIG_LOCAL_CACHE_DIR=cache)
            result = subprocess.run([root / "zig.exe", *args], cwd=work, env=env,
                                    stderr=subprocess.PIPE, text=True)
            if result.returncode:
                raise RuntimeError(result.stderr)
            return result.stderr

        flags = ["cc", "-g0", "-fno-sanitize=undefined", "-c", "probe.c", "-o", "probe.o"]
        keep = {Path("zig.exe"), Path("LICENSE"), Path("lib/std/std.zig")}
        for opt in ("-O0", "-O2"):
            zig(full, *flags, opt, "-MD", "-MF", "probe.d")
            for line in (work / "probe.d").read_text().splitlines()[1:]:
                header = Path(line.strip().removesuffix("\\").strip().replace("\\ ", " "))
                keep.add((work / header).resolve().relative_to(full))
        for path in keep:
            (out / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(full / path, out / path)

        log = zig(full, "cc", "-mcpu=baseline", "-O1", "-shared", "-v", "probe.o", "-o", "probe.dll")
        link = next(line for line in reversed(log.splitlines()) if line.startswith("lld-link "))
        rt = out / "rt"
        rt.mkdir()
        # Match full cache paths even when the workspace contains spaces.
        cache = work / "full-cache"
        args = []
        for token in re.findall(re.escape(str(cache)) + r'\S+|\S+', link):
            if token.startswith(("-OUT:", "-PDB", "-IMPLIB:", "-DEBUG")):
                continue
            if token.startswith("-"):
                args.append(token)
            elif token.endswith((".lib", ".obj")):
                path = (work / token).resolve()
                path.relative_to(cache)
                shutil.copyfile(path, rt / path.name)
                args.append(path.name)
            elif token not in ("lld-link", "probe.o"):
                raise ValueError(f"Unexpected linker argument {token}")
        (rt / "link.rsp").write_text("\n".join(args + ["-NOIMPLIB", ""]))
        for opt in ("-O0", "-O2"):
            zig(out, *flags, opt)
            zig(out, "lld-link", f"@{rt / 'link.rsp'}", f"-LIBPATH:{rt}",
                "-OUT:slim.dll", "probe.o")
        print(f"Windows Zig package contains {sum(p.is_file() for p in out.rglob('*'))} files")


def verify_windows_zip(archive):
    """Check the artifact users extract, including directory entries."""
    with zipfile.ZipFile(archive) as package:
        entries = [name for name in package.namelist() if name.startswith("zig/")]
        required = {"zig/zig.exe", "zig/LICENSE", "zig/rt/link.rsp",
                    "zig/rt/dllcrt2.obj", "zig/lib/std/std.zig"}
        missing = required.difference(entries)
        if missing:
            raise RuntimeError(f"Missing Windows compiler files: {sorted(missing)}")
        # The pinned toolchain currently uses 45 files. Leave room for headers,
        # but fail if a full Zig tree or a compiler cache slipped into the ZIP.
        if len(entries) > 128:
            raise RuntimeError(f"Unexpected Windows Zig bundle size: {len(entries)} entries")
        print(f"Verified {len(entries)} Zig entries in {len(package.infolist())} ZIP entries")


def stage():
    target, ext, digest = RELEASES[sys.platform]
    name = f"zig-x86_64-{target}-{VERSION}"
    archive = Path(f"{name}.{ext}")
    for host in [f"https://ziglang.org/download/{VERSION}", "https://pkg.machengine.org/zig", "https://zigmirror.com"]:
        result = subprocess.run(["curl", "-fL", "--retry", "2", "--max-time", "150",
                                 "-o", str(archive), f"{host}/{archive}"])
        if result.returncode == 0 and hashlib.sha256(archive.read_bytes()).hexdigest() == digest:
            break
    else:
        raise RuntimeError("No verified Zig archive available")
    subprocess.run(["tar", "-xf", str(archive)], check=True)
    if sys.platform == "win32":
        slim_windows(Path(name), Path("zig"))
    else:
        Path(name).rename("zig")
    exe = Path("zig") / ("zig.exe" if sys.platform == "win32" else "zig")
    assert subprocess.check_output([str(exe.resolve()), "version"], text=True).strip() == VERSION
    subprocess.run([str(exe.resolve()), "cc", "-x", "c", "-c", "-", "-o", "probe.o"],
                   input=b"int probe(void) { return 42; }", check=True)
    shutil.copy("assets/fonts/OFL.txt", "LICENSE-Baloo2.txt")

if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--verify-windows":
        verify_windows_zip(sys.argv[2])
    else:
        stage()
