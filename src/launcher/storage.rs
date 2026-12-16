use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const X_ID: u64 = 0x0004_0000_0005_5D00;
const Y_ID: u64 = 0x0004_0000_0005_5E00;
const GAME_EXTS: [&str; 4] = ["3ds", "cci", "cxi", "cia"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation {
    Import,
    Export,
    Backup,
    Restore,
    Backups,
}

#[derive(Clone, Debug)]
pub struct BackupEntry {
    pub dir: PathBuf,
    pub label: String,
    pub display_path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SetupPhase {
    Copying { done: u64, total: u64 },
    Done(PathBuf),
    Failed(String),
}

pub struct SetupJob {
    state: Arc<Mutex<SetupPhase>>,
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

impl SetupJob {
    pub fn start(source: PathBuf, extracted: PathBuf) -> Self {
        let state = Arc::new(Mutex::new(SetupPhase::Copying { done: 0, total: 1 }));
        let done = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(1));
        let cancel = Arc::new(AtomicBool::new(false));
        let (st, dn, tot, stop) = (state.clone(), done.clone(), total.clone(), cancel.clone());
        std::thread::spawn(move || {
            let res = run_setup(&source, &extracted, &dn, &tot, &stop);
            if let Ok(mut s) = st.lock() {
                *s = match res {
                    Ok(()) => SetupPhase::Done(extracted),
                    Err(e) => SetupPhase::Failed(e),
                };
            }
        });
        Self { state, done, total, cancel }
    }

    pub fn phase(&self) -> SetupPhase {
        let phase = self.state.lock().map(|s| s.clone()).unwrap_or_else(|_| SetupPhase::Failed("Lost track of setup.".into()));
        match phase {
            SetupPhase::Copying { .. } => SetupPhase::Copying {
                done: self.done.load(Ordering::Relaxed),
                total: self.total.load(Ordering::Relaxed).max(1),
            },
            other => other,
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn is_v15(id: u64, version: u16) -> bool {
    matches!((id, version), (X_ID, 5232) | (Y_ID, 5216))
}

fn collect_candidates(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name != "cache" && !name.starts_with('.') {
                collect_candidates(&p, depth + 1, out);
            }
        } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| GAME_EXTS.contains(&e.to_ascii_lowercase().as_str())) {
            out.push(p);
        }
    }
}

fn run_setup(
    source: &Path,
    extracted: &Path,
    done: &AtomicU64,
    total: &AtomicU64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if source == extracted || source.starts_with(extracted) {
        return Ok(());
    }
    let mut files = Vec::new();
    collect_candidates(source, 0, &mut files);
    if files.is_empty() {
        return Err("No .3ds, .cci, .cxi or .cia files found in that folder.".into());
    }

    struct FoundTitle {
        id: u64,
        base: PathBuf,
        update: Option<(u16, PathBuf)>,
        dlc: Vec<PathBuf>,
    }

    let mut bases: Vec<FoundTitle> = Vec::new();
    let mut updates: Vec<(u64, u16, PathBuf)> = Vec::new();
    let mut dlcs: Vec<(u64, PathBuf)> = Vec::new();
    let mut encrypted = false;

    for path in &files {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("cia")) {
            if let Ok(img) = zakuro_fs::RomImage::open(path) {
                if let Ok(cia) = zakuro_fs::Cia::read(img.data()) {
                    let kind = cia.kind();
                    if kind != zakuro_fs::TitleKind::Game {
                        if cia.contents.iter().any(|c| c.offset.is_some() && c.encrypted()) {
                            encrypted = true;
                            continue;
                        }
                        if kind == zakuro_fs::TitleKind::Update {
                            updates.push((cia.title_id, cia.version, path.clone()));
                        } else if kind == zakuro_fs::TitleKind::Dlc {
                            dlcs.push((cia.title_id, path.clone()));
                        }
                        continue;
                    }
                }
            }
        }
        match zakuro_fs::Title::load(path) {
            Ok(title) => {
                let id = title.program_id();
                if id == X_ID || id == Y_ID {
                    if !bases.iter().any(|b| b.id == id) {
                        bases.push(FoundTitle { id, base: path.clone(), update: None, dlc: Vec::new() });
                    }
                }
            }
            Err(zakuro_fs::FsError::Encrypted(_)) | Err(zakuro_fs::FsError::EncryptedCia) => {
                encrypted = true;
            }
            Err(_) => {}
        }
    }

    for base in &mut bases {
        for (tid, ver, p) in &updates {
            if (*tid & 0xFFFF_FFFF) == (base.id & 0xFFFF_FFFF) {
                if base.update.as_ref().is_none_or(|(v, _)| *ver > *v) {
                    base.update = Some((*ver, p.clone()));
                }
            }
        }
        for (tid, p) in &dlcs {
            if (*tid & 0xFFFF_FFFF) == (base.id & 0xFFFF_FFFF) {
                base.dlc.push(p.clone());
            }
        }
    }

    let valid: Vec<_> = bases
        .into_iter()
        .filter(|b| b.update.as_ref().is_some_and(|(v, _)| is_v15(b.id, *v)))
        .collect();

    if valid.is_empty() {
        if encrypted {
            return Err("Encrypted dump detected. PokeXY-Victor needs a decrypted Pokémon X or Y base image and decrypted v1.5 update.".into());
        }
        return Err("Needs a decrypted Pokémon X or Y image (.3ds, .cci, .cxi, .cia) and its matching v1.5 update (.cia).".into());
    }

    let mut copies: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut sum: u64 = 0;
    for entry in &valid {
        let folder = extracted.join(format!("{:016X}", entry.id));
        let mut push_file = |src: &Path| {
            if let Some(name) = src.file_name() {
                sum += fs::metadata(src).map_or(0, |m| m.len());
                copies.push((src.to_path_buf(), folder.join(name)));
            }
        };
        push_file(&entry.base);
        if let Some((_, up)) = &entry.update {
            push_file(up);
        }
        for d in &entry.dlc {
            push_file(d);
        }
    }
    total.store(sum.max(1), Ordering::Relaxed);
    done.store(0, Ordering::Relaxed);

    fs::create_dir_all(extracted).map_err(|e| e.to_string())?;
    let mut copied_bytes: u64 = 0;
    for (src, dst) in copies {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = dst.with_extension("part");
        copy_with_progress(&src, &tmp, &mut copied_bytes, done, cancel)?;
        fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn copy_with_progress(
    src: &Path,
    dst: &Path,
    acc: &mut u64,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    use io::{Read, Write};
    let mut input = fs::File::open(src).map_err(|e| format!("Couldn't open {}: {e}", src.display()))?;
    let mut output = fs::File::create(dst).map_err(|e| format!("Couldn't write {}: {e}", dst.display()))?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(output);
            let _ = fs::remove_file(dst);
            return Err("Cancelled.".into());
        }
        let n = input.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        *acc += n as u64;
        done.store(*acc, Ordering::Relaxed);
    }
    output.flush().map_err(|e| e.to_string())
}

fn stamp() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis().to_string()
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn copy_contents(from: &Path, to: &Path) -> io::Result<usize> {
    let mut count = 0;
    for item in fs::read_dir(from)? {
        let item = item?;
        let kind = item.file_type()?;
        let dest = to.join(item.file_name());
        if kind.is_dir() {
            fs::create_dir(&dest)?;
            count += copy_contents(&item.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(item.path(), dest)?;
            count += 1;
        } else {
            return Err(invalid("Links and special files are not supported."));
        }
    }
    Ok(count)
}

fn install(source: &Path, dest: &Path, backups: &Path) -> io::Result<()> {
    let parent = dest.parent().ok_or_else(|| invalid("Missing parent directory."))?;
    fs::create_dir_all(parent)?;
    let source = source.canonicalize()?;
    let parent = parent.canonicalize()?;
    if parent.starts_with(&source) || (dest.exists() && source.starts_with(dest.canonicalize()?)) {
        return Err(invalid("Choose a separate source folder."));
    }
    let stamp = stamp();
    let stage = parent.join(format!(".victor-import-{stamp}"));
    fs::create_dir(&stage)?;
    if copy_contents(&source, &stage)? == 0 {
        let _ = fs::remove_dir_all(&stage);
        return Err(invalid("The folder is empty."));
    }
    let old = backups.join(format!("backup-{stamp}"));
    let replacing = dest.exists();
    if replacing {
        fs::create_dir_all(backups)?;
        if old.exists() {
            let _ = fs::remove_dir_all(&stage);
            return Err(invalid("Backup already exists."));
        }
        fs::rename(dest, &old)?;
    }
    if let Err(e) = fs::rename(&stage, dest) {
        if replacing {
            let _ = fs::rename(old, dest);
        }
        return Err(e);
    }
    Ok(())
}

pub fn savedata_dir(root: &Path, id: u64) -> PathBuf {
    root.join("save/savedata").join(format!("{id:016X}"))
}

pub fn backups_dir(root: &Path, id: u64) -> PathBuf {
    root.join("save/backups").join(format!("{id:016X}"))
}

pub fn tree_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut sum = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            sum += tree_size(&entry.path());
        }
    }
    sum
}

