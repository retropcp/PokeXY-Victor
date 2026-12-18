// Known executable entry points, verified against both mapped pages before
// adding them to the static discovery pass. No game bytes are bundled.
pub fn xy_entries(program: &mut Program) -> usize {
    use sha2::{Digest, Sha256};
    let mut added = 0;
    for row in include_str!("xy_entries.txt").lines() {
        let mut parts = row.split_whitespace();
        let Some(expected) = parts.next() else { continue };
        let mut checked = None;
        for pc in parts.filter_map(|s| u32::from_str_radix(s, 16).ok()) {
            let base = pc & !4095;
            if checked != Some(base) {
                let Some(start) = base.checked_sub(program.text.base) else { continue };
                let start = start as usize;
                let Some(bytes) = program.text.bytes.get(start..start + 8192) else { continue };
                if format!("{:x}", Sha256::digest(bytes)) != expected { continue; }
                checked = Some(base);
            }
            program.seeds.push((pc, Source::Hint));
            added += 1;
        }
    }
    added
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
