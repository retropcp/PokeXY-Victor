pub struct PauseView<'a> {
    pub name: &'a str,
    pub saved: Option<&'a str>,
    pub room: Option<&'a RoomView>,
    pub jobs: &'a [Job],
    pub waiting: usize,
}

// Settings tabs (Files, Controls, Video, Audio, Cheats, and Quit in-game) matching PokeLA-Victor.

impl Menus {
    #[allow(clippy::too_many_arguments)]
    fn draw_settings_panel(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        scale: f32,
        theme: Theme,
        in_game: bool,
        settings: &mut Settings,
        root: Option<&Path>,
        title_id: u64,
        cheats: &[(String, bool, String, bool)],
        pad_name: Option<&str>,
        session: Option<&PauseView<'_>>,
        actions: &mut Vec<Action>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, 14. * scale, SETTINGS_BG);
        p.rect_stroke(
            rect,
            14. * scale,
            Stroke::new(1.2 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
            StrokeKind::Inside,
        );

        let inner = rect.shrink2(vec2(24. * scale, 18. * scale));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        child.spacing_mut().item_spacing = vec2(8. * scale, 8. * scale);

        let tab_names: &[&str] = if in_game {
            &["Game", "Saves", "Controls", "Video", "Audio", "Cheats", "Multiplayer", "Per-game", "Quit"]
        } else {
            &["Files", "Controls", "Video", "Audio", "Cheats"]
        };
        if self.section >= tab_names.len() {
            self.section = 0;
        }

        // Top horizontal tab bar (Screenshot 1, 2, 3)
        let tab_h = 42. * scale;
        let bar_rect = Rect::from_min_size(inner.min, vec2(inner.width(), tab_h));
        let mut tx = bar_rect.min.x;
        let gap = 4. * scale;
        let prev_sec = self.section;
        for (i, &name) in tab_names.iter().enumerate() {
            let tw = child
                .painter()
                .layout_no_wrap(name.to_owned(), FontId::proportional(17. * scale), TEXT)
                .size()
                .x
                + (if in_game { 24. } else { 40. }) * scale;
            let tr = Rect::from_min_size(pos2(tx, bar_rect.min.y), vec2(tw, tab_h));
            let resp = child
                .interact(tr, child.id().with(("settings_subtab", i)), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.section = i;
                self.rebinding = None;
                self.rebinding_pad = None;
                self.controls_sub = false;
                self.opt_focus = 0;
                self.opt_desc.clear();
            }
            let cur = self.section == i;
            let hov = resp.hovered();
            let fill = if cur {
                theme.accent.gamma_multiply(0.22)
            } else if hov {
                Color32::from_rgba_unmultiplied(255, 255, 255, 30)
            } else {
                Color32::from_rgba_unmultiplied(51, 43, 76, 195)
            };
            let tp = child.painter();
            tp.rect_filled(tr, egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, fill);
            if cur {
                tp.rect_filled(
                    Rect::from_min_size(tr.min, vec2(tw, 2.5 * scale)),
                    1. * scale,
                    theme.accent,
                );
            }
            tp.text(
                tr.center(),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(17. * scale),
                if cur { TEXT } else { SOFT },
            );
            tx += tw + gap;
        }
        // Horizontal rule below the sub-tab bar
        child.painter().line_segment(
            [pos2(inner.min.x, bar_rect.max.y), pos2(inner.max.x, bar_rect.max.y)],
            Stroke::new(1.0 * scale, theme.accent.gamma_multiply(0.45)),
        );
        if self.section != prev_sec {
            self.opt_focus = 0;
            self.opt_desc.clear();
        }

        let body_rect = Rect::from_min_max(
            pos2(inner.min.x, bar_rect.max.y + 16. * scale),
            inner.max,
        );
        let mut body = child.new_child(egui::UiBuilder::new().max_rect(body_rect));
        let before = settings.clone();

        let active_name = tab_names[self.section];
        match active_name {
            "Game" | "Saves" => self.session_tab(&mut body, scale, theme, session, active_name == "Saves", actions),
            "Multiplayer" => self.wireless_panel(&mut body, settings, session.and_then(|s| s.room), actions),
            "Per-game" => self.overrides_panel(&mut body, settings, title_id),
            "Files" => self.draw_files_tab(&mut body, scale, theme, root, actions),
            "Controls" => self.draw_controls_tab(&mut body, scale, theme, settings, pad_name, actions),
            "Video" => self.draw_video_tab(&mut body, scale, theme, settings, actions),
            "Audio" => self.draw_audio_tab(&mut body, scale, theme, settings),
            "Cheats" => self.draw_cheats_tab(&mut body, scale, theme, in_game, title_id, cheats, actions),
            "Quit" => self.draw_quit_tab(&mut body, scale, theme, actions),
            _ => {}
        }

        if *settings != before {
            actions.push(Action::Settings);
        }
    }