pub fn extracted_size_bytes(root: &Path) -> u64 {
    tree_size(&root.join("extracted"))
}

pub fn delete_game_files(root: &Path) -> io::Result<()> {
    let extracted = root.join("extracted");
    if extracted.exists() {
        fs::remove_dir_all(&extracted)?;
    }
    Ok(())
}

pub fn fmt_time(t: SystemTime) -> String {
    let secs = t.elapsed().map_or(0, |d| d.as_secs());
    match secs {
        0..60 => "Saved just now".into(),
        60..3600 => format!("Saved {} min ago", secs / 60),
        3600..86400 => format!("Saved {} h ago", secs / 3600),
        _ => format!("Saved {} days ago", secs / 86400),
    }
}

pub fn fmt_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn save_stats(root: Option<&Path>, id: u64) -> (String, u64) {
    let Some(base) = root else { return ("No save yet".into(), 0) };
    let dir = savedata_dir(base, id);
    let mut latest: Option<SystemTime> = None;
    let mut bytes = 0u64;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    bytes += meta.len();
                    if let Ok(m) = meta.modified() {
                        latest = Some(latest.map_or(m, |prev| prev.max(m)));
                    }
                }
            }
        }
    }
    match latest {
        None => ("No save yet".into(), 0),
        Some(t) => (fmt_time(t), bytes),
    }
}

