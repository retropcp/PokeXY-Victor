// Translate missing ARM/Thumb entry points from the currently mapped code.
// Each native page uses the same host ABI, scheduler and memory as the AOT image.
use crate::memory::Memory;
use recomp3ds::{codegen, discover, image::Segment};
use recomp_abi::{Code, Library};
use sha2::{Digest,Sha256};
use std::{fs, path::Path, process::Command, time::Instant};

#[derive(Default)]
pub(crate) struct Pages {
    active: Vec<(std::path::PathBuf, Library)>,
    // Inactive DLLs are invisible to dispatch until their content key matches
    // the mapped bytes again. Avoid disk/loader work on repeated CRO changes.
    idle: std::collections::VecDeque<(std::path::PathBuf, Library)>,
}

impl Pages {
    pub fn lookup(&self, pc: u32) -> Option<Code> {
        self.active.iter().rev().find_map(|(_,page)| page.lookup(pc))
    }
    pub fn clear(&mut self) {
        self.idle.extend(self.active.drain(..));
        while self.idle.len() > 48 { self.idle.pop_front(); }
    }

    pub fn compile(&mut self, memory:&mut Memory, id:u64, entry:u32) -> Result<(),String> {
        let start=Instant::now();
        let pc=entry & !1;
        let base=pc & !4095;
        if !memory.is_executable(pc) || base >= 0xffff_e000 { return Err("Invalid executable address".into()); }
        let mut bytes=vec![0u8;4096];
        memory.read_bytes(base,&mut bytes);
        if memory.is_executable(base+4096) {
            bytes.resize(8192,0);
            memory.read_bytes(base+4096,&mut bytes[4096..]);
        }
        let root=recomp_abi::library_dir().ok_or("Missing extracted folder")?
            .join("jit").join(format!("{id:016X}"));
        let key=format!("{entry:08X}-{:x}",Sha256::digest(&bytes));
        let dir=root.join(format!("v1-{}-{key}",recomp_abi::GENERATION));
        let output=dir.join(format!("page.{}",std::env::consts::DLL_EXTENSION));
        if let Some(i) = self.idle.iter().position(|(key,_)| key == &output) {
            let page = self.idle.remove(i).unwrap();
            self.active.push(page);
            return Ok(());
        }
        let cached=output.is_file();
        if !cached {
            let program=discover::Program {text:Segment {base,bytes},seeds:vec![(entry,discover::Source::Entry)],slots:None};
            let analysis=discover::analyze(&program);
            if !analysis.functions.values().any(|f|f.labels.contains(&pc) && (f.mode==discover::Mode::Thumb)==(entry & 1 != 0)) {
                return Err(format!("No translatable entry at {entry:08X}"));
            }
            fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
            let sources=codegen::generate(&[codegen::Unit{module:None,program:&program,analysis:&analysis}],&[]);
            let zig=std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("zig")
                .join(if cfg!(windows) {"zig.exe"} else {"zig"});
            #[cfg(test)]
            let zig=std::env::var_os("VICTOR_TEST_ZIG").map(std::path::PathBuf::from).unwrap_or(zig);
            link(&dir,&zig,&sources,&output)?;
        }
        let page=Library::open(&output)?;
        if page.lookup(entry).is_none(){return Err(format!("JIT entry {entry:08X} missing after linking"));}
        self.active.push((output,page));
        log::info!("Native page {entry:08X} {} in {:.1?}",if cached {"loaded"}else{"compiled"},start.elapsed());
        Ok(())
    }
}

fn link(dir:&Path, zig:&Path, files:&[(String,String)], output:&Path)->Result<(),String>{
    let temp=dir.join(format!("build-{}.{}",std::process::id(),std::env::consts::DLL_EXTENSION));
    let mut sources = Vec::new();
    for (name,contents) in files {
        fs::write(dir.join(name),contents).map_err(|e|e.to_string())?;
        if name.ends_with(".c") { sources.push(name); }
    }
    // The slim Windows bundle ships prebuilt CRT objects. Use the AOT linker
    // without hashing the entire compiler again for every missing page.
    let slim = cfg!(windows) && zig.with_file_name("rt/link.rsp").is_file();
    let compile = |inputs: &[&String], dest: &Path| -> Result<(),String> {
        let mut cmd = Command::new(zig);
        recomp3ds::compile::zig_cache(&mut cmd);
        #[cfg(windows)] {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000 | 0x00004000); // hidden, below normal priority
        }
        cmd.current_dir(dir).args(["cc","-O0","-g0","-fno-sanitize=undefined","-ffp-contract=off","-fno-math-errno","-w"]);
        if !cfg!(windows) { cmd.arg("-fPIC"); }
        let result = cmd.arg(if slim { "-c" } else { "-shared" }).args(inputs)
            .arg("-o").arg(dest).output().map_err(|e|format!("Cannot start Zig: {e}"))?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).chars().take(800).collect());
        }
        Ok(())
    };
    if slim {
        let compiler = recomp3ds::compile::Compiler::new(zig, &["cc"]);
        let mut objects = Vec::new();
        for name in sources {
            let object = dir.join(name).with_extension("o");
            compile(&[name], &object)?;
            objects.push(object);
        }
        recomp3ds::compile::shared(&compiler, &objects, &temp)?;
    } else {
        compile(&sources, &temp)?;
    }
    fs::rename(temp,output).map_err(|e|e.to_string())
}