    fn draw_files_tab(&mut self, ui: &mut egui::Ui, scale: f32, theme: Theme, root: Option<&Path>, actions: &mut Vec<Action>) {
        let rect = ui.available_rect_before_wrap();
        let p = ui.painter();
        p.rect_filled(rect, 10. * scale, Color32::from_rgba_unmultiplied(36, 32, 56, 200));
        p.rect_stroke(
            rect,
            10. * scale,
            Stroke::new(1. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
            StrokeKind::Inside,
        );
        let mut inner_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(24. * scale)));

        let heading = |u: &mut egui::Ui, label: &str| {
            u.label(RichText::new(label).size(28. * scale).color(theme.accent));
            let r = u.available_rect_before_wrap();
            u.painter().line_segment(
                [pos2(r.min.x, r.min.y + 4. * scale), pos2(r.max.x, r.min.y + 4. * scale)],
                Stroke::new(1. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
            );
            u.add_space(14. * scale);
        };

        let glass_btn = |u: &mut egui::Ui, label: &str| -> bool {
            let tw = u.painter().layout_no_wrap(label.to_owned(), FontId::proportional(16. * scale), TEXT).size().x;
            let sz = vec2(tw + 36. * scale, 42. * scale);
            let (r, resp) = u.allocate_exact_size(sz, egui::Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if resp.hovered() {
                theme.accent.gamma_multiply(0.32)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 20)
            };
            u.painter().rect_filled(r, 6. * scale, fill);
            u.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(16. * scale), TEXT);
            resp.clicked()
        };

        heading(&mut inner_ui, "Game files");
        inner_ui.horizontal(|u| {
            if glass_btn(u, "Open the folder") {
                actions.push(Action::OpenExtracted);
            }
            u.add_space(6. * scale);
            if glass_btn(u, "Delete game files") {
                self.confirm_delete_files = true;
            }
        });
        if let Some(msg) = &self.files_message {
            inner_ui.add_space(6. * scale);
            inner_ui.label(RichText::new(msg.as_str()).size(13.5 * scale).color(SOFT));
        }

