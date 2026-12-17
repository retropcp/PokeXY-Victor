use crate::library::Game;
use crate::storage::SetupPhase;

fn verified(game: &Game) -> bool {
    game.update.as_ref().is_some_and(|u| is_v15(game.program_id, u.version))
}

impl Canvas<'_> {
    fn note(&self, x: f32, y: f32, w: f32, text: String) {
        let h = self.text_wrapped(x + 20., y + 40., w - 40., 14., SOFT, &text);
        self.panel(
            x,
            y,
            w,
            h + 56.,
            Color32::from_rgba_unmultiplied(40, 12, 10, 220),
            Color32::from_rgba_unmultiplied(255, 138, 112, 90),
            9.,
        );
        self.text_top(x + 20., y + 14., 15.5, ERR_RED, "Setup didn't finish");
        self.text_wrapped(x + 20., y + 40., w - 40., 14., SOFT, &text);
    }

    #[allow(clippy::too_many_arguments)]
    fn home(
        &self,
        menus: &mut Menus,
        game: Option<&Game>,
        save: &str,
        controller: Option<&str>,
        scanning: bool,
        problem: Option<&str>,
        job: Option<&Job>,
        waiting: bool,
        actions: &mut Vec<Action>,
    ) {
        let x = 56.;
        let w = 630.;
        let setup_phase = menus.setup_job.as_ref().map(|j| j.phase());
        let copying = matches!(setup_phase, Some(SetupPhase::Copying { .. }));
        let compiling = waiting || job.is_some_and(|j| !j.stage().finished());
        let busy = copying || compiling;

        if scanning && !busy {
            self.page_title(x, 104., "KALOS   /   CHECKING", "Checking game files…");
            return;
        }

        if busy {
            let is_rebuild = !copying && game.is_some_and(|g| g.recompiled && g.outdated);
            self.page_title(
                x,
                104.,
                if is_rebuild { "AFTER AN UPDATE · ONLY CHANGED CODE" } else { "FIRST TIME · ONLY ONCE" },
                if is_rebuild { "Rebuilding game code" } else { "Getting the game ready" },
            );
            self.text_wrapped(
                x,
                194.,
                w,
                16.,
                SOFT,
                if is_rebuild {
                    "Compiling only the game code that changed since the last build. Unchanged objects are reused automatically."
                } else {
                    "Your game files are copied and the game's code is compiled for your processor. You can leave this window open and do something else."
                },
            );

            let (frac, step_idx, now_text) = if let Some(SetupPhase::Copying { done, total }) = setup_phase {
                let f = (done as f32 / total as f32).clamp(0., 1.) * 0.15;
                (f, 0usize, "Reading your game files".to_owned())
            } else if let Some(j) = job {
                let st = j.stage();
                let (sidx, txt) = match &st {
                    Stage::Warming => (2, "Preparing startup code and shaders".to_owned()),
                    Stage::Generating => (1, "Translating ARM code".to_owned()),
                    Stage::Compiling { done, total } => (1, format!("Compiling the game's code ({done} of {total})")),
                    Stage::Downloading(_) => (1, "Preparing Zig".to_owned()),
                    _ => (2, "Installing native library".to_owned()),
                };
                (0.15 + st.fraction().clamp(0., 1.) * 0.85, sidx, txt)
            } else {
                (0.15, 1, "Waiting to compile".to_owned())
            };

            let cy = 262.;
            let ch = 224.;
            self.panel(x, cy, w, ch, PANEL_BG, Color32::from_rgba_unmultiplied(255, 255, 255, 28), 9.);
            let pct = format!("{}%", (frac * 100.0).round() as i32);
            self.text_top(x + 24., cy + 16., 30., self.theme.accent_hi, &pct);
            let pct_w = self.measure(30., &pct);
            self.text_top(x + 36. + pct_w, cy + 24., 15., SOFT, &now_text);

            if let Some(j) = job {
                let secs = j.elapsed().as_secs();
                let mut tm = format!("Time: {:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60);
                if let Stage::Compiling { done, total } = j.stage() {
                    if secs >= 10 && done >= 2 && done < total {
                        let rem = (secs as f64) * ((total - done) as f64) / (done as f64);
                        let mins = (rem / 60.0).ceil().max(1.0) as u64;
                        tm.push_str(&format!(" ~{mins} min"));
                    }
                }
                let tw = self.measure(16., &tm);
                self.text_top(x + w - 24. - tw, cy + 22., 16., TEXT, &tm);
            }

            let by = cy + 68.;
            let p = self.ui.painter();
            p.rect_filled(self.rect(x + 24., by, w - 48., 12.), 6. * self.scale, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
            if frac > 0.0 {
                let bw = (w - 48.) * frac.clamp(0., 1.);
                let bar_rect = self.rect(x + 24., by, bw, 12.);
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(bar_rect.left_top(), LILAC);
                mesh.colored_vertex(bar_rect.right_top(), self.accent());
                mesh.colored_vertex(bar_rect.right_bottom(), self.accent());
                mesh.colored_vertex(bar_rect.left_bottom(), LILAC);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(egui::Shape::mesh(mesh));
            }

            let steps = [
                "Read and copy your game files",
                "Compile the game's code (the longest part)",
                "Install native library",
            ];
            for (i, label) in steps.iter().enumerate() {
                let ly = by + 28. + i as f32 * 34.;
                let col = if i < step_idx {
                    TEXT
                } else if i == step_idx {
                    self.theme.accent_hi
                } else {
                    MUTED
                };
                if i < step_idx {
                    self.icon(Glyph::Check, x + 36., ly + 10., 20., GREEN);
                } else if i == step_idx {
                    p.circle_stroke(self.point(x + 36., ly + 10.), 8. * self.scale, Stroke::new(2.2 * self.scale, self.theme.accent_hi));
                } else {
                    p.circle_stroke(self.point(x + 36., ly + 10.), 8. * self.scale, Stroke::new(1.6 * self.scale, MUTED));
                }
                self.text_top(x + 56., ly, 15., col, label);
            }

            if self.button(x, cy + ch + 24., 130., 48., "Cancel", Glyph::None, false) {
                if let Some(sj) = &menus.setup_job {
                    sj.cancel();
                }
                if let Some(g) = game {
                    actions.push(Action::CancelRecompile(g.program_id));
                }
            }
            return;
        }

        let valid = game.is_some_and(verified);
        let ready = valid && game.is_some_and(|g| g.recompiled && !g.outdated);

        if !ready || menus.changing_folder {
            let need_compile = valid && game.is_some() && !menus.changing_folder;
            let is_rebuild = need_compile && game.is_some_and(|g| g.recompiled && g.outdated);
            self.page_title(
                x,
                104.,
                if is_rebuild {
                    "AFTER AN UPDATE"
                } else if need_compile {
                    "ALMOST READY"
                } else {
                    "SET UP"
                },
                if is_rebuild {
                    "The game code needs a rebuild"
                } else if need_compile {
                    "Compile the game code"
                } else {
                    "Let's set the game up"
                },
            );

            let what = if is_rebuild {
                "This version of PokeXY-Victor changed how the game code runs or builds. Your game files are already here: only the changed code is compiled again."
            } else if need_compile {
                "Your game files are already in the extracted folder. Compile the game's native code locally with Zig to play."
            } else {
                "Choose the folder with your own copy of Pokémon X or Pokémon Y:\n· decrypted base game (.3ds, .cci, .cxi, or .cia);\n· matching decrypted v1.5 update (.cia).\nYou can also drop the folder on this window. Files are copied into extracted next to PokeXY-Victor."
            };
            let ty = 196. + self.text_wrapped(x, 196., w, 15.5, SOFT, what) + 22.;

            let btn_y = if !need_compile {
                self.panel(x, ty, w, 64., PANEL_BG, Color32::from_rgba_unmultiplied(255, 255, 255, 28), 9.);
                let src_text = menus
                    .setup_source
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "No folder chosen yet".to_owned());
                self.icon(Glyph::Folder, x + 30., ty + 32., 22., if menus.setup_source.is_some() { LILAC } else { MUTED });
                let p = self.ui.painter();
                let clip = self.rect(x + 50., ty, w - 196., 64.);
                let galley = p.layout_no_wrap(
                    src_text,
                    FontId::proportional(15. * self.scale),
                    if menus.setup_source.is_some() { TEXT } else { MUTED },
                );
                p.with_clip_rect(clip).galley(
                    self.point(x + 52., ty + 32. - galley.size().y / (2. * self.scale)),
                    galley,
                    TEXT,
                );
                if self.button(x + w - 138., ty + 12., 124., 40., "Choose...", Glyph::None, false) {
                    actions.push(Action::PickSetupFolder);
                }
                ty + 84.
            } else {
                ty
            };

            let can_go = if need_compile { true } else { menus.setup_source.is_some() };
            let setup_lbl = if is_rebuild {
                "Compile now"
            } else if need_compile {
                "Compile game"
            } else {
                "Set up the game"
            };
            let setup_w = self.measure(16.5, setup_lbl) + 64.;
            if self.button_ex(x, btn_y, setup_w, 54., setup_lbl, Glyph::Play, BtnKind::Primary, can_go) {
                if need_compile {
                    if let Some(g) = game {
                        actions.push(Action::Recompile(vec![g.wanted()]));
                    }
                } else if let Some(src) = menus.setup_source.clone() {
                    actions.push(Action::SetupGame(src));
                }
            }
            if menus.changing_folder && ready {
                if self.button_ex(x + setup_w + 16., btn_y + 7., 104., 40., "Cancel", Glyph::None, BtnKind::Ghost, true) {
                    menus.changing_folder = false;
                }
            }

            let err = menus.setup_error.clone().or_else(|| {
                if let Some(Stage::Failed(e)) = job.map(Job::stage) {
                    Some(e)
                } else if game.is_some_and(|g| g.update.is_some()) && !valid {
                    Some("Update mismatch. Select the v1.5 update for this edition.".into())
                } else {
                    problem.map(str::to_owned)
                }
            });
            if let Some(err) = err {
                self.note(x, btn_y + 74., w, err);
            }
            return;
        }

        // ---- Ready view (exact PokeLA-Victor Home layout)
        let title = game.and_then(|g| edition(g.program_id)).map(|v| v.0).unwrap_or("Pokémon X & Y");
        self.text_top(x, 102., 14., LILAC, "KALOS   /   ADVENTURE");
        self.text_top(x, 132., 48., TEXT, title);

        let cy = 218.;
        self.badge(x, cy, Glyph::Check, "Version 1.5");
        let pad_label = controller.unwrap_or("Keyboard & Mouse");
        let cx = self.badge(x, cy + 42., Glyph::Pad, pad_label);
        self.badge(cx, cy + 42., Glyph::Disk, save);

        let by = 336.;
        if let Some(g) = game {
            if self.button(x, by, 190., 68., "Play game", Glyph::Play, true) {
                menus.play_prompt = Some(g.path.clone());
            }
            if self.button(x + 204., by + 8., 156., 52., "Game folder", Glyph::Folder, false) {
                menus.changing_folder = true;
            }
            if self.button(x + 374., by + 8., 162., 52., "Recompile game", Glyph::None, false) {
                actions.push(Action::Recompile(vec![g.wanted()]));
            }
        }
    }
}
