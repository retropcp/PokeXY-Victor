// Visual-only passes between logic ticks. Keep the event dispatch loops and
// the clip-completion callback on the original schedule.
fn xy_view_matches(src: &str, marker: &str, guards: &[&str]) -> bool {
    // The generator can emit the same block twice. The wrapper sets r1
    // and falls through into the view function. Verify both before patching.
    match src.matches(marker).count() {
        1 => true,
        2 => src
            .split_once("uint32_t f_003609A0(Context *ctx) {")
            .and_then(|(_, tail)| tail.split_once("\n}"))
            .is_some_and(|(body, _)| {
                body.contains("/* 003609A0 E3A01001 */")
                    && body.matches(marker).count() == 1
                    && guards.iter().all(|guard| body.contains(*guard))
            }),
        _ => false,
    }
}

// Verify the entire path before changing even one clock. A partial match
// could halve animation speed without installing the extra evaluations.
pub fn xy_native(
    files: &mut [(String, String)],
    field: usize,
    demo: Option<usize>,
    sequence: Option<usize>,
) -> bool {
    const ADVANCE: &str = "/* 0039780C EE300A81 */\n    { float a = vfp_from_s(vfp1_), b = vfp_from_s(vfp2_), acc = vfp_from_s(vfp0_); vfp0_ = vfp_to_s(ctx, a + b); }";
    const HOOKS: &[(&str, &str)] = &[
        ("/* 0010E570 E5940018 */", "victor_event(10, 0, 0, 0, 0, 0); victor_begin(ctx);"),
        ("/* 0010E704 E320F000 */", "if (!reg6_) { victor_event(11, 0, 0, 0, 0, 1); victor_render(ctx, reg13_); }"),
        ("/* 00021754 E92D4FF0 */", "if (vfp0_ == 0x3D088889u) victor_camera(ctx, module_base + 0x21754u, reg0_, reg1_, reg2_, reg3_);"),
        (ADVANCE, r#"/* 0039780C EE300A81 */
    {
        float step = vfp_from_s(vfp2_);
        if (step > 0.f && step <= 2.f && (reg14_ == 0x003A7B6Cu || reg14_ == 0x003A91A0u)) {
            victor_track(ctx, reg0_, reg14_);
            victor_note_seek(ctx, reg0_, vfp1_);
            step *= victor_rate(ctx, reg0_, 1);
        }
        if (reg14_ == 0x003AAC34u || reg14_ == 0x003AAD1Cu)
            step *= victor_motion(ctx, reg0_);
        uint32_t bits;
        memcpy(&bits, &step, 4);
        if (reg14_ == 0x003A91A0u) victor_note_wrap(ctx, reg0_, vfp1_, bits);
        victor_event(5, reg0_, reg14_, vfp1_, bits, !!victor_sampling());
        vfp0_ = vfp_to_s(ctx, vfp_from_s(vfp1_) + step);
    }"#),
        ("/* 003A78D4 E5D800C8 */", "if (victor_sampling()) { victor_hair_pose(ctx, reg8_); goto L_003A7B64; }"),
        ("/* 003A8E34 0A000065 */", "if (victor_sampling()) goto L_003A8FD0; else victor_wrap_caller(ctx, reg5_, reg14_);"),
        ("/* 003A91B0 8A000007 */", "if (victor_sampling()) goto L_003A91D4;"),
        ("/* 003609A8 E92D47F0 */", "if (reg1_ == 1) victor_view(ctx, reg0_);"),
        ("/* 00465238 E92D4070 */", "victor_event(9,reg0_,reg1_,0,0,!!victor_sampling()); victor_model(ctx, reg0_, reg1_, 0x00465238u);"),
        ("uint32_t f_0037C92C(Context *ctx) {", "if (ctx->r[15] == 0x0037C92Cu) { ctx->vfp[0] = victor_key(ctx, ctx->r[0], ctx->vfp[0], 0x0037C92Cu, 0); victor_event(6,ctx->r[0],0x0037C92Cu,ctx->vfp[0],0,!!victor_sampling()); }"),
        ("uint32_t f_00397CF0(Context *ctx) {", "if (ctx->r[15] == 0x00397CF0u) { ctx->vfp[0] = victor_key(ctx, ctx->r[0], ctx->vfp[0], 0x00397CF0u, 0); victor_event(12,ctx->r[0],0x00397CF0u,ctx->vfp[0],0,!!victor_sampling()); }"),
        ("/* 00372D68 E92D4FF0 */", "if (reg2_) victor_scene(ctx, reg0_, reg1_);"),
        ("/* 00451704 E5902178 */", "vfp0_ = victor_key(ctx, reg0_, vfp0_, 0x00451704u, reg1_); victor_event(12,reg0_,0x00451704u,vfp0_,0,!!victor_sampling());"),
        ("/* 00429F48 E92D4070 */", "victor_cast(ctx, reg0_);"),
        ("/* 0037316C EBF74819 */", "victor_bind(ctx, reg0_, reg1_);"),
        ("/* 00373AB4 EBF745C7 */", "victor_bind(ctx, reg0_, reg1_);"),
        ("/* 00373B88 EBF74592 */", "victor_bind(ctx, reg0_, reg1_);"),
        ("/* 0038023C EBF86706 */", "reg1_ = victor_draw_view(ctx, reg1_); if (reg1_ == reg8_ + 0xbcu) victor_present_matrix(ctx, 1, reg8_, reg1_); victor_matrix(ctx, 1, reg8_, reg1_); victor_matrix_ordered(ctx, 13, reg8_, reg1_);"),
        ("/* 000741E0 E3500000 */", "if (reg0_) { victor_event(8, reg6_, 0, 0, 0, 0); victor_override(ctx, reg6_); victor_script_commit(ctx, reg6_, reg13_); }"),
        ("/* 00021770 EEB08A40 */", "if (!(fpscr_ & FPSCR_LEN) && vfp0_ == 0x3D088889u) vfp0_ = vfp_to_s(ctx, vfp_from_s(vfp0_) * victor_motion(ctx, reg4_)); victor_event(7, reg4_, reg9_, 0, vfp0_, !!victor_sampling());"),
        ("/* 0037C980 E894000E */", "if (victor_sampling()) victor_eye_node(reg0_);"),
        ("/* 002FEC18 E885000D */", r#"if (victor_use_eye(ctx, reg4_)) {
        reg0_ = mem_read32(ctx, reg4_ + 0x58);
        reg2_ = mem_read32(ctx, reg4_ + 0x68);
        reg3_ = mem_read32(ctx, reg4_ + 0x78);
    }"#),
        // Let the generated caller flush its saved registers before skipping
        // the frame-counted target update. Jumping over the call loses r7.
        ("/* 0008733C E92D4070 */", "if (victor_sampling() && reg14_ == module_base + 0x217C0u) return reg14_;"),
        // Placement requires the field demo pass to reattach world poses.
        ("/* 0037BE90 E5972008 */", "if (victor_sampling()) reg6_ &= victor_graph_mask();"),
        ("/* 0048D3B8 EBF41C82 */", "victor_shadow_skin(ctx, reg7_, reg1_); victor_matrix(ctx, 3, reg7_, reg1_); victor_matrix_ordered(ctx, 15, reg7_, reg1_);"),
        ("/* 0048D4FC E1D510B2 */", "victor_rigid(ctx, reg7_, reg2_ - 0x24u); victor_present_matrix(ctx, 4, reg7_, reg2_ - 0x24u); victor_matrix(ctx, 4, reg7_, reg2_ - 0x24u); victor_matrix_ordered(ctx, 16, reg7_, reg2_ - 0x24u);"),
        ("/* 00380270 EBF866F9 */", "victor_present_matrix(ctx, 2, reg8_, reg1_); victor_matrix(ctx, 2, reg8_, reg1_); victor_matrix_ordered(ctx, 14, reg8_, reg1_);"),
        ("/* 003A917C EB0004BA */", "if (reg1_ == reg13_ + 0x18u) victor_actor_position(ctx, reg0_, reg1_);"),
        ("/* 00468C44 E92D4070 */", "victor_event(9,reg0_,reg1_,0,0,!!victor_sampling()); victor_model(ctx, reg0_, reg1_, 0x00468C44u);"),
        ("/* 000DAD1C EBFCAA23 */", "victor_hand(ctx, reg4_, reg0_);"),
        ("/* 00309624 E2800038 */", "if (victor_sampling()) reg1_ = victor_hand_matrix(reg0_, reg1_); victor_node_publish(ctx, reg0_);"),
        ("/* 004A6B24 E3510000 */", "if (reg14_ == VICTOR_FIELD + 0x63260u) victor_walk(ctx, reg0_, ctx->r[5]);"),
        ("/* 0008B73C E590103C */", "if (mem_read32(ctx, reg13_ + 4) == module_base + 0x485A0u) victor_shadow(ctx, mem_read32(ctx, reg13_), reg0_, 0);"),
        ("/* 000E0688 E5970008 */", "for (unsigned i=0; i<2; ++i) victor_shadow(ctx, reg7_ + 4*i, mem_read32(ctx, reg7_ + 0x14 + 4*i), reg5_);"),
        ("/* 003A7F50 E92D41F0 */", "if (!reg1_ || reg1_ == mem_read32(ctx, reg0_ + 0x88u)) victor_skin(ctx, reg0_, reg1_, 0, 0x003A7F50u);"),
        ("/* 003A809C E92D47F0 */", "if (reg2_) victor_skin(ctx, reg0_, reg1_, reg2_, 0x003A809Cu);"),
        ("/* 003AAC38 EE300A28 */", "vfp17_ = vfp_to_s(ctx, victor_motion(ctx, reg6_ + 0x64u));"),
        ("/* 003AAD20 EE300A28 */", "vfp17_ = vfp_to_s(ctx, victor_motion(ctx, reg6_ + 0x64u));"),
        ("/* 000217C0 E3560000 */", "if (!reg6_) victor_solve(ctx, reg4_, 1);"),
        ("/* 00021A18 E28DD03C */", "victor_solve(ctx, reg4_, 0);"),
        ("/* 000015F4 EBFFFB71 */", "reg1_ = victor_demo_time(ctx, reg4_, reg0_, reg1_);"),
        // Terrain contact consumes field collision state once per logic tick.
        ("/* 003A9184 E3100010 */", "if (victor_sampling()) goto L_003A9190;"),
        ("/* 000741D8 EBFE3D92 */", "victor_script(ctx, reg6_, reg13_, vfp0_, module_base);"),
        ("/* 00454B38 EE808A20 */", "if (victor_sampling() == 3) vfp0_ = vfp_to_s(ctx, vfp_from_s(vfp0_) - 0.5f);"),
        ("/* 00454D18 EE810A20 */", "if (victor_sampling() == 3) vfp2_ = vfp_to_s(ctx, vfp_from_s(vfp2_) - 0.5f);"),
        ("/* 004549DC EE810A20 */", "if (victor_sampling() == 3) vfp2_ = vfp_to_s(ctx, vfp_from_s(vfp2_) + 0.5f);"),
        ("/* 00454DA0 E5D40024 */", "if (victor_sampling() == 3) { reg0_ = 1; goto L_00454A64; }"),
        ("/* 00454B1C 2A000020 */", "if (victor_sampling() == 3 && reg0_ == reg1_ && reg1_) flag_c_ = 0;"),
        ("/* 00454CF0 2A00002A */", "if (victor_sampling() == 3 && reg0_ == reg1_ && reg1_) flag_c_ = 0;"),
        ("/* 00382614 EB06C1EA */", "victor_effect(ctx, reg0_, reg1_, reg2_, vfp0_); victor_effect_sample(ctx, reg0_, reg1_, reg2_, vfp0_);"),
        // Head tracking uses its own angular cap, decay and release timer.
        ("/* 003AD410 E351000B */", "vfp16_ = vfp_to_s(ctx, vfp_from_s(vfp16_) * victor_head_step(ctx, reg5_));"),
        ("/* 003AD0F8 EE701A8B */", "vfp2_ = vfp_to_s(ctx, vfp_from_s(vfp2_) * victor_head_step(ctx, reg4_ + 0x18));"),
        ("/* 003AD110 EE3B0A42 */", "if (victor_head_step(ctx, reg4_ + 0x1c) == 0.5f) vfp4_ = vfp_to_s(ctx, victor_half_gain(vfp_from_s(vfp4_)));"),
        ("/* 003AC260 EE020A01 */", "if (victor_head_step(ctx, reg4_ + 0x13c) == 0.5f) vfp2_ = vfp_to_s(ctx, victor_half_gain(vfp_from_s(vfp2_)));"),
        ("/* 003AC2A4 EE410A00 */", "if (victor_head_step(ctx, reg4_ + 0x130) == 0.5f) vfp0_ = vfp_to_s(ctx, victor_half_gain(vfp_from_s(vfp0_)));"),
        ("/* 00086D6C EEF40AE8 */", "if (!reg5_ && vfp1_ == 0x3A83126Fu && victor_zone(ctx, reg4_)) vfp1_ = vfp_to_s(ctx, 0.1f);"),
        ("/* 003A7768 E92D4FF0 */", "victor_hair_save(ctx, reg0_);"),
        ("/* 003A9190 E5950144 */", "victor_wrap_before_advance(ctx, reg5_, reg13_);"),
        ("/* 00380298 E1A00005 */", "victor_matrix_ordered(ctx, 17, reg8_, reg1_);"),
        ("/* 00382618 E5950004 */", "victor_effect_result(ctx);"),
        ("/* 00380084 E92D4FF0 */", "victor_submit_regular(ctx, reg0_, reg1_, reg2_, reg3_);"),
        ("/* 0048D31C E92D5FFF */", "victor_submit_skinned(ctx, reg0_, reg1_, reg2_, reg3_);"),
    ];
    let zone = format!("m{field:03}_f_00086C78");
    let body_shadow = format!("m{field:03}_f_0008B728");
    let foot_shadow = format!("m{field:03}_f_000E0560");
    let hand = format!("m{field:03}_f_000DACF0");
    let target = format!("m{field:03}_f_0008733C");
    let parent = format!("m{field:03}_f_00073E2C");
    let camera = format!("m{field:03}_f_00021754");
    let groups: &[(&str, &[usize], &[&str])] = &[
        (
            &zone,
            &[55],
            &[
                "/* 00086D44 EE261A25 */",
                "/* 00086D48 EDDF0A3E */",
                "/* 00086D68 CEF00A41 */",
                "/* 00086D78 EDC00A00 */",
            ],
        ),
        (
            "f_004548F4",
            &[43, 44, 45, 46, 47, 48],
            &[
                "/* 004549C4 E1C406B6 */",
                "/* 00454B0C 31C406B6 */",
                "/* 00454B10 E1D415B2 */",
                "/* 00454D04 E1D415B0 */",
                "L_00454A64:",
            ],
        ),
        (
            "f_003825BC",
            &[49, 59],
            &["/* 00382604 ED920A0B */", "/* 00382610 E2822008 */"],
        ),
        (
            "f_003ACFC4",
            &[50, 51, 52],
            &[
                "/* 003AD158 EE300A81 */",
                "/* 003AD10C EE812A80 */",
                "/* 003AD3E8 E5D6014E */",
            ],
        ),
        (
            "f_003AC234",
            &[53, 54],
            &["/* 003AC268 ED840A4F */", "/* 003AC2A8 EDC40A4C */"],
        ),
        ("f_004A6B24", &[31], &["/* 004A6B30 E2802F45 */"]),
        (
            &body_shadow,
            &[32],
            &["/* 0008B728 E92D4010 */", "/* 0008B730 EBFFC2B1 */"],
        ),
        (
            &foot_shadow,
            &[33],
            &[
                "/* 000E0670 EBFE6EF2 */",
                "/* 000E0680 E5810014 */",
                "/* 000E0770 E5952014 */",
                "/* 000E0774 E5920030 */",
                "/* 000E0788 E5950008 */",
                "/* 000E078C EBFC8307 */",
            ],
        ),
        ("f_003A7F50", &[34], &["/* 003A7F60 E5908088 */"]),
        (
            "f_003A809C",
            &[35],
            &["/* 003A80B0 E5908088 */", "/* 003A8100 E5990000 */"],
        ),
        (
            "f_003AAABC",
            &[36, 37],
            &["/* 003AAC30 EBFFB2E8 */", "/* 003AAD18 EBFFB2AE */"],
        ),
        (
            "f_0037BE74",
            &[23],
            &[
                "/* 0037BE8C E594601C */",
                "/* 0037BEBC E3160008 */",
                "/* 0037BED4 E3160001 */",
                "/* 0037BEF0 E3160010 */",
                "/* 0037BF08 E3160002 */",
                "/* 0037BFF8 E1A02006 */",
            ],
        ),
        (
            "f_0048D31C",
            &[24, 25, 61],
            &[
                "/* 0048D31C E92D5FFF */",
                "/* 0048D4D8 EC910A08 */",
                "/* 0048D4F4 E2822004 */",
                "/* 0048D4F8 E8820050 */",
                "CALL_RETURNING(f_001945C8, 0x0048D3BCu);",
            ],
        ),
        (
            &target,
            &[22],
            &[
                "/* 00087344 E5801000 */",
                "/* 000873B8 E5840038 */",
                "/* 0008741C ED841A02 */",
            ],
        ),
        (
            "f_0010E4F4",
            &[0, 1],
            &["/* 0010E518 E3500000 */", "/* 0010E528 03A06000 */"],
        ),
        (
            "f_0037C96C",
            &[20],
            &[
                "/* 0037C97C E12FFF31 */",
                "/* 0037C984 E5801058 */",
                "/* 0037C988 E5802068 */",
                "/* 0037C98C E5803078 */",
            ],
        ),
        (
            "f_002FEBEC",
            &[21],
            &[
                "/* 002FEBF4 E1A04000 */",
                "/* 002FEC08 E593201C */",
                "/* 002FEC0C E5900098 */",
                "/* 002FEC10 E593302C */",
                "/* 002FEC48 E2841F52 */",
            ],
        ),
        (
            &parent,
            &[18, 42],
            &[
                "/* 00074020 EBFEB5CB */",
                "/* 000741D8 EBFE3D92 */",
                "/* 000741E4 0A000010 */",
                "/* 000741F4 EB00316F */",
            ],
        ),
        (
            "f_00372D68",
            &[11, 14],
            &[
                "/* 00372D94 E12FFF31 */",
                "CALL_RETURNING(f_001451D8, 0x00373170u);",
            ],
        ),
        (
            "f_003738FC",
            &[15, 16],
            &[
                "CALL_RETURNING(f_001451D8, 0x00373AB8u);",
                "CALL_RETURNING(f_001451D8, 0x00373B8Cu);",
            ],
        ),
        (
            "f_00380084",
            &[17, 26, 58, 60],
            &[
                "/* 00380230 E28810BC */",
                "/* 0038025C E288108C */",
                "CALL_RETURNING(f_00199E5C, 0x00380274u);",
                "CALL_RETURNING(f_00199E5C, 0x00380240u);",
            ],
        ),
        (
            &camera,
            &[2, 19, 38, 39],
            &[
                "/* 0002187C EB01948B */",
                "/* 000218C0 EB0194EC */",
                "/* 00021950 EB0075AE */",
                "/* 00021758 E1A04000 */",
                "reg4_ = r;",
                "vfp16_ = vfp0_;",
                "/* 000217BC EB0196DE */",
                "/* 000217C0 E3560000 */",
                "/* 000217B8 E2840064 */",
                "/* 000217CC E5970014 */",
            ],
        ),
        (
            "f_003977D8",
            &[3],
            &[
                "/* 003977D8 E92D43F0 */",
                "/* 003977F8 EDD00A06 */",
                "/* 00397810 0A000003 */",
                "vfp1_ = SPAN_READ32",
                "vfp2_ = SPAN_READ32",
                "/* 003977FC ED901A09 */",
            ],
        ),
        (
            "f_003609A8",
            &[7],
            &[
                "/* 003609C0 E5901094 */",
                "/* 00360ADC E59400A0 */",
                "/* 00360AF8 EB0070D7 */",
            ],
        ),
        (
            "f_00465238",
            &[8],
            &[
                "/* 00465240 E590006C */",
                "/* 00465250 E595093C */",
                "/* 004652D8 EBFD0B1C */",
            ],
        ),
        (
            &hand,
            &[29],
            &[
                "/* 000DAD10 E5940004 */",
                "/* 000DAD18 E2800030 */",
                "/* 000DAD20 E5940000 */",
                "/* 000DAD2C E5801108 */",
                "/* 000DADC4 EBFE851D */",
            ],
        ),
        (
            "f_003095F4",
            &[30],
            &[
                "/* 003095F4 E5903144 */",
                "/* 00309620 E280108C */",
                "/* 0030962C E92D4FF0 */",
                "/* 00309634 E1A0B001 */",
            ],
        ),
        (
            "f_00468C44",
            &[28],
            &[
                "/* 00468C4C E590006C */",
                "/* 00468C5C E59509E8 */",
                "/* 00468CD0 E59549E8 */",
                "CALL_RETURNING(f_003A7F50, 0x00468CE8u);",
                "CALL_RETURNING(f_003A7F50, 0x00468CF8u);",
                "/* 00468D7C E59509F0 */",
            ],
        ),
        (
            "f_003A7768",
            &[4, 56],
            &["L_003A7B64:", "/* 003A7B68 EBFFBF1A */"],
        ),
        (
            "f_003A8E18",
            &[5, 6, 27, 41, 57],
            &[
                "/* 003A8FD0 E2850F55 */",
                "/* 003A9154 E884000E */",
                "/* 003A9174 E28D1018 */",
                "/* 003A9178 E1A00005 */",
                "CALL_RETURNING(f_003AA46C, 0x003A9180u);",
                "L_003A8FD0:",
                "L_003A91D4:",
                "L_003A9190:",
                "CALL_RETURNING(f_003A97A0, 0x003A9190u);",
                "/* 003A919C 0BFFB98D */",
            ],
        ),
        (
            "f_0037C92C",
            &[9],
            &["/* 0037C92C E590008C */", "/* 0037C94C 379FF101 */"],
        ),
        (
            "f_00397CF0",
            &[10],
            &["/* 00397CF0 E92D4070 */", "/* 00397D00 ED840A05 */"],
        ),
        (
            "f_00451704",
            &[12],
            &["/* 00451710 E5903168 */", "/* 00451724 1D820A04 */"],
        ),
        (
            "f_0037C014",
            &[],
            &["/* 0037C01C E1D001FE */", "/* 0037C03C E12FFF32 */"],
        ),
        (
            "f_00429F48",
            &[13],
            &[
                "/* 00429F4C E5904004 */",
                "/* 00429FB4 EBFDF7E5 */",
                "/* 00429FE0 E5944008 */",
            ],
        ),
    ];
    let mut units = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    let locate = |name: &str, hooks: &[usize], guards: &[&str]| -> Option<usize> {
        let function = format!("uint32_t {name}(Context *ctx) {{");
        let mut found = None;
        for (i, (file, src)) in files.iter().enumerate() {
            if !file.starts_with("code") {
                continue;
            }
            let Some((_, rest)) = src.split_once(&function) else {
                continue;
            };
            let (body, _) = rest.split_once("\n}")?;
            if found.is_some()
                || !src.starts_with("#include \"recomp.h\"\n")
                || !guards.iter().all(|&s| body.contains(s))
                || !hooks.iter().all(|&n| {
                    let marker = HOOKS[n].0;
                    if n == 7 {
                        body.matches(marker).count() == 1 && xy_view_matches(src, marker, guards)
                    } else {
                        (function == marker || body.contains(marker))
                            && src.matches(marker).count() == 1
                    }
                })
            {
                return None;
            }
            found = Some(i);
        }
        found
    };
    for &(name, hooks, guards) in groups {
        let Some(i) = locate(name, hooks, guards) else {
            return false;
        };
        units.entry(i).or_default().extend_from_slice(hooks);
    }
    if let Some(index) = demo {
        // The demo supplies an absolute clock. Verify DllSequence's
        // last-dispatched slot and the monotonic setter before pacing it.
        let Some(seq) = sequence else {
            return false;
        };
        let dispatch = format!("m{seq:03}_f_00010B2C");
        let setter = format!("m{seq:03}_f_00010488");
        let dispatch_guards = [
            "/* 00010CC8 E2848B06 */",
            "/* 00010CCC E2888028 */",
            "/* 00010CD0 E5981000 */",
            "/* 00010CDC AA00003E */",
            "/* 00010DAC E5880000 */",
        ];
        if locate(&dispatch, &[], &dispatch_guards).is_none()
            || locate(
                &setter,
                &[],
                &["/* 00010488 E590000C */", "/* 00010494 D5801220 */"],
            )
            .is_none()
        {
            return false;
        }
        let driver = format!("m{index:03}_f_00001568");
        let guards = [
            "/* 000015E8 EBFFFCB4 */",
            "/* 000015F0 E59410AC */",
            "/* 000015FC E3A01000 */",
            "/* 00001600 EBFFFB70 */",
        ];
        let Some(i) = locate(&driver, &[40], &guards) else {
            return false;
        };
        units.entry(i).or_default().push(40);
    }
    for (i, hooks) in units {
        let source = &mut files[i].1;
        for &n in &hooks {
            let (marker, code) = HOOKS[n];
            // All occurrences were checked above, including overlapping entries.
            if marker == ADVANCE {
                *source = source.replace(marker, code);
            } else {
                *source = source.replace(marker, &format!("{marker}\n    {code}"));
            }
        }
        let pos = "#include \"recomp.h\"\n".len();
        source.insert_str(pos, include_str!("scene.h"));
        source.insert_str(pos, include_str!("frame_trace.h"));
        if hooks.contains(&31) || hooks.contains(&0) {
            source.insert_str(
                pos,
                &format!(
                    "extern uint32_t m{field:03}_base;\n#define VICTOR_FIELD m{field:03}_base\n"
                ),
            );
        }
        if hooks.contains(&2)
            || hooks.contains(&3)
            || hooks.contains(&36)
            || hooks.contains(&50)
            || hooks.contains(&53)
        {
            source.insert_str(pos, include_str!("motion.h"));
        }
        if hooks.contains(&0) {
            if let Some(index) = demo {
                source.insert_str(pos, &format!("extern uint32_t m{index:03}_base;\n#define VICTOR_FIELD_DEMO m{index:03}_base\n"));
            }
            source.insert_str(pos, "#define VICTOR_VISUAL_IMPL\n");
        }
    }
    // Thumb-1 variadic functions return via `pop {r3}; add sp, #16; bx r3`
    // because 16-bit Thumb cannot pop pc and adjust sp together. The recompiler
    // emits `bx r3` as `JUMP_TO(reg3_)` -> `TAIL_CALL(recomp_call)`, which does
    // not tail-call optimize under -O0 and leaks ~8.5 KB of C stack per call
    // (crashing with STATUS_STACK_OVERFLOW in DllUSPokecen shader formatting).
    fix_thumb_vararg_returns(files);
    true
}

fn fix_thumb_vararg_returns(files: &mut [(String, String)]) {
    const POP_R3: &str = "BC08 */";
    const ADD_SP16: &str = "B004 */";
    const BX_R3: &str = "4718 */";
    const NEEDLE: &str = "JUMP_TO(reg3_);";
    for (_, source) in files.iter_mut() {
        if !source.contains(POP_R3) || !source.contains(NEEDLE) {
            continue;
        }
        let mut out = String::with_capacity(source.len() + 64);
        let mut rest = source.as_str();
        while let Some(pos) = rest.find(NEEDLE) {
            let before = &rest[..pos];
            let tail = &before[before.len().saturating_sub(700)..];
            let is_vararg_ret = tail.rfind(BX_R3).is_some_and(|bx| {
                let before_bx = &tail[..bx];
                before_bx.rfind(ADD_SP16).is_some_and(|add| {
                    before_bx[..add].rfind(POP_R3).is_some_and(|pop| {
                        // Ensure no other instruction comment sits between pop/add/bx.
                        let seg1 = &before_bx[pop + POP_R3.len()..add];
                        let seg2 = &before_bx[add + ADD_SP16.len()..];
                        !seg1.contains("*/") && !seg2.contains("*/")
                    })
                })
            });
            out.push_str(before);
            out.push_str(if is_vararg_ret { "RETURN_TO_T(reg3_);" } else { NEEDLE });
            rest = &rest[pos + NEEDLE.len()..];
        }
        out.push_str(rest);
        *source = out;
    }
}

#[cfg(test)]
#[test]
fn xy_view_allows_only_the_verified_fallthrough() {
    let entry =
        "uint32_t f_003609A0(Context *ctx) {\n/* 003609A0 E3A01001 */\nVIEW\nGUARD\n}\nVIEW";
    assert!(xy_view_matches(entry, "VIEW", &["GUARD"]));
    assert!(!xy_view_matches(entry, "VIEW", &["MISSING"]));
    assert!(!xy_view_matches(
        &entry.replace("A0(", "B0("),
        "VIEW",
        &["GUARD"]
    ));
    assert!(!xy_view_matches(
        &format!("{entry} VIEW"),
        "VIEW",
        &["GUARD"]
    ));
}

#[cfg(test)]
#[test]
fn xy_native_rejects_incomplete_layout_without_mutations() {
    let app = "#include \"recomp.h\"\nuint32_t f_0010E4F4(Context *ctx) {\n\
               /* 0010E518 E3500000 */\n/* 0010E528 03A06000 */\n\
               /* 0010E570 E5940018 */\n/* 0010E704 E320F000 */\n}";
    let mut files = [("code003.c".to_owned(), app.to_owned())];
    assert!(!xy_native(&mut files, 24, None, None));
    assert_eq!(files[0].1, app);
}

#[cfg(test)]
#[test]
fn fix_thumb_vararg_returns_rewrites_only_exact_pattern() {
    let exact = "/* 00102806 BC08 */\nreg3_ = mem_read32(ctx, p);\n/* 00102808 B004 */\nreg13_ = reg13_ + 0x10u;\n/* 0010280A 4718 */\nJUMP_TO(reg3_);\n";
    let unrelated = "/* 00102806 BC08 */\n/* 00102807 0000 */\n/* 00102808 B004 */\n/* 0010280A 4718 */\nJUMP_TO(reg3_);\n";
    let mut files = [
        ("code000.c".to_owned(), exact.to_owned()),
        ("code001.c".to_owned(), unrelated.to_owned()),
    ];
    fix_thumb_vararg_returns(&mut files);
    assert!(files[0].1.contains("RETURN_TO_T(reg3_);"));
    assert!(!files[0].1.contains("JUMP_TO(reg3_);"));
    assert!(files[1].1.contains("JUMP_TO(reg3_);"));
}
