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

include!("scene.rs");

// Specialize the translated app loop before C compilation. Validate the
// instruction sequence as a group, including register allocation. A revision
// with a different layout retains its original implementation.
pub fn xy_schedule(files: &mut [(String,String)]) -> bool {
    // Reshiban's XY FPS switch (28C61A85 00000000) clears loop+0xD.
    // Override both verified loads instead of writing a fixed heap address.
    // Every host tick can draw, but the update at +0x58 consumes a whole
    // gameplay tick regardless of the float written later in this function.
    const SITES: &[(u32, &str, &str)] = &[
        (0, "E3500000", "if (mem_read32(ctx, 0x01F00114u) == 0x58594454u) reg0_ = 0u;"),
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
            let loads = ["E5D4000D", "E5D4000D", "159F7054"];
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
            // At the unconditional update branch divert only the extra 60 Hz
            // pass to the game's existing secondary path. Validate the local
            // labels and register allocation before changing any source.
            let jump = format!("/* {:08X} EA000005 */", base + 0x3c);
            let secondary = format!("L_{:08X}", base + 0x40);
            let update = format!("L_{:08X}", base + 0x58);
            let Some(pos) = body.find(&jump) else { continue };
            let Some(prefix) = body.get(..pos) else { continue };
            let Some(branch) = body.get(pos+jump.len()..edits[1].0-at) else { continue };
            if !prefix.contains("reg6_ = r;") ||
                !prefix.contains(&format!("goto {secondary};")) ||
                !branch.trim_start().starts_with(&format!("goto {update};")) ||
                !branch.contains(&format!("{secondary}:")) ||
                !branch.contains(&format!("{update}:")) { continue; }
            let guard = format!("if (mem_read32(ctx, 0x01F00114u) == 0x58594454u && mem_read32(ctx, 0x01F0010Cu) == 60u && !(mem_read32(ctx, 0x01F00110u) & 1u)) {{ reg6_ = 0u; goto {secondary}; }}");
            let mut edits: Vec<_> = edits.into_iter().map(|(at, code)| (at, code.to_owned())).collect();
            edits.insert(1, (at + pos + jump.len(), guard));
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
    // Only base X retains the old pose interpolation. Never silently
    // substitute it for failed native camera hooks on the updated layout.
    install_visual(files, 0x48B898, 0x37EEE0, 0x199C2C, 0x194398)
}

fn install_visual(files: &mut [(String, String)], joints: u32, view: u32, packer: u32, multiply: u32) -> bool {
    fn locate(files: &[(String, String)], entry: u32, guards: &[&str]) -> Option<usize> {
        let signature = format!("uint32_t f_{entry:08X}(Context *ctx) {{");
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
    let mark = |pc: u32, op: u32| format!("/* {pc:08X} {op:08X} */");
    let call = |pc: u32, dest: u32| format!("CALL_RETURNING(f_{dest:08X}, 0x{:08X}u);", pc+4);
    let skinned = mark(joints+0x9c, 0xeb000000 | ((multiply.wrapping_sub(joints+0xa4) >> 2) & 0xffffff));
    let rigid = mark(joints+0x1b8, 0xe2814024);
    let Some(palette) = locate(files, joints, &[
        &mark(joints, 0xe92d5fff), &mark(joints+4, 0xe24dde7a),
        &mark(joints+0x74, 0xe5971014), &mark(joints+0x90, 0xe0811202),
        &mark(joints+0x98, 0xe28c202c), &skinned, &call(joints+0x9c, multiply),
        &mark(joints+0x190, 0xc28d3d0f), &mark(joints+0x19c, 0xe5971014),
        &mark(joints+0x1b4, 0xe081120c), &rigid, &mark(joints+0x1bc, 0xec910a08),
        &call(joints+0x2f8, packer),
        "uint32_t reg13_ = ctx->r[13];", "uint32_t reg7_ = ctx->r[7];",
    ]) else { return false };
    let Some(_) = locate(files, view, &[
        &mark(view+0x1ac, 0xe28810bc), &call(view+0x1b8, packer),
        &mark(view+0x1d8, 0xe288108c), &call(view+0x1ec, packer),
    ]) else { return false };
    let first = mark(packer+4, 0xe5802004);
    let last = mark(packer+0x38, 0xe12fff1e);
    let Some(pack) = locate(files, packer, &[
        &mark(packer, 0xecb10a0c), "reg1_ = base + 0x30u;", &first, &last,
        "uint32_t reg14_ = ctx->r[14];",
    ]) else { return false };
    let edits = [
        (skinned.as_str(), "reg1_ = xy_joint(ctx, reg1_, reg7_, 1, reg13_ + 0x3c0u);"),
        (rigid.as_str(), "reg1_ = xy_joint(ctx, reg1_, reg7_, 2, reg13_);"),
    ];
    let (first,last) = (first.as_str(),last.as_str());
    if edits.iter().any(|&(mark, _)| files[palette].1.matches(mark).count() != 1) { return false; }
    let source = &files[pack].1;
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
    if (reg14_ == VIEW_RETURN || reg14_ == WORLD_RETURN || reg14_ == JOINT_RETURN) {
        XYTransform xy_key;
        memcpy(&xy_key, xy_words, 48);
        const XYTransform *xy_draw = xy_sample(ctx,reg1_-48u,0,reg14_,&xy_key);
        if (xy_draw) memcpy(xy_words,xy_draw,48);
    }
    "#.replace("VIEW_RETURN", &format!("0x{:08X}u", view+0x1bc))
       .replace("WORLD_RETURN", &format!("0x{:08X}u", view+0x1f0))
       .replace("JOINT_RETURN", &format!("0x{:08X}u", joints+0x2fc));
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
