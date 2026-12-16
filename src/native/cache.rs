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
        Self { dir: quick, key }
    }

    fn object(&self, path: &Path) -> PathBuf {
        if self.key.is_some() && path.parent() == self.dir.parent() {
            self.dir.join(path.file_name().unwrap()).with_extension("o")
        } else { path.with_extension("o") }
    }

    fn signature(&self, path: &Path) -> Option<Vec<u8>> {
        if path.parent() != self.dir.parent() { return None; }
        let mut hash = Sha256::new();
        hash.update(self.key.as_ref()?);
        hash.update(digest(path).ok()?);
        Some(hash.finalize().to_vec())
    }

    fn hit(&self, path: &Path, stamp: &[u8]) -> bool {
        let Ok(stored) = fs::read(path.with_extension("stamp")) else { return false };
        stored.len() == 64 && stored[..32] == *stamp &&
            digest(path).is_ok_and(|actual| stored[32..] == actual)
    }
}
