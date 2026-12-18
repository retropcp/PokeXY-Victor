// Top bar, background panorama + animated sparkles, Saves, Settings, About, bottom bar, and modals.

impl Menus {
    pub fn handle_drop(&mut self, path: &Path, root: Option<&Path>) {
        if self.tab == 0 {
            let dir = if path.is_dir() { path.to_path_buf() } else { path.parent().unwrap_or(path).to_path_buf() };
            self.setup_source = Some(dir);
            self.setup_error = None;
        } else if self.tab == 1 {
            if let Some(r) = root {
                let id = if self.selected != 0 { self.selected } else { X_ID };
                if path.is_dir() && path.join("main").is_file() {
                    let saves = crate::storage::savedata_dir(r, id);
                    let backups = crate::storage::backups_dir(r, id);
                    if let Err(e) = std::fs::create_dir_all(&saves) {
                        self.save_notice = Some((true, e.to_string()));
                    } else {
                        match crate::storage::restore_backup(r, id, path) {
                            Ok(_) => {
                                self.save_notice = Some((false, "Save imported. Previous data is in Backups.".into()));
                                self.summary = None;
                                self.backups_cache = None;
                            }
                            Err(e) => self.save_notice = Some((true, e.to_string())),
                        }
                        let _ = backups;
                    }
                }
            }
        }
    }

