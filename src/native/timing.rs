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

// Apply only to complete, uniquely matched functions. AOT register allocation
// and module indices can change between updates and between X and Y.
pub fn xy_motion(files: &mut [(String, String)], field: Option<usize>) -> bool {
    fn specialize(files: &mut [(String, String)], function: &str, guards: &[&str],
                  anchor: &str, replacement: &str) -> bool {
        let mut site = None;
        for (idx, (name, source)) in files.iter().enumerate() {
            if !name.starts_with("code") { continue; }
            let Some((_, body)) = source.split_once(function) else { continue };
            let Some((body, _)) = body.split_once("\n}") else { continue };
            if !guards.iter().all(|g| body.contains(g)) || body.matches(anchor).count() != 1 ||
                source.matches(anchor).count() != 1 || !source.starts_with("#include \"recomp.h\"\n") {
                return false;
            }
            if site.replace(idx).is_some() { return false; }
        }
        let Some(idx) = site else { return false };
        let source = &mut files[idx].1;
        *source = source.replacen(anchor, replacement, 1);
        source.insert_str("#include \"recomp.h\"\n".len(), include_str!("motion.h"));
        true
    }
    let camera = field.is_some_and(|i| specialize(files,
        &format!("uint32_t m{i:03}_f_00021754(Context *ctx) {{"),
        &["/* 00021754 E92D4FF0 */", "/* 0002187C EB01948B */", "/* 000218C0 EB0194EC */",
          "/* 00021950 EB0075AE */", "/* 00021758 E1A04000 */", "reg4_ = r;", "vfp16_ = vfp0_;"],
        "/* 00021770 EEB08A40 */",
        r#"/* 00021770 EEB08A40 */
    if (!(fpscr_ & FPSCR_LEN) && vfp0_ == 0x3D088889u) {
        vfp0_ = vfp_to_s(ctx, vfp_from_s(vfp0_) * victor_motion(ctx, reg4_));
    }"#));
    camera
}

// The extra pass may update only the field camera and its view matrix.
// Scripted scenes, actor clocks, skeletons and callbacks stay on logic ticks.
fn xy_view_matches(src: &str, marker: &str, guards: &[&str]) -> bool {
    // The generator can emit the same block twice. The wrapper sets r1
    // and falls through into the view function. Verify both before patching.
    match src.matches(marker).count() {
        1 => true,
        2 => src.split_once("uint32_t f_003609A0(Context *ctx) {")
            .and_then(|(_, tail)| tail.split_once("\n}"))
            .is_some_and(|(body, _)| body.contains("/* 003609A0 E3A01001 */")
                && body.matches(marker).count() == 1
                && guards.iter().all(|guard| body.contains(*guard))),
        _ => false,
    }
}

pub fn xy_visual(files: &mut [(String, String)], field: usize) -> bool {
    const HOOKS: &[(&str, &str)] = &[
        ("/* 0010E534 E3A06001 */", "victor_begin(ctx);"),
        ("/* 0010E704 E320F000 */", "if (!reg6_) victor_render(ctx, reg13_);"),
        ("/* 00021754 E92D4FF0 */", "if (vfp0_ == 0x3D088889u) victor_camera(ctx, module_base + 0x21754u, reg0_, reg1_, reg2_, reg3_);"),
        ("/* 003609A8 E92D47F0 */", "if (reg1_ == 1) victor_view(ctx, reg0_);"),
    ];
    let camera = format!("m{field:03}_f_00021754");
    let groups: &[(&str, &[usize], &[&str])] = &[
        ("f_0010E4F4", &[0, 1], &["/* 0010E518 E3500000 */", "/* 0010E528 03A06000 */"]),
        (&camera, &[2], &["/* 000217BC EB0196DE */", "/* 000217CC E5970014 */"]),
        ("f_003609A8", &[3], &["/* 003609C0 E5901094 */", "/* 00360ADC E59400A0 */", "/* 00360AF8 EB0070D7 */"]),
    ];
    let mut units = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    let locate = |name: &str, hooks: &[usize], guards: &[&str]| -> Option<usize> {

        let function = format!("uint32_t {name}(Context *ctx) {{");
        let mut found = None;
        for (i, (file, src)) in files.iter().enumerate() {
            if !file.starts_with("code") { continue; }
            let Some((_, rest)) = src.split_once(&function) else { continue };
            let Some((body, _)) = rest.split_once("\n}") else { return None };
            if found.is_some() || !src.starts_with("#include \"recomp.h\"\n") ||
                !guards.iter().all(|&s| body.contains(s)) ||
                !hooks.iter().all(|&n| {
                    let marker = HOOKS[n].0;
                    if n == 3 {
                        body.matches(marker).count() == 1 && xy_view_matches(src, marker, guards)
                    } else {
                        (function == marker || body.contains(marker)) && src.matches(marker).count() == 1
                    }
                })
            { return None; }
            found = Some(i);
        }
        found
    };
    for &(name, hooks, guards) in groups {
        let Some(i) = locate(name, hooks, guards) else { return false };
        units.entry(i).or_default().extend_from_slice(hooks);
    }
    if !xy_motion(files, Some(field)) { return false; }
    for (i, hooks) in units {
        let source = &mut files[i].1;
        for &n in &hooks {
            let (marker, code) = HOOKS[n];
            // All occurrences were checked above, including overlapping entries.
            *source = source.replace(marker, &format!("{marker}\n    {code}"));
        }
        let pos = "#include \"recomp.h\"\n".len();
        source.insert_str(pos, include_str!("visual.h"));
        if hooks.contains(&0) { source.insert_str(pos, "#define VICTOR_VISUAL_IMPL\n"); }
    }
    true
}

#[cfg(test)]
#[test]
fn xy_view_allows_only_the_verified_fallthrough() {
    let entry = "uint32_t f_003609A0(Context *ctx) {\n/* 003609A0 E3A01001 */\nVIEW\nGUARD\n}\nVIEW";
    assert!(xy_view_matches(entry, "VIEW", &["GUARD"]));
    assert!(!xy_view_matches(entry, "VIEW", &["MISSING"]));
    assert!(!xy_view_matches(&entry.replace("A0(", "B0("), "VIEW", &["GUARD"]));
    assert!(!xy_view_matches(&format!("{entry} VIEW"), "VIEW", &["GUARD"]));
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
