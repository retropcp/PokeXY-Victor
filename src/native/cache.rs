// Objects are local to this title. A stamp covers the compiler, flags, build profile,
// the translation unit's included headers, the translation unit itself, and the finished object.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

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
    prior: Option<(Vec<u8>, Vec<String>)>,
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
        Self { dir: quick, base_key, headers, prior: prior_prototypes(dir), hot_headers: Self::scene_headers(dir) }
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

    fn object(&self, path: &Path) -> PathBuf {
        if self.base_key.is_some() && path.parent() == self.dir.parent() {
            self.dir.join(path.file_name().unwrap()).with_extension("o")
        } else { path.with_extension("o") }
    }

    fn signature(&self, path: &Path, optimize: &mut bool) -> Option<Vec<u8>> {
        if path.parent() != self.dir.parent() { return None; }
        let base_key = self.base_key.as_ref()?;
        let source = fs::read(path).ok()?;
        let mut hash = Sha256::new();
        hash.update(base_key);


        // Only fold headers actually included by this translation unit so changing
        // one module header only recompiles units referencing it.
        let mut included = BTreeSet::new();
        let text = String::from_utf8_lossy(&source);
        // Camera and palette sampling run for every visible model.
        *optimize |= text.lines().take(10).any(|line| matches!(line, "#define VICTOR_POSE_H" | "#define VICTOR_VISUAL_IMPL"));
        for line in text.lines() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("#include \"") {
                if let Some((name, _)) = rest.split_once('"') {
                    *optimize |= self.hot_headers.iter().any(|h| h == trimmed);
                    included.insert(name);
                }
            }
        }
        if *optimize { hash.update(b"title-O2-v1"); }
        let mut alternate = None;
        for name in included {
            hash.update(name.as_bytes());
            hash.update([0]);
            let hd = match self.headers.get(name) {
                Some(hd) => hd.clone(),
                None => digest(&self.dir.parent()?.join(name)).ok()?,
            };
            if name == "functions.h" {
                if let Some((before, symbols)) = &self.prior {
                    if !symbols.iter().any(|symbol| text.contains(symbol.as_str())) {
                        alternate = Some(hash.clone().chain_update(before));
                    }
                }
            } else if let Some(previous) = &mut alternate {
                previous.update(name.as_bytes());
                previous.update([0]);
                previous.update(&hd);
            }
            hash.update(&hd);
        }
        let body = Sha256::digest(&source);
        hash.update(&body);
        let signature = hash.finalize().to_vec();
        if let Some(previous) = alternate {
            let old = previous.chain_update(&body).finalize();
            let file = self.object(path).with_extension("stamp");
            // Only migrate matching inputs. hit() still verifies the full object.
            if let Ok(mut saved) = fs::read(&file) {
                if saved.len() == 64 && saved[..32] == old[..] {
                    saved[..32].copy_from_slice(&signature);
                    let _ = fs::write(file, saved);
                }
            }
        }
        Some(signature)
    }

    fn hit(&self, path: &Path, stamp: &[u8]) -> bool {
        let Ok(stored) = fs::read(path.with_extension("stamp")) else { return false };
        stored.len() == 64 && stored[..32] == *stamp &&
            digest(path).is_ok_and(|actual| stored[32..] == actual)
    }
}

// Only additions/removals of known generated prototypes qualify. A change
// to a type, macro, variable or ABI must invalidate every dependent object.
fn prior_prototypes(dir: &Path) -> Option<(Vec<u8>, Vec<String>)> {
    let old = fs::read_to_string(dir.join("functions.prior")).ok()?;
    let new = fs::read_to_string(dir.join("functions.h")).ok()?;
    let a: BTreeSet<_> = old.lines().collect();
    let b: BTreeSet<_> = new.lines().collect();
    let mut names = Vec::new();
    for line in a.symmetric_difference(&b) {
        let name = line.strip_prefix("uint32_t ")?.strip_suffix("(Context *ctx);")?;
        let (kind, address) = name.rsplit_once('_')?;
        if !matches!(kind, "f" | "t") || address.len() != 8 ||
            !address.bytes().all(|c| c.is_ascii_hexdigit()) || names.len() >= 16 { return None; }
        names.push(name.to_owned());
    }
    (!names.is_empty()).then(|| (Sha256::digest(old.as_bytes()).to_vec(), names))
}

#[cfg(test)]
#[test]
fn victor_incremental_prototype_filter() {
    let dir = std::env::temp_dir().join(format!("xy-proto-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let prototype = "uint32_t f_00105000(Context *ctx);\n";
    fs::write(dir.join("functions.prior"), prototype).unwrap();
    fs::write(dir.join("functions.h"), format!("{prototype}uint32_t t_00106000(Context *ctx);\n")).unwrap();
    assert_eq!(prior_prototypes(&dir).unwrap().1, vec!["t_00106000"]);
    fs::write(dir.join("functions.h"), format!("{prototype}#define FAST 1\n")).unwrap();
    assert!(prior_prototypes(&dir).is_none());
    for name in ["functions.prior", "functions.h"] { fs::remove_file(dir.join(name)).unwrap(); }
    fs::remove_dir(dir).unwrap();
}
