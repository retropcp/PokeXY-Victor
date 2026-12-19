// The player supplies the XY 5X GUI archive. Index names once. Never extract
// archive paths to disk. PNG decoding stays on the regular texture workers.
type GuiArchive = Arc<Mutex<zip::ZipArchive<std::io::Cursor<Vec<u8>>>>>;
const GUI_ZIP: &str = "pokemon_xy_5x_gui_v25.zip";
const GUI_FILE_LIMIT: u64 = 16 * 1024 * 1024;

impl Pack {
    pub fn open_with_gui(dir: &Path, data: &Path, enabled: bool) -> Option<Self> {
        let custom = Self::open(dir);
        if !enabled { return custom; }
        let path = data.join("textures").join(GUI_ZIP);
        let mut pack = custom.unwrap_or_else(|| Self { hashing: Hashing::Rows, materials: HashMap::new() });
        match gui_archive(&path) {
            Ok(mut archive) => {
                let before = pack.materials.len();
                let mut entries = Vec::new();
                for index in 0..archive.len() {
                    let Ok(entry) = archive.by_index_raw(index) else { continue };
                    let name = entry.name();
                    let Some(file) = name.rsplit('/').next() else { continue };
                    let Some((stem, extension)) = file.rsplit_once('.') else { continue };
                    if !extension.eq_ignore_ascii_case("png") { continue; }
                    if let Some(hash) = name_hash(stem) {
                        entries.push((index, hash, PathBuf::from(file)));
                    }
                }
                let archive = Arc::new(Mutex::new(archive));
                for (index, hash, path) in entries {
                    pack.materials.entry(hash).or_insert_with(|| Arc::new(Material {
                        hash, path, archive: Some((archive.clone(), index)), flipped: false,
                        state: Mutex::new(State::OnDisk),
                    }));
                }
                log::info!("Better Textures loaded {} XY 5X GUI replacements from {}", pack.materials.len() - before, path.display());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound =>
                log::info!("Better Textures is on, optional pack absent at {}", path.display()),
            Err(error) => log::warn!("Cannot load {}: {error}", path.display()),
        }
        (!pack.materials.is_empty()).then_some(pack)
    }
}

fn gui_archive(path: &Path) -> std::io::Result<zip::ZipArchive<std::io::Cursor<Vec<u8>>>> {
    use std::io::{Error, ErrorKind, Read};
    const MAX: u64 = 128 * 1024 * 1024;
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err(Error::new(ErrorKind::InvalidData, "GUI archive exceeds 128 MiB"));
    }
    let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))?;
    if archive.len() > 16384 {
        return Err(Error::new(ErrorKind::InvalidData, "too many GUI files"));
    }
    Ok(archive)
}

fn gui_png(archive: &GuiArchive, index: usize, kept: u32) -> Result<Picture, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    {
        let mut zip = archive.lock().unwrap_or_else(|e| e.into_inner());
        let file = zip.by_index(index).map_err(|e| e.to_string())?;
        if file.size() > GUI_FILE_LIMIT { return Err("GUI image too large".into()); }
        file.take(GUI_FILE_LIMIT + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    }
    if bytes.len() as u64 > GUI_FILE_LIMIT { return Err("GUI image too large".into()); }
    decode_picture(std::io::Cursor::new(bytes), false, kept)
}

#[cfg(test)]
#[test]
fn victor_better_textures_respects_toggle_and_custom_priority() {
    use std::io::Write;
    let root = std::env::temp_dir().join(format!("xy-gui-{}", std::process::id()));
    let custom = root.join("custom");
    std::fs::create_dir_all(root.join("textures")).unwrap();
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&[3, 4, 5, 255]).unwrap();
    }
    let path = root.join("textures").join(GUI_ZIP);
    let name = "tex1_8x8_000000000000ABCD_13_mip0.png";
    {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file(format!("5X HUD/bag/{name}"), zip::write::FileOptions::default()).unwrap();
        zip.write_all(&png).unwrap();
        zip.finish().unwrap();
    }
    assert!(Pack::open_with_gui(&custom, &root, false).is_none());
    let pack = Pack::open_with_gui(&custom, &root, true).unwrap();
    let (source, index) = pack.materials[&0xabcd].archive.as_ref().unwrap();
    assert_eq!(gui_png(source, *index, 4096).unwrap().texels, [3, 4, 5, 255]);
    std::fs::create_dir_all(&custom).unwrap();
    std::fs::write(custom.join(name), &png).unwrap();
    assert!(Pack::open_with_gui(&custom, &root, true).unwrap().materials[&0xabcd].archive.is_none());
    std::fs::write(path, b"broken").unwrap();
    assert!(Pack::open_with_gui(&custom, &root, true).unwrap().materials.contains_key(&0xabcd));
    std::fs::remove_dir_all(root).unwrap();
}