pub fn list_backups(root: &Path, id: u64) -> Vec<BackupEntry> {
    let dir = backups_dir(root, id);
    let Ok(entries) = fs::read_dir(&dir) else { return Vec::new() };
    let mut list: Vec<(SystemTime, BackupEntry)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
        let name = entry.file_name().to_string_lossy().into_owned();
        let label = modified.elapsed().map_or_else(
            |_| name.clone(),
            |d| {
                let s = d.as_secs();
                if s < 60 { "Just now".into() }
                else if s < 3600 { format!("{} min ago", s / 60) }
                else if s < 86400 { format!("{} h ago", s / 3600) }
                else { format!("{} days ago", s / 86400) }
            },
        );
        list.push((
            modified,
            BackupEntry {
                display_path: format!("save/backups/{id:016X}/{name}"),
                dir: p,
                label,
            },
        ));
    }
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list.into_iter().map(|(_, entry)| entry).collect()
}

pub fn restore_backup(root: &Path, id: u64, backup_dir: &Path) -> io::Result<String> {
    let saves = savedata_dir(root, id);
    let backups = backups_dir(root, id);
    install(backup_dir, &saves, &backups)?;
    Ok("Backup restored. The save it replaced is now a backup too.".into())
}

pub fn font_status(root: Option<&Path>) -> (bool, bool) {
    let Some(root) = root else { return (false, false) };
    let text = root.join("sysdata/shared_font.bin").is_file()
        || fs::read_dir(root.join("fonts")).is_ok_and(|mut d| d.any(|e| e.is_ok()));
    (text, false)
}

pub fn import_fonts(root: &Path, files: &[PathBuf]) -> io::Result<String> {
    let fonts_dir = root.join("fonts");
    fs::create_dir_all(&fonts_dir)?;
    let mut count = 0usize;
    for src in files {
        let Some(name) = src.file_name() else { continue };
        let name_str = name.to_string_lossy();
        let lower = name_str.to_ascii_lowercase();
        if lower.contains("shared_font") || lower.ends_with(".bin") {
            let sysdata = root.join("sysdata");
            fs::create_dir_all(&sysdata)?;
            fs::copy(src, sysdata.join("shared_font.bin"))?;
        }
        fs::copy(src, fonts_dir.join(name))?;
        count += 1;
    }
    if count == 0 {
        return Err(invalid("No font files selected."));
    }
    Ok(format!("Imported {count} font file(s)."))
}

