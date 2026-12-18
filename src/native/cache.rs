// Objects are local to this title. A stamp covers the compiler, flags, build profile,
// the translation unit's included headers, the translation unit itself, and the finished object.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;

/// Keep Zig's intermediate files beside the native objects, including JIT links.
pub fn zig_cache(command: &mut Command) {
    if let Some(dir) = crate::abi::library_dir() {
        let cache = dir.join("cache");
        command.env("ZIG_LOCAL_CACHE_DIR", cache.join("zig-local"))
            .env("ZIG_GLOBAL_CACHE_DIR", cache.join("zig-global"));
    }
}

struct Cache {
    dir: PathBuf,
    base_key: Option<Vec<u8>>,
    headers: BTreeMap<String, Vec<u8>>,
    hot_headers: Vec<String>,
}

fn digest(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut reader = fs::File::open(file)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut reader, &mut hash)?;
    Ok(hash.finalize().to_vec())
}

impl Cache {
    fn new(dir: &Path, compiler: &Compiler) -> Self {
        let quick = dir.join("quick");
        let setup = || -> std::io::Result<(Vec<u8>, BTreeMap<String, Vec<u8>>)> {
            fs::create_dir_all(&quick)?;
            let mut hash = Sha256::new();
            hash.update(b"victor-quick-2");
            hash.update(digest(&compiler.program)?);
            for flag in FLAGS {
                hash.update(flag.as_bytes());
                hash.update([0]);
            }
            let mut headers = BTreeMap::new();
            let mut entries = fs::read_dir(dir)?
                .map(|e| e.map(|e| e.path()))
                .collect::<Result<Vec<_>, _>>()?;
            entries.sort();
            for path in entries.iter().filter(|p| p.extension().is_some_and(|s| s == "h")) {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    headers.insert(name.to_owned(), digest(path)?);
                }
            }
            Ok((hash.finalize().to_vec(), headers))
        };
        let (base_key, headers) = if compiler.leading == ["cc"] {
            match setup() {
                Ok((k, h)) => (Some(k), h),
                Err(_) => (None, BTreeMap::new()),
            }
        } else {
            (None, BTreeMap::new())
        };
        Self { dir: quick, base_key, headers, hot_headers: Self::scene_headers(dir) }
    }

    // Resolve scene modules by name on each build. Only these objects
    // pay the additional optimizer cost. No fast-math or resolution changes.
    fn scene_headers(dir: &Path) -> Vec<String> {
        use std::io::{BufRead, BufReader};
        let Ok(file) = fs::File::open(dir.join("entries.c")) else { return Vec::new() };
        let mut headers = Vec::new();
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 { break; }
            if let Some((name, row)) = line.trim_start().strip_prefix("{\"").and_then(|s| s.split_once("\", &")) {
                if matches!(name, "DllTitle" | "DllIntro" | "DllSequence" | "DllBackGround" | "DllFieldDemo") {
                    if let Some((prefix, _)) = row.split_once("_base,") {
                        headers.push(format!("#include \"{prefix}_functions.h\""));
                    }
                }
            }
            line.clear();
        }
        headers
    }

    fn optimize(&self, path: &Path) -> bool {
        let mut header = [0u8; 200];
        fs::File::open(path).and_then(|mut f| f.read(&mut header)).is_ok_and(|n| {
            let text = String::from_utf8_lossy(&header[..n]);
            self.hot_headers.iter().any(|h| text.contains(h.as_str()))
        })
    }

    fn object(&self, path: &Path) -> PathBuf {
        if self.base_key.is_some() && path.parent() == self.dir.parent() {
            self.dir.join(path.file_name().unwrap()).with_extension("o")
        } else { path.with_extension("o") }
    }

    fn signature(&self, path: &Path, optimize: bool) -> Option<Vec<u8>> {
        if path.parent() != self.dir.parent() { return None; }
        let base_key = self.base_key.as_ref()?;
        let source = fs::read(path).ok()?;
        let mut hash = Sha256::new();
        hash.update(base_key);
        if optimize { hash.update(b"title-O2-v1"); }

        // Only fold headers actually included by this translation unit so changing
        // one module header only recompiles units referencing it.
        let mut included = BTreeSet::new();
        let text = String::from_utf8_lossy(&source);
        for line in text.lines() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("#include \"") {
                if let Some((name, _)) = rest.split_once('"') {
                    included.insert(name);
                }
            }
        }
        for name in included {
            hash.update(name.as_bytes());
            hash.update([0]);
            if let Some(hd) = self.headers.get(name) {
                hash.update(hd);
            } else if let Ok(hd) = digest(&self.dir.parent()?.join(name)) {
                hash.update(hd);
            }
        }
        hash.update(Sha256::digest(&source));
        Some(hash.finalize().to_vec())
    }

    fn hit(&self, path: &Path, stamp: &[u8]) -> bool {
        let Ok(stored) = fs::read(path.with_extension("stamp")) else { return false };
        stored.len() == 64 && stored[..32] == *stamp &&
            digest(path).is_ok_and(|actual| stored[32..] == actual)
    }
}