        inner_ui.add_space(24. * scale);
        heading(&mut inner_ui, "Game font");
        let (has_text_font, has_btn_font) = crate::storage::font_status(root);
        let status_line = format!(
            "Text: {}   Button icons: {}",
            if has_text_font { "Nintendo font (imported)" } else { "substitute" },
            if has_btn_font { "imported" } else { "substitute" }
        );
        inner_ui.label(RichText::new(status_line).size(16. * scale).color(TEXT));
        inner_ui.add_space(6. * scale);
        inner_ui.add(
            egui::Label::new(
                RichText::new(
                    "Fonts aren't included. For the original look, import your own copy of: shared_font.bin (system font). .ttf and .bfttf files work too.",
                )
                .size(15.5 * scale)
                .color(MUTED),
            )
            .wrap_mode(egui::TextWrapMode::Wrap),
        );
        if let Some(msg) = &self.font_message {
            inner_ui.add_space(6. * scale);
            inner_ui.label(RichText::new(msg.as_str()).size(15. * scale).color(SOFT));
        }
        inner_ui.add_space(12. * scale);
        inner_ui.horizontal(|u| {
            if glass_btn(u, "Import fonts") {
                actions.push(Action::ImportFonts);
            }
            if has_text_font || has_btn_font {
                u.add_space(6. * scale);
                if glass_btn(u, "Use substitute font") {
                    actions.push(Action::RemoveFonts);
                }
            }
        });
    }

    fn draw_controls_tab(
        &mut self,
        ui: &mut egui::Ui,
        scale: f32,
        theme: Theme,
        settings: &mut Settings,
        pad_name: Option<&str>,
        _actions: &mut Vec<Action>,
    ) {
        if self.controls_sub {
            self.draw_configure_inputs(ui, scale, theme, settings, pad_name);
            return;
        }
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        two_pane_settings(ui, "controls_main", scale, theme.accent, &mut focus, &mut desc, |ctx| {
            ctx.section("Inputs");
            if ctx.link(
                "Configure inputs",
                "Choose the buttons and keys for the game. The menu always opens with Esc, F1, or Home, so no binding can lock you out.",
                false,
            ) {
                self.controls_sub = true;
                self.controls_cat = 0;
                self.controls_msg.clear();
                self.opt_focus = 0;
                self.opt_desc.clear();
            }
            ctx.toggle(
                "Allow background inputs",
                &mut settings.bg_input,
                false,
                "Controllers keep working while another window is in front.",
            );

            ctx.section("Controller");
            const TURNS: [u32; 5] = [0, 360, 540, 720, 1080];
            let mut turn = TURNS.iter().position(|&v| v == settings.turn_degrees_per_sec).unwrap_or(2);
            if ctx.choice("Character rotation rate", &mut turn,
                &["Original", "360°/s", "540°/s", "720°/s", "1080°/s"], 2,
                "Limits how fast field characters turn. Keyboard and stick directions respond immediately.", true) {
                settings.turn_degrees_per_sec = TURNS[turn];
            }
            ctx.toggle("Rumble", &mut settings.rumble, true, "Controller vibration.");
            if settings.rumble {
                let mut idx = (settings.rumble_strength / 25).saturating_sub(1).min(3) as usize;
                if ctx.choice_indented(
                    "Intensity",
                    &mut idx,
                    &["25%", "50%", "75%", "100%"],
                    3,
                    "How strong the vibration is.",
                    false,
                ) {
                    settings.rumble_strength = (idx as u32 + 1) * 25;
                }
            }

            let auto_lbl = if pad_name.is_some() { "Auto [Controller]" } else { "Auto [Keyboard]" };
            let mut icon_idx = (settings.button_icons as usize).min(4);
            if ctx.choice(
                "Button icons",
                &mut icon_idx,
                &[auto_lbl, "Nintendo (3DS)", "Xbox", "PlayStation (DualSense / PS)", "Keyboard"],
                0,
                "The button icons shown for prompts. Auto matches your connected controller or keyboard.",
                true,
            ) {
                settings.button_icons = icon_idx as u8;
            }

            ctx.toggle(
                "Right-click motion tilt",
                &mut settings.right_click_tilt,
                true,
                "Drag with the right mouse button to tilt the 3DS motion sensors while playing.",
            );

            let mut confirm_idx = (settings.menu_confirm as usize).min(1);
            if ctx.choice(
                "Confirm button",
                &mut confirm_idx,
                &["Game layout", "Controller convention"],
                1,
                "Which button confirms in PokeXY-Victor's menus.",
                true,
            ) {
                settings.menu_confirm = confirm_idx as u8;
            }
        });
        if !self.controls_sub {
            self.opt_focus = focus;
            self.opt_desc = desc;
        }
    }

    fn draw_configure_inputs(
        &mut self,
        ui: &mut egui::Ui,
        scale: f32,
        theme: Theme,
        settings: &mut Settings,
        pad_name: Option<&str>,
    ) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.rebinding.is_none() && self.rebinding_pad.is_none() {
            self.controls_sub = false;
            self.opt_focus = 0;
            self.opt_desc.clear();
            return;
        }

        let avail = ui.available_rect_before_wrap();
        let left_w = avail.width() * 0.48;
        let gap = 24. * scale;
        let left_rect = Rect::from_min_size(avail.min, vec2(left_w, avail.height()));
        let right_rect = Rect::from_min_max(pos2(avail.min.x + left_w + gap, avail.min.y), avail.max);
        let line_x = avail.min.x + left_w + gap * 0.5;
        ui.painter().line_segment(
            [pos2(line_x, avail.min.y), pos2(line_x, avail.max.y)],
            Stroke::new(1.0, theme.accent.gamma_multiply(0.45)),
        );

        let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
        let mut focus = self.opt_focus;
        let mut restore_hovered = false;
        let mut restore_desc = String::new();
        let mut went_back = false;

        egui::ScrollArea::vertical().id_salt("cfg_inputs_left").auto_shrink([false, false]).show(&mut left_ui, |u| {
            let mut ctx = OptContext::new(u, scale, theme.accent, &mut focus);
            ctx.section("Configure inputs");
            let pad_label = pad_name.unwrap_or("Controller");
            let mut dev_idx = if self.controls_dev_pad { 0 } else { 1 };
            if ctx.choice("Device", &mut dev_idx, &[pad_label, "Keyboard"], 1, "", true) {
                self.controls_dev_pad = dev_idx == 0;
                self.rebinding = None;
                self.rebinding_pad = None;
                self.controls_msg.clear();
            }

            let cats = ["Face buttons", "Shoulder & Triggers", "Circle Pad & C-Stick", "D-pad"];
            for (ci, cname) in cats.iter().enumerate() {
                if ctx.link(cname, "", self.controls_cat == ci) {
                    self.controls_cat = ci;
                    self.rebinding = None;
                    self.rebinding_pad = None;
                }
            }

            let is_def = if self.controls_dev_pad {
                settings.pad == PadButtons::default()
            } else {
                settings.keys == Keys::default()
            };
            let restore_d = if self.controls_dev_pad {
                "Puts every controller button back to its default."
            } else {
                "Puts every key back to its default."
            };
            if ctx.action("Restore default controls", "", restore_d, false, is_def, false) {
                if self.controls_dev_pad {
                    settings.pad = PadButtons::default();
                    self.rebinding_pad = None;
                } else {
                    settings.keys = Keys::default();
                    self.rebinding = None;
                }
                self.controls_msg = "Restored default controls.".into();
            }
            if ctx.hover_desc.is_some() {
                restore_hovered = true;
                restore_desc = restore_d.to_owned();
            }
            if ctx.link("Back to Controls", "Return to Controls settings.", false) {
                went_back = true;
            }
            let _ = ctx.finish();
        });
        if went_back {
            self.controls_sub = false;
            self.rebinding = None;
            self.rebinding_pad = None;
            self.opt_focus = 0;
            self.opt_desc.clear();
            return;
        }
        self.opt_focus = focus;

        let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink2(vec2(8. * scale, 0.))));
        egui::ScrollArea::vertical().id_salt("cfg_inputs_right").auto_shrink([false, false]).show(&mut right_ui, |u| {
            if restore_hovered && !restore_desc.is_empty() {
                u.add(egui::Label::new(RichText::new(restore_desc).size(22. * scale).color(TEXT)).wrap_mode(egui::TextWrapMode::Wrap));
                return;
            }
            let mut dummy_focus = usize::MAX;
            let mut ctx = OptContext::new(u, scale, theme.accent, &mut dummy_focus);
            if self.controls_dev_pad {
                let mut all = settings.pad.all_mut();
                let indices: &[usize] = match self.controls_cat {
                    0 => &[0, 1, 2, 3, 6, 7],       // A, B, X, Y, Start, Select
                    1 => &[4, 5, 12, 13],           // L, R, ZL, ZR
                    2 => &[],                       // Sticks
                    _ => &[8, 9, 10, 11],           // D-pad
                };
                let cat_titles = ["Face buttons", "Shoulder & Triggers", "Circle Pad & C-Stick", "D-pad"];
                ctx.section(cat_titles[self.controls_cat.min(3)]);
                if self.controls_cat == 2 {
                    ctx.action("Circle Pad", "Left Stick", "", false, true, false);
                    ctx.action("C-Stick", "Right Stick", "", false, true, false);
                } else {
                    for &idx in indices {
                        let (label, btn) = &mut all[idx];
                        let waiting = self.rebinding_pad == Some(idx);
                        let val = if waiting { "Press a button...".to_owned() } else { button_name(**btn).to_owned() };
                        if ctx.action(label, &val, "", waiting, false, false) {
                            self.rebinding_pad = if waiting { None } else { Some(idx) };
                            self.rebinding = None;
                        }
                    }
                }
            } else {
                let mut all = settings.keys.all_mut();
                let indices: &[usize] = match self.controls_cat {
                    0 => &[0, 1, 2, 3, 6, 7],             // A, B, X, Y, Start, Select
                    1 => &[4, 5, 16, 17],                 // L, R, ZL, ZR
                    2 => &[12, 13, 14, 15, 18, 19, 20, 21], // Circle pad + C-stick
                    _ => &[8, 9, 10, 11],                 // D-pad
                };
                let cat_titles = ["Face buttons", "Shoulder & Triggers", "Circle Pad & C-Stick", "D-pad"];
                ctx.section(cat_titles[self.controls_cat.min(3)]);
                for (pos, &idx) in indices.iter().enumerate() {
                    if self.controls_cat == 2 && pos == 0 {
                        ctx.section("Circle Pad");
                    } else if self.controls_cat == 2 && pos == 4 {
                        ctx.section("C-Stick");
                    }
                    let (label, key) = &mut all[idx];
                    let waiting = self.rebinding == Some(idx);
                    let val = if waiting { "Press a key...".to_owned() } else { key_name(**key) };
                    if ctx.action(label, &val, "", waiting, false, false) {
                        self.rebinding = if waiting { None } else { Some(idx) };
                        self.rebinding_pad = None;
                    }
                }
            }
            if self.rebinding.is_some() || self.rebinding_pad.is_some() {
                ctx.ui.add_space(8. * scale);
                ctx.ui.label(RichText::new("Esc cancels.").size(13.5 * scale).color(MUTED));
            } else if !self.controls_msg.is_empty() {
                ctx.ui.add_space(8. * scale);
                ctx.ui.label(RichText::new(self.controls_msg.as_str()).size(13.5 * scale).color(MUTED));
            }
        });
    }

    fn draw_video_tab(&mut self, ui: &mut egui::Ui, scale: f32, theme: Theme, settings: &mut Settings, actions: &mut Vec<Action>) {
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        two_pane_settings(ui, "video_tab", scale, theme.accent, &mut focus, &mut desc, |ctx| {
            ctx.section("Display");
            {
                let mut si = TopShape::ALL.iter().position(|&s| s == settings.top_shape).unwrap_or(1);
                let names: Vec<&str> = TopShape::ALL.iter().map(|s| s.name()).collect();
                if ctx.choice(
                    "Top screen shape",
                    &mut si,
                    &names,
                    1,
                    "Aspect ratio of the 3DS top screen. 5:3 is the console's own shape; 16:9, 21:9 and 32:9 widen the viewport (best with a widescreen code).",
                    true,
                ) {
                    settings.top_shape = TopShape::ALL[si];
                }
            }
            ctx.toggle(
                "Fullscreen",
                &mut settings.fullscreen,
                false,
                "Fills the screen. Also: F11.",
            );
            {
                let mut ask_mode = if settings.screen_mode_set { 1 } else { 0 };
                if ctx.choice(
                    "Launch prompt",
                    &mut ask_mode,
                    &["Ask every time", "Use Fullscreen setting"],
                    0,
                    "Whether clicking Play game asks to launch in Fullscreen or Windowed mode.",
                    true,
                ) {
                    settings.screen_mode_set = ask_mode == 1;
                }
            }
            ctx.toggle(
                "Show display rate",
                &mut settings.show_fps,
                true,
                "Shows presentations and top-screen swaps per second, plus CPU mode. Camera and animation updates can be slower.",
            );
            {
                const RATES: [u32; 2] = [30, 60];
                let mut ri = RATES.iter().position(|&r| r == settings.display_hz).unwrap_or(1);
                if ctx.choice(
                    "Frame rate",
                    &mut ri,
                    &["30 FPS", "60 FPS"],
                    1,
                    "Maximum display rate at normal game speed. Some scenes update less often.",
                    true,
                ) {
                    settings.display_hz = RATES[ri];
                }
            }
            {
                let mut li = Screens::ALL.iter().position(|&l| l == settings.layout).unwrap_or(6);
                let names: Vec<&str> = Screens::ALL.iter().map(|s| s.name()).collect();
                if ctx.choice(
                    "Screens layout",
                    &mut li,
                    &names,
                    6,
                    "How the 3DS top and bottom screens are arranged. F9 cycles layouts while playing.",
                    true,
                ) {
                    settings.layout = Screens::ALL[li];
                }
            }
            {
                let docks = [Screens::DockLeftTop, Screens::DockRightTop, Screens::DockLeftBottom, Screens::LargeTop];
                let mut di = docks.iter().position(|&d| d == settings.dock).unwrap_or(3);
                let names: Vec<&str> = docks.iter().map(|d| d.name()).collect();
                if ctx.choice(
                    "Touch screen (F10)",
                    &mut di,
                    &names,
                    3,
                    "Where the touch screen docks when toggled with F10 during play.",
                    true,
                ) {
                    settings.dock = docks[di];
                }
            }
            {
                let mut oi = Orientation::ALL.iter().position(|&o| o == settings.orientation).unwrap_or(0);
                let names: Vec<&str> = Orientation::ALL.iter().map(|o| o.name()).collect();
                if ctx.choice("Rotation", &mut oi, &names, 0, "Rotates both 3DS screens.", true) {
                    settings.orientation = Orientation::ALL[oi];
                }
            }
            {
                let mut ws = settings.scale as i32;
                if ctx.int("Window scale", &mut ws, 1, 6, 1, 2, "x", "Window size multiplier relative to the 3DS screen.") {
                    settings.scale = ws as u32;
                }
            }

            ctx.section("Rendering");
            {
                let mut res = settings.resolution as i32;
                if ctx.int(
                    "Internal resolution",
                    &mut res,
                    1,
                    8,
                    1,
                    3,
                    "x",
                    "How many times the console's resolution the 3D is drawn at on the GPU.",
                ) {
                    settings.resolution = res as u32;
                }
            }
            {
                let mut ri = if settings.renderer == Renderer::Vulkan { 0 } else { 1 };
                if ctx.choice(
                    "Presented with",
                    &mut ri,
                    &["Vulkan", "OpenGL"],
                    0,
                    "Graphics API used to present frames. Changes take effect the next time PokeXY-Victor starts.",
                    true,
                ) {
                    settings.renderer = if ri == 0 { Renderer::Vulkan } else { Renderer::OpenGl };
                }
            }
            ctx.toggle(
                "Draw 3D on GPU",
                &mut settings.hardware_rasterizer,
                true,
                "Hardware accelerated 3D rendering on your GPU instead of software rendering.",
            );
            {
                let mut fi = Filter::ALL.iter().position(|&f| f == settings.filter).unwrap_or(1);
                let names: Vec<&str> = Filter::ALL.iter().map(|f| f.name()).collect();
                if ctx.choice(
                    "Scaling filter",
                    &mut fi,
                    &names,
                    1,
                    "How scaled pixels look: AMD FSR 1 (EASU), Smooth, Sharp, or Pixels.",
                    true,
                ) {
                    settings.filter = Filter::ALL[fi];
                }
            }
            ctx.toggle(
                "Scale by whole numbers",
                &mut settings.integer_scale,
                false,
                "Scales screens only by integer multiples, keeping every pixel uniform with a border.",
            );
            ctx.toggle(
                "Custom textures",
                &mut settings.texture_packs,
                true,
                "Load replacement textures on the GPU. Restart the game to apply changes.",
            );
            ctx.toggle(
                "Better Textures",
                &mut settings.better_textures,
                true,
                "Auto-download XY 5× GUI from GameBanana (60 MB) if missing. Requires Custom textures. Restart the game after download.",
            );
            {
                let mut si = Stereo3d::ALL.iter().position(|&s| s == settings.stereo).unwrap_or(0);
                let names: Vec<&str> = Stereo3d::ALL.iter().map(|s| s.name()).collect();
                if ctx.choice(
                    "Stereoscopic 3D",
                    &mut si,
                    &names,
                    0,
                    "Stereoscopic 3D output mode for the top screen.",
                    true,
                ) {
                    settings.stereo = Stereo3d::ALL[si];
                }
            }
            if settings.stereo != Stereo3d::Off {
                let mut d = settings.depth_3d as i32;
                if ctx.int_indented("3D depth", &mut d, 0, 100, 5, 50, "%", "The 3DS 3D depth slider.") {
                    settings.depth_3d = d as u32;
                }
            }
            ctx.toggle(
                "Swap eyes",
                &mut settings.swap_eyes,
                false,
                "Swaps left and right eye images in stereoscopic 3D mode.",
            );

            ctx.section("System");
            {
                let mut li = Language::ALL.iter().position(|&l| l == settings.language).unwrap_or(1);
                let names: Vec<&str> = Language::ALL.iter().map(|l| l.name()).collect();
                if ctx.choice(
                    "Language",
                    &mut li,
                    &names,
                    1,
                    "The console's system language. Takes effect the next time a game starts.",
                    true,
                ) {
                    settings.language = Language::ALL[li];
                }
            }
            {
                let mut ci = CameraSource::ALL.iter().position(|&c| c == settings.camera).unwrap_or(0);
                let names: Vec<&str> = CameraSource::ALL.iter().map(|c| c.name()).collect();
                if ctx.choice(
                    "Cameras",
                    &mut ci,
                    &names,
                    0,
                    "What the console's cameras see.",
                    true,
                ) {
                    settings.camera = CameraSource::ALL[ci];
                }
            }
            if settings.camera == CameraSource::Picture {
                let fname = settings
                    .camera_picture
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "None".into());
                if ctx.action("Camera picture", &fname, "Pick an image file for the 3DS camera.", settings.camera_picture.is_some(), false, false) {
                    actions.push(Action::ChooseCameraPicture);
                }
            }
            {
                let mut mi = MicrophoneSource::ALL.iter().position(|&m| m == settings.microphone).unwrap_or(1);
                let names: Vec<&str> = MicrophoneSource::ALL.iter().map(|m| m.name()).collect();
                if ctx.choice(
                    "Microphone",
                    &mut mi,
                    &names,
                    1,
                    "What the console's microphone hears. Holding M blows into it.",
                    true,
                ) {
                    settings.microphone = MicrophoneSource::ALL[mi];
                }
            }
            ctx.action("Execution mode", "Native AOT + JIT", "Missing ARM and Thumb entries compile locally on first use.", false, true, false);
        });
        self.opt_focus = focus;
        self.opt_desc = desc;
    }

    fn draw_audio_tab(&mut self, ui: &mut egui::Ui, scale: f32, theme: Theme, settings: &mut Settings) {
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        two_pane_settings(ui, "audio_tab", scale, theme.accent, &mut focus, &mut desc, |ctx| {
            ctx.section("Sound");
            let mut pct = (settings.volume * 100.0).round() as i32;
            if ctx.int("Volume", &mut pct, 0, 100, 5, 100, "%", "The game's output volume.") {
                settings.volume = pct as f32 / 100.0;
            }
            ctx.toggle("Mute", &mut settings.mute, false, "Mutes all game audio.");
        });
        self.opt_focus = focus;
        self.opt_desc = desc;
    }

    fn draw_cheats_tab(
        &mut self,
        ui: &mut egui::Ui,
        scale: f32,
        theme: Theme,
        in_game: bool,
        title_id: u64,
        in_game_cheats: &[(String, bool, String, bool)],
        actions: &mut Vec<Action>,
    ) {
        let list: Vec<(String, bool, String, bool)> = if in_game {
            in_game_cheats.to_vec()
        } else {
            Vec::new()
        };
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        let active_list = if in_game {
            &list
        } else {
            self.launcher_cheats
                .as_ref()
                .filter(|(id, _)| *id == title_id)
                .map(|(_, v)| v)
                .unwrap_or(&list)
        };

        two_pane_settings(ui, "cheats_tab", scale, theme.accent, &mut focus, &mut desc, |ctx| {
            ctx.section("Experimental");
            ctx.action(
                "About cheats",
                "",
                "Cheats are experimental. A cheat can break your save or crash the game: back up your save in Saves and turn cheats off before reporting a bug.",
                false,
                false,
                false,
            );
            if ctx.action("Open cheats folder", "", "Opens the cheats folder next to PokeXY-Victor. Put Citra/Azahar cheat files (<TitleID>.txt) inside.", false, false, false) {
                actions.push(if in_game { Action::CheatsFolder } else { Action::CheatsFolderForTitle(title_id) });
            }
            if ctx.action("Reload cheats", "", "Re-reads cheats from the cheats folder.", false, false, false) {
                actions.push(if in_game { Action::ReloadCheats } else { Action::ReloadCheatsForTitle(title_id) });
            }

            if in_game {
                ctx.section("Add a cheat");
                ctx.ui.add(egui::TextEdit::singleline(&mut self.cheat_name).hint_text("Name"));
                ctx.ui.add(egui::TextEdit::multiline(&mut self.cheat_code).desired_rows(3)
                    .hint_text("00000000 00000000").font(egui::TextStyle::Monospace));
                if ctx.action("Add cheat", "", "Save this cheat for the active game.", false, self.cheat_code.trim().is_empty(), false) {
                    actions.push(Action::AddCheat(std::mem::take(&mut self.cheat_name), std::mem::take(&mut self.cheat_code)));
                }
            }
            if active_list.is_empty() {
                ctx.section("No cheats found");
                ctx.action(
                    "How to add cheats",
                    "",
                    "Put a Citra/Azahar cheat file (0004000000055D00.txt for X or 0004000000055E00.txt for Y) inside the \"cheats\" folder next to PokeXY-Victor.exe, then click Reload cheats.",
                    false,
                    false,
                    false,
                );
            } else {
                ctx.section("Cheats");
                for (i, (name, enabled, notes, _builtin)) in active_list.iter().enumerate() {
                    let mut on = *enabled;
                    let note = if notes.is_empty() {
                        "Turns this cheat on or off."
                    } else {
                        notes.as_str()
                    };
                    if ctx.toggle(name, &mut on, false, note) {
                        actions.push(if in_game {
                            Action::Cheat(i, on)
                        } else {
                            Action::CheatForTitle(title_id, i, on)
                        });
                    }
                }
            }
        });
        self.opt_focus = focus;
        self.opt_desc = desc;
    }

    fn session_tab(&mut self, ui: &mut egui::Ui, scale: f32, theme: Theme,
                   session: Option<&PauseView<'_>>, saves: bool, actions: &mut Vec<Action>) {
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        let id = if saves { "state_slots" } else { "session" };
        two_pane_settings(ui, id, scale, theme.accent, &mut focus, &mut desc, |ctx| {
            if saves {
                ctx.section("Save states");
                let mut slot = i32::from(self.slot.max(1));
                let changed = ctx.int("Slot", &mut slot, 1, 9, 1, 1, "", "Choose a snapshot slot for this game.");
                self.slot = slot as u8;
                let saved = session.and_then(|s| s.saved).filter(|_| !changed);
                ctx.section(if changed { "Checking slot…" } else { saved.unwrap_or("Empty slot") });
                if ctx.action("Save state", "F5", "Save the current moment, replacing any snapshot in this slot. Your regular game save stays separate.", false, changed, false) {
                    actions.push(Action::SaveState);
                }
                if ctx.action("Load state", "F8", "Resume this snapshot. Unsaved progress since then will be lost.", false, saved.is_none(), false) {
                    actions.push(Action::LoadState);
                }
                if let Some((text, since)) = &self.toast {
                    if since.elapsed().as_secs_f32() < 2.5 { ctx.ui.label(text.as_str()); }
                }
                return;
            }
            ctx.section(session.map_or("Paused", |s| s.name));
            for (label, key, hint, action) in [
                ("Resume", "Esc", "Continue playing.", Action::Resume),
                ("Fullscreen", "F11", "Switch between fullscreen and windowed mode.", Action::Fullscreen),
                ("Camera picture", "", "Choose a picture for the 3DS camera, such as a QR code.", Action::ChooseCameraPicture),
                ("Copy report", "", "Copy technical details for a bug report.", Action::CopyReport),
                ("Reset game", "", "Restart the game. Unsaved progress will be lost.", Action::Reset),
            ] {
                if ctx.action(label, key, hint, false, false, false) { actions.push(action); }
            }
            if let Some(s) = session {
                for job in s.jobs.iter().filter(|j| !j.stage().finished()) {
                    ctx.section(&job.name);
                    progress(ctx.ui, job);
                }
                if s.waiting > 0 { ctx.ui.label(format!("{} builds queued", s.waiting)); }
            }
        });
        self.opt_focus = focus;
        self.opt_desc = desc;
    }

    fn draw_quit_tab(&mut self, ui: &mut egui::Ui, scale: f32, theme: Theme, actions: &mut Vec<Action>) {
        let mut focus = self.opt_focus;
        let mut desc = self.opt_desc.clone();
        two_pane_settings(ui, "quit_tab", scale, theme.accent, &mut focus, &mut desc, |ctx| {
            ctx.section("Quit");
            if ctx.action(
                "Quit to Start Screen",
                "",
                "Leaves the game and goes back to the PokeXY-Victor start screen. Progress since your last save is lost.",
                false,
                false,
                false,
            ) {
                self.settings_open = false;
                actions.push(Action::Library);
            }
            if ctx.action(
                "Quit to Desktop",
                "",
                "Closes PokeXY-Victor. Progress since your last save is lost.",
                false,
                false,
                false,
            ) {
                actions.push(Action::Quit);
            }
        });
        self.opt_focus = focus;
        self.opt_desc = desc;
    }
}
