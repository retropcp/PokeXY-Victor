// Objects are local to this title. A stamp covers the compiler, build profile,
// every generated header, the translation unit and the finished object.
use sha2::{Digest, Sha256};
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
    key: Option<Vec<u8>>,
    title_include: Option<String>,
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
        let fingerprint = || -> std::io::Result<Vec<u8>> {
            fs::create_dir_all(&quick)?;
            let mut hash = Sha256::new();
            hash.update(b"victor-quick-1");
            hash.update(digest(&compiler.program)?);
            let mut headers = fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>,_>>()?;
            headers.sort();
            for header in headers.iter().filter(|p| p.extension().is_some_and(|s| s == "h")) {
                hash.update(header.file_name().unwrap().as_encoded_bytes());
                hash.update(digest(header)?);
            }
            Ok(hash.finalize().to_vec())
        };
        let key = if compiler.leading == ["cc"] { fingerprint().ok() } else { None };
        Self { dir: quick, key, title_include: Self::title_header(dir) }
    }

    // Module numbering depends on the ROM and update. Identify the title
    // animation by its generated module table, never by a fixed code address.
    fn title_header(dir: &Path) -> Option<String> {
        use std::io::{BufRead, BufReader};
        let mut lines = BufReader::new(fs::File::open(dir.join("entries.c")).ok()?);
        let mut line = String::new();
        while lines.read_line(&mut line).ok()? != 0 {
            if let Some(row) = line.trim_start().strip_prefix(r#"{"DllTitle", &"#) {
                let (prefix, _) = row.split_once("_base,")?;
                return Some(format!("#include \"{prefix}_functions.h\""));
            }
            line.clear();
        }
        None
    }

    fn optimize(&self, path: &Path) -> bool {
        use std::io::Read;
        let Some(include) = &self.title_include else { return false };
        let mut header = [0u8; 200];
        fs::File::open(path).and_then(|mut f| f.read(&mut header))
            .is_ok_and(|n| String::from_utf8_lossy(&header[..n]).contains(include.as_str()))
    }

    fn object(&self, path: &Path) -> PathBuf {
        if self.key.is_some() && path.parent() == self.dir.parent() {
            self.dir.join(path.file_name().unwrap()).with_extension("o")
        } else { path.with_extension("o") }
    }

    fn signature(&self, path: &Path, optimize: bool) -> Option<Vec<u8>> {
        if path.parent() != self.dir.parent() { return None; }
        let mut hash = Sha256::new();
        hash.update(self.key.as_ref()?);
        if optimize { hash.update(b"title-O2-v1"); }
        hash.update(digest(path).ok()?);
        Some(hash.finalize().to_vec())
    }

    fn hit(&self, path: &Path, stamp: &[u8]) -> bool {
        let Ok(stored) = fs::read(path.with_extension("stamp")) else { return false };
        stored.len() == 64 && stored[..32] == *stamp &&
            digest(path).is_ok_and(|actual| stored[32..] == actual)
    }
}
