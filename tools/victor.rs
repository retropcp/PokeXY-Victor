// Geometry adapted from RetroPCP's PokeLA-Victor runtime/ui/launcher.mm.
const X_ID: u64 = 0x0004_0000_0005_5d00;
const Y_ID: u64 = 0x0004_0000_0005_5e00;
const INK: Color32 = Color32::from_rgb(12, 16, 30);
const CARD: Color32 = Color32::from_rgb(31, 36, 57);
const SOFT: Color32 = Color32::from_rgb(189, 196, 221);
const BLUE: Color32 = Color32::from_rgb(102, 197, 255);
const RED: Color32 = Color32::from_rgb(255, 115, 134);

fn edition(id: u64) -> Option<(&'static str, Color32)> {
    match id {
        X_ID => Some(("Pokémon X", BLUE)),
        Y_ID => Some(("Pokémon Y", RED)),
        _ => None,
    }
}

// Title metadata from https://hax0kartik.github.io/3dsdb/static.html
fn is_v15(id: u64, version: u16) -> bool {
    matches!((id, version), (X_ID, 5232) | (Y_ID, 5216))
}

#[test]
fn victor_editions() {
    assert_eq!(edition(X_ID).unwrap().1, BLUE);
    assert_eq!(edition(Y_ID).unwrap().1, RED);
    assert!(is_v15(X_ID, 5232));
    assert!(is_v15(Y_ID, 5216));
    assert!(!is_v15(Y_ID, 5232));
    assert!(!is_v15(X_ID, 5216));
    assert!(edition(0).is_none());
    assert!(edition(0x0004_000e_0005_5e00).is_none());
}

enum Glyph { Play, Folder, Build, Layers, Refresh, Settings }

fn control(ui: &mut egui::Ui, text: &str, icon: Glyph, width: f32, accent: Option<Color32>) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, if accent.is_some() { 46. } else { 38. }), egui::Sense::click());
    let bg = accent.unwrap_or(Color32::from_rgb(47, 54, 80));
    let fg = if accent.is_some() { INK } else { Color32::WHITE };
    let painter = ui.painter();
    painter.rect_filled(rect, 9, if response.hovered() || response.has_focus() { bg.gamma_multiply(1.2) } else { bg });
    let p = |x: f32, y: f32| egui::pos2(rect.left() + 11. + x, rect.center().y + y - 12.);
    let stroke = egui::Stroke::new(1.8, fg);
    let line = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            painter.line_segment([p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1)], stroke);
        }
    };
    match icon {
        Glyph::Play => { painter.add(egui::Shape::convex_polygon(vec![p(7.,4.),p(20.,12.),p(7.,20.)],fg,egui::Stroke::NONE)); }
        Glyph::Folder => line(&[(3.,6.),(9.,6.),(11.,8.),(21.,8.),(21.,19.),(3.,19.),(3.,6.)]),
        Glyph::Build => {
            line(&[(7.,9.),(12.,4.),(17.,9.)]);
            line(&[(12.,4.),(12.,16.)]);
            line(&[(4.,20.),(20.,20.)]);
        }
        Glyph::Layers => {
            line(&[(12.,3.),(21.,8.),(12.,13.),(3.,8.),(12.,3.)]);
            line(&[(3.,13.),(12.,18.),(21.,13.)]);
        }
        Glyph::Refresh => {
            let arc: Vec<_> = (0..=20).map(|n| {
                let a = (1.15 + 1.8 * n as f32 / 20.) * std::f32::consts::PI;
                (12. + 8. * a.cos(), 12. + 8. * a.sin())
            }).collect();
            line(&arc);
            line(&[(4.,3.),(4.,9.),(10.,9.)]);
        }
        Glyph::Settings => for (y,x) in [(6.,9.),(12.,16.),(18.,8.)] {
            line(&[(3.,y),(21.,y)]);
            painter.circle_filled(p(x,y),2.6,fg);
        },
    }
    painter.text(p(30.,12.),egui::Align2::LEFT_CENTER,text,egui::FontId::proportional(15.),fg);
    response.clicked()
}

fn check(ui: &mut egui::Ui, ok: bool, label: &str, detail: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(22.), egui::Sense::hover());
        let c = r.center();
        let s = egui::Stroke::new(2., if ok { Color32::from_rgb(105,226,178) } else { SOFT });
        if ok {
            ui.painter().line_segment([c + Vec2::new(-7.,0.), c + Vec2::new(-2.,5.)],s);
            ui.painter().line_segment([c + Vec2::new(-2.,5.), c + Vec2::new(7.,-5.)],s);
        } else { ui.painter().circle_stroke(c,6.,s); }
        ui.add_sized([132.,24.], egui::Label::new(RichText::new(label).strong()));
        ui.label(RichText::new(detail).color(SOFT));
    });
}

