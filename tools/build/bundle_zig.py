"""Stage the matching PokeLA-Victor Zig distribution for the native package."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys

VERSION = "0.17.0"
RELEASES = {
    "win32": ("windows", "zip", "b5663f69581dcf391293fbf16c06cb80d81d806545ce618b4d0bab7f0eb8c428"),
    "linux": ("linux", "tar.xz", "1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026"),
}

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
    Path(name).rename("zig")
    exe = Path("zig") / ("zig.exe" if sys.platform == "win32" else "zig")
    assert subprocess.check_output([str(exe.resolve()), "version"], text=True).strip() == VERSION
    subprocess.run([str(exe.resolve()), "cc", "-x", "c", "-c", "-", "-o", "probe.o"],
                   input=b"int probe(void) { return 42; }", check=True)
    shutil.copy("assets/fonts/OFL.txt", "LICENSE-Baloo2.txt")

if __name__ == "__main__":
    stage()
