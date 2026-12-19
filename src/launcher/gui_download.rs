//! Fetch the optional GUI archive directly from its author, outside the game loop.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

const NAME: &str = "pokemon_xy_5x_gui_v25.zip";
const SIZE: u64 = 60_265_058;
const HASH: &str = "222ca3880384abc0fc1315f728db2bc90792d1c1b1142ff2102684710dde79b0";
static STARTED: AtomicBool = AtomicBool::new(false);

pub fn start(root: Option<&Path>, settings: &super::Settings) {
    let Some(root) = root else { return };
    if !settings.texture_packs || !settings.better_textures || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let dir = root.join("textures");
    if let Err(error) = std::thread::Builder::new().name("xy-gui".into()).spawn(move || {
        if let Err(error) = install(&dir) {
            log::warn!("Better Textures unavailable ({error}). Retrying next launch.");
        }
    }) {
        STARTED.store(false, Ordering::Relaxed);
        log::warn!("Could not start Better Textures download: {error}");
    }
}

fn install(dir: &Path) -> io::Result<()> {
    let archive = dir.join(NAME);
    if archive.try_exists()? {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    let part = dir.join(format!(".{NAME}.{}.part", std::process::id()));
    let out = File::create_new(&part)?;
    let result = fetch(out, &part).and_then(|()| {
        // Publish only a verified archive. Never replace a user's own copy.
        fs::hard_link(part.as_path(), &archive)?;
        log::info!("Better Textures installed. Restart any running game to apply.");
        Ok(())
    });
    let _ = fs::remove_file(part);
    result
}

fn fetch(out: File, part: &Path) -> io::Result<()> {
    #[cfg(windows)]
    let mut curl = {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(std::env::var_os("SystemRoot").map(std::path::PathBuf::from)
            .ok_or_else(|| io::Error::other("missing SystemRoot"))?.join("System32/curl.exe"));
        cmd.creation_flags(0x08000000);
        cmd
    };
    #[cfg(not(windows))]
    let mut curl = Command::new("curl");
    log::info!("Downloading blivveries' XY 5X GUI v2.5 from GameBanana");
    let status = curl.args(["-q", "--fail", "--silent", "--location", "--proto", "=https",
            "--proto-redir", "=https", "--connect-timeout", "10", "--max-time", "180",
            "--max-filesize", &SIZE.to_string(), "https://gamebanana.com/dl/1429048"])
        .stdin(Stdio::null()).stdout(out).stderr(Stdio::null()).status()?;
    if !status.success() {
        return Err(io::Error::other(format!("curl {status}")));
    }
    verify(part)
}

fn verify(path: &Path) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    if file.metadata()?.len() != SIZE || io::copy(&mut file, &mut hash)? != SIZE
        || format!("{:x}", hash.finalize()) != HASH
    {
        return Err(io::Error::other("invalid XY 5X GUI v2.5 archive"));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn leaves_existing_pack_alone_and_rejects_partial_download() {
    let dir = std::env::temp_dir().join(format!("xy-pack-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join(NAME);
    fs::write(&file, b"local").unwrap();
    install(&dir).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"local");
    assert!(verify(&file).is_err());
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
