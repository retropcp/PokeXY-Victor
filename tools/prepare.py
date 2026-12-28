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

    git("-C", "compiler", "apply", str(ROOT / "patches/compiler.patch"))
    code = source.read_text(encoding="utf8")
    # Leave CPU and memory headroom while Zig and the GPU driver are both active.
    code = code.replace("cores.saturating_sub(1).max(1)", "cores.saturating_sub(2).clamp(1, 4)")
    code = code.replace("const RESERVE: u64 = 1 << 30;", "const RESERVE: u64 = 3 << 30;")
    code = code.replace("if cfg!(windows) && compiler.is_gcc() {", "lower(&mut command);\n    if cfg!(windows) && compiler.is_gcc() {")
    source.write_text(code, encoding="utf8", newline="\n")
    shutil.copy(ROOT / "src/native/cache.rs", compiler / "src")
    shutil.copy(ROOT / "src/native/jit.rs", TREE / "crates/zakuro-core/src")
    with (compiler / "Cargo.toml").open("a") as dependencies:
        dependencies.write('\n[dependencies.sha2]\nversion = "0.10"\n[dependencies.log]\nversion = "0.4"\n')
    abi_lib = compiler / "abi/src/lib.rs"
    abi_code = abi_lib.read_text(encoding="utf8")
    old_lib_dir = '''pub fn library_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local/share")))
    };
    dir.map(|dir| dir.join("3dsrecomp"))
}'''
    new_lib_dir = '''pub fn library_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ZAKURO_DATA_DIR").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(dir).join("extracted"));
    }
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|value| !value.is_empty()) {
        let appimage_path = PathBuf::from(appimage);
        if let Some(dir) = appimage_path.parent() {
            return Some(dir.join("extracted"));
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("extracted")))
}'''
    assert abi_code.count(old_lib_dir) == 1
    abi_code += (ROOT / "src/native/frame_abi.rs").read_text(encoding="utf8")
    abi_lib.write_text(abi_code.replace(old_lib_dir, new_lib_dir), encoding="utf8", newline="\n")

    build_rs = compiler / "src/build.rs"
    build_code = build_rs.read_text(encoding="utf8")
    shutil.copy(ROOT / "src/native/timing.rs", compiler / "src/xy_timing.rs")
    shutil.copy(ROOT / "src/native/entries.txt", compiler / "src/xy_entries.txt")
    for name in ("scene.rs", "scene.h", "frame_trace.h", "motion.h", "visual.h"):
        shutil.copy(ROOT / "src/native" / name, compiler / "src")
    seed = "    let mut analyses: Vec<Analysis>"
    emit = "    let generated = codegen::generate(&units, &replaced);"
    assert build_code.count(seed) == build_code.count(emit) == 1
    build_code = build_code.replace(seed, """    let xy = matches!(title.program_id(), 0x0004000000055D00 | 0x0004000000055E00);
    if xy {
        let count = xy_entries(&mut programs[0].1, title.program_id());
        events(Event::Note(format!("Verified {count} additional native entry points")));
    }
""" + seed).replace(emit, """    let mut generated = codegen::generate(&units, &replaced);
    if xy {
        let installed = xy_schedule(&mut generated);
        let field = programs.iter().position(|(name, _)| name == "DllField");
        let demo = programs.iter().position(|(name, _)| name == "DllFieldDemo");
        let sequence = programs.iter().position(|(name, _)| name == "DllSequence");
        let native = installed && field.is_some_and(|i| xy_native(&mut generated, i, demo, sequence));
        let sampled = installed && !native && xy_visual(&mut generated);
        events(Event::Note(format!("XY fixed game clock: {installed}, native camera and animation: {native}, base pose interpolation: {sampled}")));
    }""")
    build_code += '\ninclude!("xy_timing.rs");\n'
    # Preserve identical translation units and avoid a second 700 MB copy
    # on the usual same-volume install. Keep the original cross-device fallback.
    build_code = build_code.replace("std::fs::write(path, contents).map_err", """if std::fs::metadata(path).is_ok_and(|m| m.len() == contents.len() as u64)
            && std::fs::read(path).is_ok_and(|old| old == contents) { return Ok(()); }
        if path.file_name().and_then(|s| s.to_str()) == Some("functions.h") {
            if let Ok(old) = std::fs::read(path) {
                let _ = std::fs::write(path.with_extension("prior"), old);
            }
        }
        std::fs::write(path, contents).map_err""")
    build_code = build_code.replace("std::fs::copy(library, &partial)", """std::fs::rename(library, &partial)
            .or_else(|_| std::fs::copy(library, &partial).map(|_| ()))""")
    old_cache_dir = '''pub fn cache_dir(program_id: u64) -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|home| home.join(".cache")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("3dsrecomp").join(format!("{program_id:016X}"))
}'''
    new_cache_dir = '''pub fn cache_dir(program_id: u64) -> PathBuf {
    let base = abi::library_dir().unwrap_or_else(|| std::env::temp_dir().join("3dsrecomp"));
    base.join("cache").join(format!("{program_id:016X}"))
}'''
    assert build_code.count(old_cache_dir) == 1
    build_rs.write_text(build_code.replace(old_cache_dir, new_cache_dir), encoding="utf8", newline="\n")

    manifest = TREE / "Cargo.toml"
    with manifest.open("a", encoding="utf8") as f:
        f.write(f'\n[patch."{url}"]\n')
        f.write('recomp3ds = { path = "compiler" }\n')
        f.write('recomp-abi = { path = "compiler/abi" }\n')
    lock = TREE / "Cargo.lock"
    locked = lock.read_text()
    entry = f'source = "git+{url}#{rev}"\n'
    assert locked.count(entry) == 2
    locked = locked.replace(entry, "")
    # Registry packages for reading the optional local GUI ZIP.
    locked = locked.replace('[[package]]\nname = "byteorder-lite"', '''[[package]]
name = "byteorder"
version = "1.5.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1fd0f2584146f6f2ef48085050886acf353beff7305ebd1ae69500e27c67f64b"

[[package]]
name = "byteorder-lite"''')
    locked = locked.replace('[[package]]\nname = "zlib-rs"', '''[[package]]
name = "zip"
version = "0.6.6"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "760394e246e4c28189f19d488c058bf16f564016aefac5d32bb1f3b51d5e9261"
dependencies = [
 "byteorder",
 "crc32fast",
 "crossbeam-utils",
 "flate2",
]

[[package]]
name = "zlib-rs"''')
    for package, extra in [("recomp3ds", ["log", "sha2"]), ("zakuro-core", ["recomp3ds", "sha2"]), ("zakuro-gpu", ["zip"]), ("zakuro", ["zip"])]:
        start = locked.index('dependencies = [\n', locked.index(f'name = "{package}"\n')) + len("dependencies = [\n")
        end = locked.index("]\n", start)
        deps = locked[start:end].splitlines() + [f' "{name}",' for name in extra]
        locked = locked[:start] + "\n".join(sorted(deps)) + "\n" + locked[end:]
    lock.write_text(locked, newline="\n")


def main():
    TREE.mkdir()
    git("init", "-q")
    git("config", "core.autocrlf", "false")
    git("fetch", "--depth=1", URL, REV)
    git("checkout", "--detach", REV)
    patch = str(ROOT / "patches/runtime.patch")
    git("apply", "--check", patch)
    git("apply", patch)
    git("apply", str(ROOT / "patches/frame-dump.patch"))
    git("apply", str(ROOT / "patches/launcher-startup.patch"))
    git("diff", "--check")
    quiet_compiler()
    app = TREE / "crates/zakuro"
    for source in (ROOT / "src/launcher").glob("*.rs"):
        shutil.copy(source, app / "src")
    shutil.copy(ROOT / "src/launcher/frame_format.txt", app / "src")
    for scene in (ROOT / "assets/scenes").glob("*.png"):
        shutil.copy(scene, app)
    shutil.copy(ROOT / "assets/fonts/Baloo2-SemiBold.ttf", app)
    shader = (ROOT / "src/graphics/easu.glsl").read_text()
    gpu = TREE / "crates/zakuro-gpu"
    shutil.copy(ROOT / "src/graphics/better_textures.rs", gpu / "src")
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