impl Menus {
    pub fn library(&mut self, ui: &mut egui::Ui, library: &Library, settings: &Settings, jobs: &[Job], waiting: &[Wanted]) -> Vec<Action> {
        let mut actions = Vec::new();
        let games: Vec<_> = library.games.iter().filter(|g| edition(g.program_id).is_some() && g.problem.is_none()).collect();
        let selected = games.iter().copied().find(|g| g.program_id == self.selected).or_else(|| games.first().copied());
        let (title, accent) = selected.and_then(|g| edition(g.program_id)).unwrap_or(("Set up your game", BLUE));
        let frame = egui::Frame::NONE.fill(INK).inner_margin(20.);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            if let Ok(Some(texture)) = self.background.get(ui.ctx(), settings.background.as_deref()) {
                let area = ui.clip_rect();
                let alpha = (settings.background_opacity.clamp(0., 1.) * 255.) as u8;
                ui.painter().image(texture.id(), area, cover(area.size(), texture.size()), Color32::from_white_alpha(alpha));
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(10.,10.);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("PokeXY-Victor").size(23.).strong().color(accent));
                    ui.separator();
                    if control(ui,"Settings",Glyph::Settings,112.,None) { self.settings_open = true; }
                    if control(ui,"Logs",Glyph::Folder,90.,None) { actions.push(Action::Logs); }
                    if control(ui,"Refresh",Glyph::Refresh,110.,None) { actions.push(Action::Rescan); }
                    if control(ui,"Fullscreen",Glyph::Layers,125.,None) { actions.push(Action::Fullscreen); }
                });
                ui.add_space(10.);
                ui.label(RichText::new("NINTENDO 3DS   /   LOCAL RECOMPILATION").color(accent).strong());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(title).size(34.).strong().color(Color32::WHITE));
                    if games.len() > 1 {
                        if self.selected == 0 { self.selected = games[0].program_id; }
                        for g in &games {
                            ui.selectable_value(&mut self.selected, g.program_id, edition(g.program_id).unwrap().0);
                        }
                    }
                });
                egui::Frame::NONE.fill(CARD).corner_radius(14).inner_margin(18.).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        if control(ui,"Choose folder",Glyph::Folder,153.,None) { actions.push(Action::ChooseFolder); }
                        ui.label(RichText::new(settings.games.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Keep the decrypted game and update together in one folder.".into())).color(SOFT));
                    });
                    ui.separator();
                    if library.is_scanning() { ui.spinner(); return; }
                    let update = selected.and_then(|g| g.update.as_ref());
                    let ready = selected.is_some_and(|g| g.recompiled && !g.outdated);
                    check(ui, selected.is_some(), "Base game", &selected.map(|g| g.path.file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_else(|| "Decrypted Pokémon X or Y  (.3ds, .cci, .cxi or .cia)".into()));
                    let matched = selected.zip(update).is_some_and(|(g,u)| is_v15(g.program_id,u.version));
                    let detail = match update {
                        Some(u) if matched => format!("v1.5   /   {}", u.path.file_name().unwrap_or_default().to_string_lossy()),
                        Some(u) => format!("Found revision {}. Replace with the v1.5 update and refresh.", u.version),
                        None => "Matching decrypted v1.5 update (.cia)".to_owned(),
                    };
                    check(ui, matched, "Update", &detail);
                    check(ui, ready, "Native code", if ready { "Installed locally. Rebuild after changing files." } else { "Compile once with a C compiler or the offered Zig download." });
                    ui.label(RichText::new("Vulkan compiles shaders during play and saves its pipeline cache locally.").color(SOFT));
                    if selected.is_none() && settings.games.is_some() {
                        ui.colored_label(RED,"No supported base game found. Check the file type and decryption.");
                        if let Some(reason) = library.games.iter().find_map(|g| g.problem.as_ref()) { ui.label(reason); }
                    }
                });
                if let Some(game) = selected.filter(|g| g.update.as_ref().is_some_and(|u| is_v15(g.program_id, u.version))) {
                    let job = jobs.iter().find(|j| j.program_id == game.program_id);
                    let busy = job.is_some_and(|j| !j.stage().finished()) || waiting.iter().any(|w| w.program_id == game.program_id);
                    if busy {
                        if let Some(job) = job { progress(ui,job); }
                        if ui.button("Cancel compilation").clicked() { actions.push(Action::CancelRecompile(game.program_id)); }
                    } else {
                        if let Some(Stage::Failed(err)) = job.map(Job::stage) { ui.colored_label(RED,err); }
                        ui.horizontal_wrapped(|ui| {
                            let installed = game.recompiled && !game.outdated;
                            if installed && control(ui,"PLAY",Glyph::Play,146.,Some(accent)) { actions.push(Action::Play(game.path.clone())); }
                            if control(ui,if installed { "Rebuild" } else { "COMPILE" },Glyph::Build,146.,(!installed).then_some(accent)) {
                                actions.push(Action::Recompile(vec![game.wanted()]));
                            }
                            if control(ui,"Mods",Glyph::Layers,103.,None) { actions.push(Action::Mods(game.program_id)); }
                            if control(ui,"Game settings",Glyph::Settings,156.,None) { self.game_settings = Some((game.program_id,game.name.clone())); }
                        });
                    }
                }
                ui.add_space(8.);
                ui.label(RichText::new("F10   Touch screen      /      F11   Fullscreen      /      Esc   Pause and settings").color(SOFT));
            });
        });
        actions
    }
}