    pub fn library(
        &mut self,
        ui: &mut egui::Ui,
        library: &Library,
        settings: &mut Settings,
        jobs: &[Job],
        waiting: &[Wanted],
        root: Option<&Path>,
        controller: Option<&str>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        self.play_fullscreen_default = settings.fullscreen;

        // Poll background setup copy job
        if let Some(sj) = &self.setup_job {
            match sj.phase() {
                crate::storage::SetupPhase::Copying { .. } => {
                    ui.ctx().request_repaint();
                }
                crate::storage::SetupPhase::Done(extracted) => {
                    self.setup_job = None;
                    self.changing_folder = false;
                    self.setup_error = None;
                    actions.push(Action::SetupFinished(extracted));
                }
                crate::storage::SetupPhase::Failed(err) => {
                    self.setup_job = None;
                    self.setup_error = Some(err);
                }
            }
        }

        let games: Vec<_> = library
            .games
            .iter()
            .filter(|g| edition(g.program_id).is_some() && g.problem.is_none())
            .collect();
        let game = games
            .iter()
            .copied()
            .find(|g| g.program_id == self.selected)
            .or_else(|| games.first().copied());
        let id = game.map_or(X_ID, |g| g.program_id);
        let red = id == Y_ID;
        let theme = Theme::of(red);

        // Once setup finishes scanning extracted/, auto-start compilation if needed
        if self.pending_auto_compile && !library.is_scanning() {
            self.pending_auto_compile = false;
            let to_compile: Vec<Wanted> = games
                .iter()
                .filter(|g| verified(g) && (!g.recompiled || g.outdated))
                .map(|g| g.wanted())
                .collect();
            if !to_compile.is_empty() {
                actions.push(Action::Recompile(to_compile));
            }
        }

        if self.scene.as_ref().is_none_or(|(y, _)| *y != red) {
            let bytes: &[u8] = if red { include_bytes!("../y.png") } else { include_bytes!("../x.png") };
            let img = image::load_from_memory(bytes).expect("bundled panorama").into_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            self.scene = Some((red, ui.ctx().load_texture("Kalos", pixels, egui::TextureOptions::LINEAR)));
        }

        if self.summary.as_ref().is_none_or(|(last, when, _, _)| *last != id || when.elapsed().as_secs() >= 5) {
            let (st, bytes) = crate::storage::save_stats(root, id);
            self.summary = Some((id, std::time::Instant::now(), st, bytes));
        }
        let (_, _, save_status, save_bytes) = self.summary.as_ref().unwrap().clone();

        if self.tab == 1 && self.backups_cache.as_ref().is_none_or(|(last, when, _)| *last != id || when.elapsed().as_secs() >= 3) {
            let list = root.map(|r| crate::storage::list_backups(r, id)).unwrap_or_default();
            self.backups_cache = Some((id, std::time::Instant::now(), list));
        }

        if self.tab == 2 && self.section == 4 && self.launcher_cheats.as_ref().is_none_or(|(cid, _)| *cid != id) {
            let loaded = root
                .map(|r| {
                    zakuro_core::cheats::load(&zakuro_core::cheats::path(r, id))
                        .into_iter()
                        .map(|c| (c.name, c.enabled, c.notes.join("\n"), c.builtin))
                        .collect()
                })
                .unwrap_or_default();
            self.launcher_cheats = Some((id, loaded));
        }

        let job = jobs.iter().find(|j| j.program_id == id);
        let queued = waiting.iter().any(|w| w.program_id == id);
        let ready = game.is_some_and(|g| verified(g) && g.recompiled && !g.outdated);
        let busy = self.setup_job.is_some() || queued || job.is_some_and(|j| !j.stage().finished());

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(INK)).show(ui, |ui| {
            let size = ui.available_size();
            let scale = (size.x / 1280.).min(size.y / 720.).max(0.68);
            let design = vec2(1280., 720.) * scale;
            let start = ui.min_rect().min + (size - design).max(Vec2::ZERO) * 0.5;
            let time = ui.ctx().input(|i| i.time);
            ui.ctx().request_repaint();

            let mut bar_dot;
            let mut bar_text;
            {
                let c = Canvas { ui, origin: start, scale, theme };
                let painter = ui.painter();

                // Background panorama + left gradient shade + animated sparkles on tower gems
                let image_rect = c.rect(0., 64., 1280., 608.);
                painter.image(
                    self.scene.as_ref().unwrap().1.id(),
                    image_rect,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                c.draw_tower_sparkles(time);
                c.draw_left_fade(image_rect);
                if self.tab != 0 {
                    painter.rect_filled(image_rect, 0., Color32::from_rgba_unmultiplied(21, 19, 39, 214));
                }

                // Top Bar (64px)
                let top_rect = c.rect(0., 0., 1280., 64.);
                painter.rect_filled(top_rect, 0., TOPBAR_BG);
                painter.line_segment(
                    [c.point(0., 64.), c.point(1280., 64.)],
                    Stroke::new(1.2 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                );

                // Allow dragging the borderless window from the top bar
                let drag_resp = ui.interact(top_rect, ui.id().with("topbar_drag"), egui::Sense::drag());
                if drag_resp.drag_started() {
                    actions.push(Action::DragWindow);
                }

                let brand_end_x = c.brand();
                if games.iter().any(|g| g.program_id != id)
                    && c.button(brand_end_x + 22., 14., 124., 36., if red { "Switch to X" } else { "Switch to Y" }, Glyph::None, false)
                {
                    self.selected = if red { X_ID } else { Y_ID };
                    self.launcher_cheats = None;
                }

                // 4 Top Tabs: Home, Saves, Settings, About (NO Mods tab)
                let tabs = ["Home", "Saves", "Settings", "About"];
                let mut tx = 1280. - 36.;
                let widths: Vec<f32> = tabs.iter().map(|lbl| c.measure(15., lbl) + 32.).collect();
                let total_tabs_w: f32 = widths.iter().sum::<f32>() + (tabs.len() as f32 - 1.) * 4.;
                tx = (tx - total_tabs_w).max(brand_end_x + 160.);

                let prev_tab = self.tab;
                for (i, (&label, &tw)) in tabs.iter().zip(&widths).enumerate() {
                    let r = c.rect(tx, 12., tw, 40.);
                    let en = !busy || i != 2;
                    let sense = if en { egui::Sense::click() } else { egui::Sense::hover() };
                    let mut resp = ui.interact(r, ui.id().with(("top_tab", i)), sense);
                    if en {
                        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                    if en && resp.clicked() {
                        self.tab = i;
                    }
                    let cur = self.tab == i;
                    if cur {
                        painter.rect_filled(r, 7. * scale, theme.accent.gamma_multiply(0.16));
                        painter.rect_filled(c.rect(tx + tw / 2. - 12., 50., 24., 3.), 1.5 * scale, theme.accent);
                    } else if en && resp.hovered() {
                        painter.rect_filled(r, 10. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
                    }
                    let col = if cur {
                        theme.accent_hi
                    } else if !en {
                        Color32::from_rgba_unmultiplied(185, 174, 204, 110)
                    } else {
                        SOFT
                    };
                    painter.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(15. * scale), col);
                    tx += tw + 4.;
                }

                // Keyboard Q/E tab switching when not in Settings or popup
                if self.play_prompt.is_none() && !self.confirm_delete_files && self.confirm_restore_backup.is_none() && self.rebinding.is_none() && self.rebinding_pad.is_none() && self.tab != 2 {
                    let step: i32 = ui.input(|inp| {
                        if inp.key_pressed(egui::Key::E) { 1 } else if inp.key_pressed(egui::Key::Q) { -1 } else { 0 }
                    });
                    if step != 0 {
                        self.tab = (self.tab as isize + step as isize).rem_euclid(4) as usize;
                    }
                }
                if self.tab != prev_tab {
                    self.rebinding = None;
                    self.rebinding_pad = None;
                    self.controls_sub = false;
                    self.opt_focus = 0;
                    self.opt_desc.clear();
                }

                bar_dot = if ready && !busy { GREEN } else { theme.accent };
                bar_text = if library.is_scanning() {
                    "Checking game files…".to_owned()
                } else if busy {
                    "Setting up and compiling native game code…".to_owned()
                } else if job.is_some_and(|j| matches!(j.stage(), Stage::Failed(_))) {
                    bar_dot = ERR_RED;
                    "Compilation failed · see Logs in About".to_owned()
                } else if ready {
                    "All set · game files checked · game code built".to_owned()
                } else if game.is_some_and(|g| verified(g) && g.recompiled && g.outdated) {
                    "The game code needs a rebuild".to_owned()
                } else if game.is_some_and(verified) {
                    "Game files checked · ready to compile".to_owned()
                } else {
                    "Set up the game files to play".to_owned()
                };

                if self.tab == 0 {
                    let prob = library
                        .games
                        .iter()
                        .find_map(|g| g.problem.as_deref())
                        .or_else(|| (settings.games.is_some() && game.is_none()).then_some("No supported Pokémon X or Y image in this folder."));
                    c.home(self, game, &save_status, controller, library.is_scanning(), prob, job, queued, &mut actions);
                } else if self.tab >= 3 {
                    self.draw_about_tab(&c, &mut actions);
                    if let Some(saved_msg) = &self.logs_saved {
                        bar_dot = GREEN;
                        bar_text = saved_msg.clone();
                    } else {
                        bar_dot = LILAC;
                        bar_text = "Thank you for playing!".into();
                    }
                }
            }

            if self.tab == 1 {
                self.draw_saves_tab(ui, start, scale, theme, id, &save_status, save_bytes, root, &mut actions);
                bar_dot = LILAC;
                bar_text = "Saves live in the save folder next to PokeXY-Victor".into();
            } else if self.tab == 2 {
                let s_rect = Rect::from_min_size(start + vec2(40., 76.) * scale, vec2(1200., 584.) * scale);
                self.draw_settings_panel(
                    ui,
                    s_rect,
                    scale,
                    theme,
                    false,
                    settings,
                    root,
                    id,
                    &[],
                    controller,
                    None,
                    &mut actions,
                );
                bar_dot = LILAC;
                bar_text = "Settings are saved as you change them · in game: F1".into();
            }

            // Bottom bar (48px: y = 672..720)
            {
                let c = Canvas { ui, origin: start, scale, theme };
                let painter = ui.painter();
                painter.rect_filled(c.rect(0., 672., 1280., 48.), 0., BOTTOMBAR_BG);
                painter.line_segment(
                    [c.point(0., 672.), c.point(1280., 672.)],
                    Stroke::new(1.2 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                );
                painter.circle_filled(c.point(32., 696.), 4.5 * scale, bar_dot);
                c.text(46., 696., 14., SOFT, &bar_text);
            }

            // Modals (Play Fullscreen/Windowed, Delete Game Files, Restore Backup)
            self.draw_launcher_modals(ui, scale, theme, root, id, settings, &mut actions);
        });

        actions
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_saves_tab(
        &mut self,
        ui: &mut egui::Ui,
        origin: Pos2,
        scale: f32,
        theme: Theme,
        id: u64,
        save_status: &str,
        save_bytes: u64,
        root: Option<&Path>,
        actions: &mut Vec<Action>,
    ) {
        use crate::storage::Operation::*;
        let x = 56.;
        let gap = 20.;
        let cw = (1280. - 112. - gap) / 2.;
        let y = 88.;
        let h = 672. - 24. - y;
        let rx = x + cw + gap;
        let list_rect;

        {
            let c = Canvas { ui, origin, scale, theme };

            // Left card: Saves
            c.panel(x, y, cw, h, PANEL_BG, Color32::from_rgba_unmultiplied(255, 255, 255, 28), 9.);
            let mut ly = y + 22.;
            ly += c.text_top(x + 26., ly, 32., TEXT, "Saves") + 12.;
            c.panel(
                x + 26.,
                ly,
                cw - 52.,
                96.,
                Color32::from_rgba_unmultiplied(189, 174, 255, 26),
                Color32::from_rgba_unmultiplied(189, 174, 255, 90),
                14.,
            );
            c.text_top(x + 44., ly + 14., 12., LILAC, "CURRENT SAVE");
            c.text_top(x + 44., ly + 32., 20., TEXT, save_status);
            if save_bytes > 0 {
                let sub = format!("{} · save/savedata/{id:016X}", crate::storage::fmt_size(save_bytes));
                c.text_top(x + 44., ly + 66., 13., SOFT, &sub);
            }
            ly += 112.;

            let mut bx = x + 26.;
            let imp_w = 166.;
            if c.button(bx, ly, imp_w, 46., "Import save...", Glyph::Up, true) {
                actions.push(Action::Manage(id, Import));
            }
            bx += imp_w + 10.;
            let exp_w = 152.;
            if c.button_ex(bx, ly, exp_w, 46., "Export (.zip)", Glyph::Down, BtnKind::Secondary, save_bytes > 0) {
                actions.push(Action::Manage(id, Export));
            }
            bx += exp_w + 10.;
            if c.button(bx, ly, 146., 46., "Open folder", Glyph::Folder, false) {
                actions.push(Action::Saves(id));
            }
            ly += 64.;

            let info = "Where from: a Checkpoint / JKSV backup from your 3DS, a save from Citra or Azahar, or another copy of PokeXY-Victor. Choose the folder holding the file \"main\", or drop it on this window. Your current save becomes a backup first, so nothing is lost.";
            let fh = c.text_wrapped(x + 46., ly + 16., cw - 92., 14., SOFT, info);
            c.panel(
                x + 26.,
                ly,
                cw - 52.,
                fh + 32.,
                Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                14.,
            );
            c.text_wrapped(x + 46., ly + 16., cw - 92., 14., SOFT, info);
            ly += fh + 48.;

            if let Some((is_err, msg)) = &self.save_notice {
                c.text_wrapped(x + 26., ly, cw - 52., 14., if *is_err { ERR_RED } else { GREEN }, msg);
            }

            // Right card: Backups
            c.panel(rx, y, cw, h, PANEL_BG, Color32::from_rgba_unmultiplied(255, 255, 255, 28), 9.);
            c.text_top(rx + 26., y + 22., 24., TEXT, "Backups");
            let bw = c.measure(24., "Backups");
            c.text_top(rx + 36. + bw, y + 30., 13., MUTED, "made on their own before an import or a restore");
            if c.button(rx + cw - 156., y + 18., 130., 36., "Back up now", Glyph::None, false) {
                actions.push(Action::Manage(id, Backup));
            }

            list_rect = c.rect(rx + 20., y + 70., cw - 40., h - 90.);
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
        let backups = self
            .backups_cache
            .as_ref()
            .map(|(_, _, b)| b.clone())
            .unwrap_or_default();
        let _ = root;
        egui::ScrollArea::vertical().id_salt("saves_backups").auto_shrink([false, false]).show(&mut child, |u| {
            if backups.is_empty() {
                u.add_space(8. * scale);
                u.label(RichText::new("No backups yet.").size(14. * scale).color(MUTED));
                return;
            }
            for (i, b) in backups.iter().enumerate() {
                let rw = list_rect.width() - 16. * scale;
                let rh = 58. * scale;
                let (row_r, _) = u.allocate_exact_size(vec2(rw, rh), egui::Sense::hover());
                let rp = u.painter();
                rp.rect_filled(row_r, 12. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 13));
                let rc = Canvas { ui: u, origin: row_r.min, scale, theme };
                rc.icon(Glyph::Restore, 26., 29., 20., MUTED);
                rc.text_top(50., 9., 15., TEXT, &b.label);
                rc.text_top(50., 32., 12., MUTED, &b.display_path);
                let btn_r = rc.rect((rw / scale) - 128., 11., 116., 36.);
                let resp = u
                    .interact(btn_r, u.id().with(("restore_btn", i)), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let hot = resp.hovered();
                u.painter().rect_filled(
                    btn_r,
                    8. * scale,
                    if hot { Color32::from_rgba_unmultiplied(255, 255, 255, 34) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 16) },
                );
                u.painter().rect_stroke(
                    btn_r,
                    8. * scale,
                    Stroke::new(1.2 * scale, if hot { theme.accent } else { Color32::from_rgba_unmultiplied(255, 255, 255, 42) }),
                    StrokeKind::Inside,
                );
                u.painter().text(btn_r.center(), Align2::CENTER_CENTER, "Restore", FontId::proportional(14. * scale), TEXT);
                if resp.clicked() {
                    self.confirm_restore_backup = Some(b.dir.clone());
                }
                u.add_space(8. * scale);
            }
        });
    }

    fn draw_about_tab(&self, c: &Canvas<'_>, actions: &mut Vec<Action>) {
        let x = 72.;
        let w = 760.;
        let mut y = 100.;
        y += c.text_top(x, y, 40., TEXT, "PokeXY-Victor") + 4.;
        y += c.text_top(x, y, 16., c.theme.accent_hi, &format!("Version {}", VERSION_STR.trim_start_matches('v'))) + 18.;
        let about = "PokeXY-Victor is independently maintained by retropcp. It runs Pokémon X and Pokémon Y on PC by translating the original game code into native PC code.\n\nIt builds on 3dsrecomp and Zakuro by fearkov, with Citra as a reference and launcher design adapted from PokeLA-Victor.\n\nGame files and fonts are not included. Pokémon and Nintendo 3DS are trademarks of their respective owners. This project is not affiliated with the trademark owners.";
        y += c.text_wrapped(x, y, w, 16., SOFT, about) + 26.;

        let b1_w = 210.;
        if c.button(x, y, b1_w, 48., "Project page (GitHub)", Glyph::None, false) {
            actions.push(Action::OpenUrl(PROJECT_URL.into()));
        }
        let b2_x = x + b1_w + 12.;
        let b2_w = 186.;
        if c.button(b2_x, y, b2_w, 48., "Report a problem", Glyph::None, false) {
            actions.push(Action::OpenUrl(format!("{PROJECT_URL}/issues")));
        }
        let b3_x = b2_x + b2_w + 12.;
        if c.button(b3_x, y, 224., 48., "Open the logs folder", Glyph::Folder, false) {
            actions.push(Action::Logs);
        }
        y += 60.;
        let sl_w = 186.;
        if c.button(x, y, sl_w, 48., "Save logs to...", Glyph::Disk, false) {
            actions.push(Action::SaveLogsTo);
        }
        c.text_top(
            x + sl_w + 14.,
            y + 15.,
            14.,
            MUTED,
            "Copies the logs and settings to a folder you pick, to attach to a bug report.",
        );
    }

    fn draw_launcher_modals(
        &mut self,
        ui: &mut egui::Ui,
        scale: f32,
        theme: Theme,
        root: Option<&Path>,
        id: u64,
        settings: &mut Settings,
        actions: &mut Vec<Action>,
    ) {
        let ctx = ui.ctx().clone();

        // 1. Play game -> Full screen or Windowed prompt
        if let Some(path) = self.play_prompt.clone() {
            if settings.screen_mode_set {
                self.play_prompt = None;
                actions.push(Action::SetFullscreen(settings.fullscreen));
                actions.push(Action::Play(path));
            } else {
                let mut close = false;
                let mut pick: Option<bool> = None;
                draw_modal(&ctx, "screen_mode_modal", scale, theme.accent, |u| {
                    u.set_width(480. * scale);
                    u.label(RichText::new("How do you want to play?").size(22. * scale).color(TEXT));
                    u.add_space(16. * scale);
                    u.horizontal(|hu| {
                        let bw = 228. * scale;
                        let bh = 48. * scale;
                        let draw_opt = |bu: &mut egui::Ui, label: &str, primary: bool| -> bool {
                            let (r, resp) = bu.allocate_exact_size(vec2(bw, bh), egui::Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let fill = if primary {
                                if resp.hovered() { theme.accent_hi } else { theme.accent }
                            } else if resp.hovered() {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 34)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                            };
                            bu.painter().rect_filled(r, 9. * scale, fill);
                            if !primary {
                                bu.painter().rect_stroke(
                                    r,
                                    9. * scale,
                                    Stroke::new(1.2 * scale, if resp.hovered() { theme.accent } else { Color32::from_rgba_unmultiplied(255, 255, 255, 42) }),
                                    StrokeKind::Inside,
                                );
                            }
                            bu.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(16. * scale),
                                if primary { INK } else { TEXT },
                            );
                            resp.clicked()
                        };
                        if draw_opt(hu, "Full screen", settings.fullscreen) {
                            pick = Some(true);
                        }
                        hu.add_space(14. * scale);
                        if draw_opt(hu, "Window", !settings.fullscreen) {
                            pick = Some(false);
                        }
                    });
                    u.add_space(14. * scale);
                    let mut dummy = usize::MAX;
                    let mut oc = OptContext::new(u, scale, theme.accent, &mut dummy);
                    let mut dont_ask = self.play_dont_ask;
                    if oc.toggle(
                        "Don't ask again (F1 > Video)",
                        &mut dont_ask,
                        false,
                        "",
                    ) {
                        self.play_dont_ask = dont_ask;
                    }
                    u.add_space(6. * scale);
                    if u.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
                if let Some(fs) = pick {
                    settings.fullscreen = fs;
                    settings.screen_mode_set = self.play_dont_ask;
                    settings.save();
                    self.play_prompt = None;
                    actions.push(Action::SetFullscreen(fs));
                    actions.push(Action::Play(path));
                } else if close {
                    self.play_prompt = None;
                }
            }
        }

        // 2. Delete game files modal
        if self.confirm_delete_files {
            let gb = root.map(crate::storage::extracted_size_bytes).unwrap_or(0) as f64 / 1e9;
            let mut close = false;
            draw_modal(&ctx, "delete_files_modal", scale, theme.accent, |u| {
                u.set_width(480. * scale);
                u.label(RichText::new("Are you sure?").size(22. * scale).color(Color32::from_rgb(255, 184, 102)));
                u.add_space(8. * scale);
                u.add(
                    egui::Label::new(
                        RichText::new(format!("This deletes PokeXY-Victor's copy of the game files ({gb:.1} GB)."))
                            .size(15. * scale)
                            .color(TEXT),
                    )
                    .wrap_mode(egui::TextWrapMode::Wrap),
                );
                u.add_space(4. * scale);
                u.label(
                    RichText::new("Saves and settings are kept. Your own game files aren't touched.")
                        .size(13.5 * scale)
                        .color(MUTED),
                );
                u.add_space(18. * scale);
                u.horizontal(|hu| {
                    let bw = 228. * scale;
                    let bh = 44. * scale;
                    let (r1, resp1) = hu.allocate_exact_size(vec2(bw, bh), egui::Sense::click());
                    let resp1 = resp1.on_hover_cursor(egui::CursorIcon::PointingHand);
                    hu.painter().rect_filled(r1, 8. * scale, Color32::from_rgba_unmultiplied(255, 110, 95, if resp1.hovered() { 95 } else { 55 }));
                    hu.painter().text(r1.center(), Align2::CENTER_CENTER, "Delete", FontId::proportional(15. * scale), TEXT);
                    if resp1.clicked() {
                        actions.push(Action::DeleteGameFiles);
                        close = true;
                    }
                    hu.add_space(14. * scale);
                    let (r2, resp2) = hu.allocate_exact_size(vec2(bw, bh), egui::Sense::click());
                    let resp2 = resp2.on_hover_cursor(egui::CursorIcon::PointingHand);
                    hu.painter().rect_filled(r2, 8. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, if resp2.hovered() { 34 } else { 18 }));
                    hu.painter().text(r2.center(), Align2::CENTER_CENTER, "Cancel", FontId::proportional(15. * scale), TEXT);
                    if resp2.clicked() || hu.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
            if close {
                self.confirm_delete_files = false;
            }
        }

        // 3. Restore backup modal
        if let Some(bdir) = self.confirm_restore_backup.clone() {
            let mut close = false;
            draw_modal(&ctx, "restore_backup_modal", scale, theme.accent, |u| {
                u.set_width(460. * scale);
                u.label(RichText::new("Restore this backup?").size(22. * scale).color(TEXT));
                u.add_space(6. * scale);
                u.label(RichText::new("The save you have now becomes a backup too.").size(14. * scale).color(MUTED));
                u.add_space(16. * scale);
                u.horizontal(|hu| {
                    let bw = 218. * scale;
                    let bh = 44. * scale;
                    let (r1, resp1) = hu.allocate_exact_size(vec2(bw, bh), egui::Sense::click());
                    let resp1 = resp1.on_hover_cursor(egui::CursorIcon::PointingHand);
                    hu.painter().rect_filled(r1, 8. * scale, if resp1.hovered() { theme.accent_hi } else { theme.accent });
                    hu.painter().text(r1.center(), Align2::CENTER_CENTER, "Restore", FontId::proportional(15. * scale), INK);
                    if resp1.clicked() {
                        actions.push(Action::RestoreBackup(id, bdir.clone()));
                        close = true;
                    }
                    hu.add_space(14. * scale);
                    let (r2, resp2) = hu.allocate_exact_size(vec2(bw, bh), egui::Sense::click());
                    let resp2 = resp2.on_hover_cursor(egui::CursorIcon::PointingHand);
                    hu.painter().rect_filled(r2, 8. * scale, Color32::from_rgba_unmultiplied(255, 255, 255, if resp2.hovered() { 34 } else { 18 }));
                    hu.painter().text(r2.center(), Align2::CENTER_CENTER, "Cancel", FontId::proportional(15. * scale), TEXT);
                    if resp2.clicked() || hu.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
            if close {
                self.confirm_restore_backup = None;
            }
        }
    }
}

fn draw_modal(
    ctx: &egui::Context,
    title_id: &str,
    scale: f32,
    accent: Color32,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(egui::Id::new(title_id).with("dim"))
        .fixed_pos(Pos2::ZERO)
        .order(egui::Order::Middle)
        .show(ctx, |u| {
            let sr = ctx.content_rect();
            u.painter().rect_filled(sr, 0., Color32::from_rgba_unmultiplied(11, 9, 25, 200));
            let _ = u.interact(sr, u.id().with("block"), egui::Sense::click());
        });
    egui::Window::new(title_id)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(22, 19, 37, 248))
                .stroke(Stroke::new(1.5 * scale, accent.gamma_multiply(0.55)))
                .corner_radius(16. * scale)
                .inner_margin(egui::Margin::symmetric((32. * scale) as i8, (26. * scale) as i8)),
        )
        .show(ctx, body);
}