pub fn remove_fonts(root: &Path) {
    let _ = fs::remove_dir_all(root.join("fonts"));
    let _ = fs::remove_file(root.join("sysdata/shared_font.bin"));
}

pub fn save_logs_to(root: &Path, dest_parent: &Path) -> io::Result<PathBuf> {
    let dst = dest_parent.join(format!("PokeXY-Victor-logs-{}", stamp()));
    fs::create_dir_all(&dst)?;
    let mut copied = 0usize;
    for file in ["victor.log", "victor.previous.log"] {
        let src = root.join("logs").join(file);
        if src.is_file() {
            fs::copy(src, dst.join(file))?;
            copied += 1;
        }
    }
    let ini = root.join("settings.toml");
    if ini.is_file() {
        fs::copy(ini, dst.join("settings.toml"))?;
        copied += 1;
    }
    if copied == 0 {
        return Err(invalid("No log files found yet."));
    }
    Ok(dst)
}

fn export_zip(saves: &Path, out: &Path) -> io::Result<()> {
    let (Some(parent), Some(name)) = (saves.parent(), saves.file_name()) else {
        return Err(invalid("No save folder to export."));
    };
    let _ = fs::remove_file(out);
    let mut cmd = std::process::Command::new("tar");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd.arg("-a").arg("-c").arg("-f").arg(out).arg("-C").arg(parent).arg(name).status()?;
    if !status.success() {
        return Err(invalid("tar could not create the .zip archive."));
    }
    Ok(())
}

pub fn run(op: Operation, root: &Path, id: u64) -> io::Result<Option<String>> {
    let key = format!("{id:016X}");
    let saves = savedata_dir(root, id);
    let backups = backups_dir(root, id);
    let dialog = rfd::FileDialog::new();
    let message = match op {
        Operation::Backup => {
            if !saves.is_dir() {
                return Err(invalid("No save yet to back up."));
            }
            let target = backups.join(format!("backup-{}", stamp()));
            install(&saves, &target, &backups)?;
            format!("Saved a backup in {}", target.display())
        }
        Operation::Export => {
            if !saves.is_dir() {
                return Err(invalid("No save yet to export."));
            }
            let Some(mut out) = dialog
                .set_title("Export save (.zip)")
                .add_filter("Zip", &["zip"])
                .set_file_name("PokeXY-Victor save.zip")
                .save_file()
            else {
                return Ok(None);
            };
            if out.extension().is_none() {
                out.set_extension("zip");
            }
            export_zip(&saves, &out)?;
            format!("Save exported to {}", out.display())
        }
        Operation::Import | Operation::Restore => {
            let dialog = if op == Operation::Restore { dialog.set_directory(&backups) } else { dialog };
            let Some(from) = dialog.set_title("Choose a save folder containing main").pick_folder() else {
                return Ok(None);
            };
            if !from.join("main").is_file() {
                return Err(invalid("Select the save folder containing main."));
            }
            install(&from, &saves, &backups)?;
            "Save imported. Previous data is in Backups.".into()
        }
        Operation::Backups => {
            fs::create_dir_all(&backups)?;
            super::show_folder(&backups);
            return Ok(None);
        }
    };
    Ok(Some(message))
}

#[test]
fn victor_keeps_old_save_and_rejects_nested_copies() {
    let root = std::env::temp_dir().join(format!("victor-test-{}-{}", std::process::id(), stamp()));
    let (a, b, back) = (root.join("a"), root.join("b"), root.join("backup"));
    fs::create_dir_all(&a).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(a.join("main"), b"new").unwrap();
    fs::write(b.join("main"), b"old").unwrap();
    install(&a, &b, &back).unwrap();
    assert_eq!(fs::read(b.join("main")).unwrap(), b"new");
    let old = fs::read_dir(&back).unwrap().next().unwrap().unwrap().path();
    assert_eq!(fs::read(old.join("main")).unwrap(), b"old");
    assert!(install(&a, &a.join("nested"), &back).is_err());
    fs::remove_dir_all(root).unwrap();
}
