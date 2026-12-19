// Known executable entry points, verified against both mapped pages before
// adding them to the static discovery pass. No game bytes are bundled.
pub fn xy_entries(program: &mut Program, title: u64) -> usize {
    let mut candidates = include_str!("xy_entries.txt").to_owned();
    // Learn local misses on the next rebuild. Read directory names only,
    // never a library or generated code. Validate against the current image.
    let dir = abi::library_dir().map(|root| root.join("jit").join(format!("{title:016X}")));
    let prefix = format!("v1-{}-", abi::GENERATION);
    if let Some(entries) = dir.and_then(|p| std::fs::read_dir(p).ok()) {
        for entry in entries.take(512).flatten() {
            let name = entry.file_name();
            let Some((pc, digest)) = name.to_str().and_then(|n| n.strip_prefix(&prefix))
                .and_then(|n| n.split_once('-')) else { continue };
            if pc.len() != 8 || digest.len() != 64 ||
                !pc.bytes().chain(digest.bytes()).all(|b| b.is_ascii_hexdigit()) { continue; }
            candidates.push_str(&format!("\n{digest} {pc}"));
        }
    }
    xy_verified_entries(program, &candidates)
}

pub fn xy_verified_entries(program: &mut Program, candidates: &str) -> usize {
    use sha2::{Digest, Sha256};
    let mut found = std::collections::BTreeSet::new();
    for row in candidates.lines() {
        let mut parts = row.split_whitespace();
        let Some(expected) = parts.next() else { continue };
        let mut checked = None;
        for pc in parts.filter_map(|s| u32::from_str_radix(s, 16).ok()) {
            if pc & 3 == 2 || found.contains(&pc) { continue; }
            let base = pc & !4095;
            if checked != Some(base) {
                let Some(start) = base.checked_sub(program.text.base) else { continue };
                let start = start as usize;
                let Some(bytes) = program.text.bytes.get(start..start + 8192) else { continue };
                if format!("{:x}", Sha256::digest(bytes)) != expected { continue; }
                checked = Some(base);
            }
            found.insert(pc);
        }
    }
    program.seeds.extend(found.iter().map(|&pc| (pc, Source::Hint)));
    found.len()
}

// Specialize the translated app loop before C compilation. Validate the
// instruction sequence as a group, including register allocation. A revision
// with a different layout retains its original implementation.
pub fn xy_schedule(files: &mut [(String,String)]) -> bool {
    const SITES: &[(u32, &str, &str)] = &[
        (0, "E3500000", "if (mem_read32(ctx, 0x01F00114u) == 0x58594454u) reg0_ = !(mem_read32(ctx, 0x01F00110u) & (reg0_ ? 1u : 2u));"),
        (0xc, "E2300001", "if (mem_read32(ctx, 0x01F00114u) == 0x58594454u) reg0_ = 1u;"),
        (0x1bc, "E2661000", "if (mem_read32(ctx, 0x01F00114u) == 0x58594454u) reg0_ = 0u;"),
        (0x2d0, "E5D001EC", "if (mem_read32(ctx, 0x01F00114u) == 0x58594454u) reg7_ = (uint32_t)(vfp_from_s(mem_read32(ctx, 0x01F00100u)) * 1000000.0f + 0.5f);"),
    ];
    let mut candidate = None;
    for (index,(name,source)) in files.iter().enumerate() {
        if !name.starts_with("code") || !source.contains(" E5D4000D */") { continue; }
        for (at, _) in source.match_indices(" E5D4000D */") {
            let Some(site) = at.checked_sub(8).and_then(|i| source.get(i..at))
                .and_then(|s| u32::from_str_radix(s,16).ok()) else { continue };
            if !(0x100000..0x200000).contains(&site) { continue; }
            let base = site + 4;
            let Some(body) = source.get(at..(at+48000).min(source.len())) else { continue };
            // Check the load feeding each patched instruction, not merely a
            // matching register somewhere else in the translation unit.
            let loads = ["E5D4000D", "E5D4000E", "E5D4000D", "159F7054"];
            let mut edits = Vec::new();
            for (&(offset, opcode, code), load) in SITES.iter().zip(loads) {
                let marker = format!("/* {:08X} {opcode} */",base + offset);
                let Some(pos) = body.find(&marker) else { break };
                let Some((_, load_body)) = body[..pos].rsplit_once(&format!(" {load} */")) else { break };
                let assignment = if offset == 0x2d0 { "reg7_ = v;" } else { "reg0_ = v;" };
                if load_body.contains("/*") || !load_body.contains(assignment) { break; }
                edits.push((at+pos+marker.len(),code));
            }
            if edits.len() != SITES.len() { continue; }
            if candidate.is_some() { return false; }
            candidate = Some((index, edits));
        }
    }
    let Some((index, edits)) = candidate else { return false };
    for (pos, code) in edits.into_iter().rev() {
        files[index].1.insert_str(pos, &format!("\n    {code}"));
    }
    true
}

