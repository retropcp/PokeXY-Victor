use std::{fs, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation { Import, Export, Backup, Restore, ToggleMods, InstallMods, Backups }

fn stamp() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis().to_string()
}

fn invalid(message:&str)->io::Error {
    io::Error::new(io::ErrorKind::InvalidInput,message)
}

fn copy_contents(from:&Path,to:&Path)->io::Result<usize>{
    let mut count=0;
    for item in fs::read_dir(from)? {
        let item=item?;
        let kind=item.file_type()?;
        let dest=to.join(item.file_name());
        if kind.is_dir() {
            fs::create_dir(&dest)?;
            count+=copy_contents(&item.path(),&dest)?;
        } else if kind.is_file() {
            fs::copy(item.path(),dest)?;
            count+=1;
        } else { return Err(invalid("Links and special files are not supported.")); }
    }
    Ok(count)
}

// Stage on the destination volume and retain the old tree on every replacement.
fn install(source:&Path,dest:&Path,backups:&Path)->io::Result<()> {
    let parent=dest.parent().ok_or_else(||invalid("Missing parent directory."))?;
    fs::create_dir_all(parent)?;
    let source=source.canonicalize()?;
    let parent=parent.canonicalize()?;
    if parent.starts_with(&source) || (dest.exists() && source.starts_with(dest.canonicalize()?)) {
        return Err(invalid("Choose a separate source folder."));
    }
    let stamp=stamp();
    let stage=parent.join(format!(".victor-import-{stamp}"));
    fs::create_dir(&stage)?;
    if copy_contents(&source,&stage)? == 0 {return Err(invalid("The folder is empty."));}
    let old=backups.join(&stamp);
    let replacing=dest.exists();
    if replacing {
        fs::create_dir_all(backups)?;
        if old.exists(){return Err(invalid("Backup already exists."));}
        fs::rename(dest,&old)?;
    }
    if let Err(e)=fs::rename(&stage,dest) {
        if replacing { fs::rename(old,dest)?; }
        return Err(e);
    }
    Ok(())
}

pub fn disabled(path:&Path)->PathBuf {path.with_extension("disabled")}

pub fn run(op:Operation,root:&Path,id:u64)->io::Result<Option<String>> {
    let key=format!("{id:016X}");
    let saves=root.join("user/savedata").join(&key);
    let backups=root.join("backups").join(&key);
    let mods=zakuro_core::mods::dir(root,id);
    let off=disabled(&mods);
    let dialog=rfd::FileDialog::new();
    let message=match op {
        Operation::Backup | Operation::Export=>{
            let folder=if op==Operation::Export {
                let Some(folder)=dialog.set_title("Export save into a new folder here").pick_folder() else{return Ok(None)};
                folder
            } else {backups.clone()};
            let target=folder.join(format!("Victor-{key}-{}",stamp()));
            install(&saves,&target,&backups)?;
            format!("Saved a copy in {}",target.display())
        }
        Operation::Import | Operation::Restore=>{
            let dialog=if op==Operation::Restore {dialog.set_directory(&backups)} else {dialog};
            let Some(from)=dialog.set_title("Choose a save folder. Current data will be backed up.").pick_folder() else{return Ok(None)};
            if !from.join("main").is_file(){return Err(invalid("Select the save folder containing main."));}
            install(&from,&saves,&backups)?;
            "Save imported. Previous data is in Backups.".into()
        }
        Operation::Backups=>{
            fs::create_dir_all(&backups)?;
            super::show_folder(&backups);
            return Ok(None)
        }
        Operation::ToggleMods=>{
            if off.exists() && mods.exists() {return Err(invalid("Both active and disabled folders exist. Resolve the conflict before switching."));}
            if off.exists(){fs::rename(off,mods)?;"Mods enabled.".into()}
            else {fs::rename(mods,off)?;"Mods disabled.".into()}
        }
        Operation::InstallMods=>{
            let Some(from)=dialog.set_title("Select a mod folder containing romfs or textures").pick_folder() else{return Ok(None)};
            if !from.join("romfs").is_dir() && !from.join("textures").is_dir(){return Err(invalid("Expected a romfs or textures folder."));}
            if off.exists(){return Err(invalid("Enable the current mods first."));}
            install(&from,&mods,&root.join("mod-backups").join(key))?;
            "Mod set installed. The previous set was backed up. Recompile if code changed.".into()
        }
    };
    Ok(Some(message))
}

#[test]
fn victor_keeps_old_save_and_rejects_nested_copies(){
    let root=std::env::temp_dir().join(format!("victor-test-{}-{}",std::process::id(),stamp()));
    let (a,b,back)=(root.join("a"),root.join("b"),root.join("backup"));
    fs::create_dir_all(&a).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(a.join("main"),b"new").unwrap();
    fs::write(b.join("main"),b"old").unwrap();
    install(&a,&b,&back).unwrap();
    assert_eq!(fs::read(b.join("main")).unwrap(),b"new");
    let old=fs::read_dir(&back).unwrap().next().unwrap().unwrap().path();
    assert_eq!(fs::read(old.join("main")).unwrap(),b"old");
    assert!(install(&a,&a.join("nested"),&back).is_err());
    fs::remove_dir_all(root).unwrap();
}