// Specialize the game's joint palette and camera submission routines together.
// An unfamiliar revision must retain the unmodified animation path.
pub fn xy_visual(files: &mut [(String, String)]) -> bool {
    fn locate(files: &[(String, String)], entry: &str, guards: &[&str]) -> Option<usize> {
        let signature = format!("uint32_t f_{entry}(Context *ctx) {{");
        let mut found = None;
        for (i, (name, source)) in files.iter().enumerate() {
            if !name.starts_with("code") { continue; }
            let Some((_, tail)) = source.split_once(&signature) else { continue };
            let (body, _) = tail.split_once("\n}")?;
            if found.replace(i).is_some() || !source.starts_with("#include \"recomp.h\"\n") ||
                !guards.iter().all(|&marker| body.matches(marker).count() == 1) {
                return None;
            }
        }
        found
    }

    // Both palette branches have 0x3c0 bytes of stack scratch. Stage one
    // sampled joint in the other branch's area before the original math.
    let Some(palette) = locate(files, "0048D31C", &[
        "/* 0048D31C E92D5FFF */", "/* 0048D320 E24DDE7A */",
        "/* 0048D390 E5971014 */", "/* 0048D3B4 E28C202C */",
        "/* 0048D3B8 EBF41C82 */", "CALL_RETURNING(f_001945C8, 0x0048D3BCu);",
        "/* 0048D4AC C28D3D0F */", "/* 0048D4B8 E5971014 */",
        "/* 0048D4D0 E081120C */", "/* 0048D4D4 E2814024 */",
        "/* 0048D4D8 EC910A08 */", "/* 0048D614 EBF43210 */",
        "uint32_t reg13_ = ctx->r[13];", "uint32_t reg7_ = ctx->r[7];",
    ]) else { return false };
    let Some(_) = locate(files, "00380084", &[
        "/* 00380230 E28810BC */", "/* 0038023C EBF86706 */",
        "/* 0038025C E288108C */", "/* 00380270 EBF866F9 */",
    ]) else { return false };
    let Some(pack) = locate(files, "00199E5C", &[
        "/* 00199E5C ECB10A0C */", "reg1_ = base + 0x30u;",
        "/* 00199E60 E5802004 */", "/* 00199E94 E12FFF1E */",
        "uint32_t reg14_ = ctx->r[14];",
    ]) else { return false };

    let edits = [
        ("/* 0048D3B8 EBF41C82 */", "reg1_ = xy_joint(ctx, reg1_, reg7_, 1, reg13_ + 0x3c0u);"),
        ("/* 0048D4D4 E2814024 */", "reg1_ = xy_joint(ctx, reg1_, reg7_, 2, reg13_);"),
    ];
    if edits.iter().any(|&(mark, _)| files[palette].1.matches(mark).count() != 1) { return false; }
    let source = &files[pack].1;
    let first = "/* 00199E60 E5802004 */";
    let last = "/* 00199E94 E12FFF1E */";
    if source.matches(first).count() != 1 || source.matches(last).count() != 1 { return false; }
    let start = source.find(first).unwrap();
    let end = source.find(last).unwrap();
    if start >= end { return false; }
    let mut stores = source[start..end].to_owned();
    for i in 0..12 {
        let arg = format!("p + 0u, vfp{i}_);");
        if stores.matches(&arg).count() != 1 { return false; }
        stores = stores.replace(&arg, &format!("p + 0u, xy_words[{i}]);"));
    }

    // Leave the VFP registers and original model data intact. Only the
    // verified view, world and rigid joint call sites use the sampled values.
    let block = r#"uint32_t xy_words[] = {vfp0_,vfp1_,vfp2_,vfp3_,vfp4_,vfp5_,vfp6_,vfp7_,vfp8_,vfp9_,vfp10_,vfp11_};
    if (reg14_ == 0x00380240u || reg14_ == 0x00380274u || reg14_ == 0x0048D618u) {
        XYTransform xy_key;
        memcpy(&xy_key, xy_words, 48);
        const XYTransform *xy_draw = xy_sample(ctx,reg1_-48u,0,reg14_,&xy_key);
        if (xy_draw) memcpy(xy_words,xy_draw,48);
    }
    "#;
    files[pack].1.replace_range(start..end, &format!("{block}{stores}"));
    for (mark, code) in edits {
        let pos = files[palette].1.find(mark).unwrap() + mark.len();
        files[palette].1.insert_str(pos, &format!("\n    {code}"));
    }
    for i in [palette, pack] {
        files[i].1.insert_str("#include \"recomp.h\"\n".len(), include_str!("visual.h"));
    }
    true
}

// Fingerprint code after update/mod resolution. Assets and user saves never
// enter this key. Discovery inputs include both learned and bundled entries.
pub fn xy_input_key(rom: &Path, mods: Mods<'_>, compiler: &compile::Compiler, stamp: &str) -> Option<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let title = Title::load(rom).ok()?;
    let id = title.program_id();
    let mut programs = crate::programs(&title, mods).ok()?;
    xy_entries(&mut programs.first_mut()?.1, id);
    let mut hash = Sha256::new();
    hash.update(stamp.as_bytes());
    hash.update(id.to_le_bytes());
    hash.update(format!("{:?}", compiler.leading).as_bytes());
    let mut tool = std::fs::File::open(&compiler.program).ok()?;
    let mut tool_hash = Sha256::new();
    std::io::copy(&mut tool, &mut tool_hash).ok()?;
    hash.update(tool_hash.finalize());
    hash.update(format!("{:?}", hints(id)).as_bytes());
    for (name, program) in programs {
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update(program.text.base.to_le_bytes());
        hash.update(Sha256::digest(&program.text.bytes));
        hash.update(Sha256::digest(format!("{:?} {:?}", program.seeds, program.slots).as_bytes()));
    }
    Some(hash.finalize().to_vec())
}
