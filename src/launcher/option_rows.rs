// Two-pane settings pages adapted from PokeLA-Victor's runtime/ui/option_rows.mm:
// option rows on the left (◀ value ▶, NO checkboxes anywhere), description on the right.

enum RowKind<'a> {
    Toggle(&'a mut bool, bool),
    Choice { idx: &'a mut usize, names: &'a [&'a str], def: usize, wrap: bool },
    Int { val: &'a mut i32, lo: i32, hi: i32, step: i32, def: i32, suffix: &'a str },
    Link,
    Action(&'a str, bool),
}

struct OptRowSpec<'a> {
    label: &'a str,
    desc: &'a str,
    indent: u8,
    disabled: bool,
    marked: bool,
    warn: bool,
    kind: RowKind<'a>,
}

struct OptContext<'a> {
    ui: &'a mut egui::Ui,
    scale: f32,
    accent: Color32,
    hover_desc: Option<String>,
    focus_desc: Option<String>,
    first_desc: Option<String>,
    row_idx: usize,
    focused_idx: &'a mut usize,
    nav_up: bool,
    nav_down: bool,
    nav_left: bool,
    nav_right: bool,
    nav_activate: bool,
    using_key_nav: bool,
}

impl<'a> OptContext<'a> {
    fn new(ui: &'a mut egui::Ui, scale: f32, accent: Color32, focused_idx: &'a mut usize) -> Self {
        let (nav_up, nav_down, nav_left, nav_right, nav_activate) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
            )
        });
        let using_key_nav = nav_up || nav_down || nav_left || nav_right || nav_activate;
        Self {
            ui,
            scale,
            accent,
            hover_desc: None,
            focus_desc: None,
            first_desc: None,
            row_idx: 0,
            focused_idx,
            nav_up,
            nav_down,
            nav_left,
            nav_right,
            nav_activate,
            using_key_nav,
        }
    }

    fn section(&mut self, title: &str) {
        if self.row_idx > 0 {
            self.ui.add_space(10. * self.scale);
        }
        let upper = title.to_uppercase();
        self.ui.label(RichText::new(upper).size(13.5 * self.scale).color(TEAL));
        self.ui.add_space(2. * self.scale);
    }

    fn row(&mut self, mut spec: OptRowSpec<'_>) -> bool {
        let idx = self.row_idx;
        self.row_idx += 1;
        if self.first_desc.is_none() && !spec.desc.is_empty() {
            self.first_desc = Some(spec.desc.to_owned());
        }

        let indent_px = spec.indent as f32 * 28. * self.scale;
        let avail_w = (self.ui.available_width() - indent_px).max(120. * self.scale);
        let h = 42. * self.scale;

        let (outer, _) = self.ui.allocate_exact_size(vec2(self.ui.available_width(), h), egui::Sense::hover());
        let rect = Rect::from_min_size(pos2(outer.min.x + indent_px, outer.min.y), vec2(avail_w, h));
        let sense = if spec.disabled { egui::Sense::hover() } else { egui::Sense::click() };
        let mut resp = self.ui.interact(rect, self.ui.id().with(("opt_row", idx, spec.label)), sense);
        if !spec.disabled {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }

        let hov = resp.hovered();
        if hov && self.ui.input(|i| i.pointer.any_click() || i.pointer.delta() != Vec2::ZERO) {
            *self.focused_idx = idx;
        }
        let foc = *self.focused_idx == idx;
        if foc && self.using_key_nav {
            resp.scroll_to_me(None);
        }
        if hov && !spec.desc.is_empty() {
            self.hover_desc = Some(spec.desc.to_owned());
        }
        if foc && !spec.desc.is_empty() {
            self.focus_desc = Some(spec.desc.to_owned());
        }

        let (value_text, changed, has_arrows, is_link) = match &spec.kind {
            RowKind::Toggle(v, def) => (if **v { "On".to_owned() } else { "Off".to_owned() }, **v != *def, true, false),
            RowKind::Choice { idx: cur, names, def, .. } => {
                let c = (**cur).min(names.len().saturating_sub(1));
                (names.get(c).copied().unwrap_or("").to_owned(), c != *def, true, false)
            }
            RowKind::Int { val, def, suffix, .. } => (format!("{}{}", **val, suffix), **val != *def, true, false),
            RowKind::Link => (String::new(), false, false, true),
            RowKind::Action(val, chg) => ((*val).to_owned(), *chg, false, false),
        };

        let p = self.ui.painter();
        let rad = 9. * self.scale;
        let bg = if hov || foc {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 40)
        };
        let border_col = if hov || foc {
            if spec.disabled { self.accent.gamma_multiply(0.47) } else { self.accent }
        } else if spec.marked {
            self.accent.gamma_multiply(0.55)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, if spec.disabled { 18 } else { 38 })
        };
        let stroke_w = if hov || foc || spec.marked { 2.0 } else { 1.0 };
        p.rect_filled(rect, rad, bg);
        p.rect_stroke(rect, rad, Stroke::new(stroke_w, border_col), StrokeKind::Inside);

        let fs = 14.5 * self.scale;
        let pad = 16. * self.scale;
        let label_col = if spec.disabled { Color32::from_rgb(100, 116, 128) } else { TEXT };
        let val_col = if spec.disabled {
            Color32::from_rgb(100, 116, 128)
        } else if spec.warn {
            Color32::from_rgb(240, 110, 90)
        } else if changed {
            Color32::WHITE
        } else {
            SOFT
        };

        let right_edge = rect.max.x - pad;
        let mut val_right = right_edge;
        let mut click_step: i32 = 0;

        if has_arrows && !value_text.is_empty() {
            let aw = fs * 0.45;
            let gap = fs * 0.55;
            let cy = rect.center().y;
            let rx = right_edge - aw;
            let vw = p.layout_no_wrap(value_text.clone(), FontId::proportional(fs), val_col).size().x;
            let lx = rx - gap - vw - gap - aw;
            let ac = if spec.disabled {
                Color32::from_rgb(100, 116, 128)
            } else if hov || foc {
                self.accent
            } else {
                MUTED
            };
            p.add(egui::Shape::convex_polygon(
                vec![pos2(lx, cy), pos2(lx + aw, cy - aw * 0.72), pos2(lx + aw, cy + aw * 0.72)],
                ac,
                Stroke::NONE,
            ));
            p.add(egui::Shape::convex_polygon(
                vec![pos2(rx + aw, cy), pos2(rx, cy - aw * 0.72), pos2(rx, cy + aw * 0.72)],
                ac,
                Stroke::NONE,
            ));
            if resp.clicked() && !spec.disabled {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if pos.x >= lx - gap && pos.x <= lx + aw + gap {
                        click_step = -1;
                    } else if pos.x >= rx - gap && pos.x <= rx + aw + gap {
                        click_step = 1;
                    } else {
                        click_step = 2;
                    }
                } else {
                    click_step = 2;
                }
            }
            val_right = rx - gap;
        } else if is_link {
            let cw = fs * 0.25;
            let cy = rect.center().y;
            let cc = if spec.disabled {
                Color32::from_rgb(110, 110, 100)
            } else if hov || foc {
                self.accent
            } else {
                SOFT
            };
            let pts = vec![
                pos2(right_edge - cw, cy - cw * 1.1),
                pos2(right_edge, cy),
                pos2(right_edge - cw, cy + cw * 1.1),
            ];
            p.add(egui::Shape::line(pts, Stroke::new(2.2 * self.scale, cc)));
            val_right = right_edge - cw - fs * 0.55;
            if resp.clicked() && !spec.disabled {
                click_step = 2;
            }
        } else if resp.clicked() && !spec.disabled {
            click_step = 2;
        }

        let mut vx = val_right;
        if !value_text.is_empty() {
            let galley = p.layout_no_wrap(value_text, FontId::proportional(fs), val_col);
            vx = val_right - galley.size().x;
            p.galley(pos2(vx, rect.center().y - galley.size().y * 0.5), galley, val_col);
        }

        let label_max_x = if has_arrows && !value_text.is_empty() {
            let aw = fs * 0.45;
            let gap = fs * 0.55;
            let vw = p.layout_no_wrap(
                match &spec.kind {
                    RowKind::Toggle(v, _) => if **v { "On" } else { "Off" }.to_owned(),
                    RowKind::Choice { idx: cur, names, .. } => names.get((**cur).min(names.len().saturating_sub(1))).copied().unwrap_or("").to_owned(),
                    RowKind::Int { val, suffix, .. } => format!("{}{}", **val, suffix),
                    _ => String::new(),
                },
                FontId::proportional(fs),
                val_col,
            ).size().x;
            (right_edge - aw - gap - vw - gap - aw - 8. * self.scale).max(rect.min.x + pad)
        } else if !value_text.is_empty() {
            (vx - 8. * self.scale).max(rect.min.x + pad)
        } else {
            val_right - 4. * self.scale
        };

        let upper_label = spec.label.to_uppercase();
        let label_galley = p.layout_no_wrap(upper_label, FontId::proportional(fs), label_col);
        let clip = Rect::from_min_max(pos2(rect.min.x + pad, rect.min.y), pos2(label_max_x, rect.max.y));
        p.with_clip_rect(clip).galley(
            pos2(rect.min.x + pad, rect.center().y - label_galley.size().y * 0.5),
            label_galley,
            label_col,
        );

        let key_step = if foc && !spec.disabled {
            if self.nav_left {
                -1
            } else if self.nav_right {
                1
            } else if self.nav_activate {
                2
            } else {
                0
            }
        } else {
            0
        };

        let step = if click_step != 0 { click_step } else { key_step };
        if step == 0 || spec.disabled {
            return false;
        }

        match &mut spec.kind {
            RowKind::Toggle(v, _) => {
                match step {
                    -1 => {
                        if **v { **v = false; true } else { **v = false; false }
                    }
                    1 => {
                        if !**v { **v = true; true } else { **v = true; false }
                    }
                    _ => {
                        **v = !**v;
                        true
                    }
                }
            }
            RowKind::Choice { idx: cur, names, wrap, .. } => {
                let n = names.len();
                if n == 0 {
                    return false;
                }
                let prev = **cur % n;
                let delta = if step == 2 { 1 } else { step };
                let next = if *wrap {
                    ((prev as isize + delta as isize).rem_euclid(n as isize)) as usize
                } else {
                    (prev as isize + delta as isize).clamp(0, n as isize - 1) as usize
                };
                if next != prev {
                    **cur = next;
                    true
                } else {
                    false
                }
            }
            RowKind::Int { val, lo, hi, step: st, .. } => {
                let prev = **val;
                let mut next = prev + if step == 2 { *st } else { step * *st };
                if step == 2 && next > *hi {
                    next = *lo;
                }
                next = next.clamp(*lo, *hi);
                if next != prev {
                    **val = next;
                    true
                } else {
                    false
                }
            }
            RowKind::Link => step == 2 || step == 1,
            RowKind::Action(_, _) => step == 2,
        }
    }

    fn toggle(&mut self, label: &str, v: &mut bool, def: bool, desc: &str) -> bool {
        self.row(OptRowSpec { label, desc, indent: 0, disabled: false, marked: false, warn: false, kind: RowKind::Toggle(v, def) })
    }

    fn toggle_indented(&mut self, label: &str, v: &mut bool, def: bool, desc: &str) -> bool {
        self.row(OptRowSpec { label, desc, indent: 1, disabled: false, marked: false, warn: false, kind: RowKind::Toggle(v, def) })
    }

    fn choice(&mut self, label: &str, idx: &mut usize, names: &[&str], def: usize, desc: &str, wrap: bool) -> bool {
        self.row(OptRowSpec {
            label,
            desc,
            indent: 0,
            disabled: false,
            marked: false,
            warn: false,
            kind: RowKind::Choice { idx, names, def, wrap },
        })
    }

    fn choice_indented(&mut self, label: &str, idx: &mut usize, names: &[&str], def: usize, desc: &str, wrap: bool) -> bool {
        self.row(OptRowSpec {
            label,
            desc,
            indent: 1,
            disabled: false,
            marked: false,
            warn: false,
            kind: RowKind::Choice { idx, names, def, wrap },
        })
    }

    fn int(&mut self, label: &str, val: &mut i32, lo: i32, hi: i32, step: i32, def: i32, suffix: &str, desc: &str) -> bool {
        self.row(OptRowSpec {
            label,
            desc,
            indent: 0,
            disabled: false,
            marked: false,
            warn: false,
            kind: RowKind::Int { val, lo, hi, step, def, suffix },
        })
    }

    fn int_indented(&mut self, label: &str, val: &mut i32, lo: i32, hi: i32, step: i32, def: i32, suffix: &str, desc: &str) -> bool {
        self.row(OptRowSpec {
            label,
            desc,
            indent: 1,
            disabled: false,
            marked: false,
            warn: false,
            kind: RowKind::Int { val, lo, hi, step, def, suffix },
        })
    }

    fn link(&mut self, label: &str, desc: &str, marked: bool) -> bool {
        self.row(OptRowSpec { label, desc, indent: 0, disabled: false, marked, warn: false, kind: RowKind::Link })
    }

    fn action(&mut self, label: &str, val: &str, desc: &str, changed: bool, disabled: bool, warn: bool) -> bool {
        self.row(OptRowSpec { label, desc, indent: 0, disabled, marked: false, warn, kind: RowKind::Action(val, changed) })
    }

    fn finish(self) -> String {
        let count = self.row_idx;
        if count > 0 {
            if *self.focused_idx >= count {
                *self.focused_idx = count - 1;
            }
            if self.nav_down && *self.focused_idx + 1 < count {
                *self.focused_idx += 1;
            } else if self.nav_up && *self.focused_idx > 0 {
                *self.focused_idx -= 1;
            }
        } else {
            *self.focused_idx = 0;
        }
        self.hover_desc
            .or(self.focus_desc)
            .or(self.first_desc)
            .unwrap_or_default()
    }
}

fn two_pane_settings(
    ui: &mut egui::Ui,
    id: &str,
    scale: f32,
    accent: Color32,
    focused_idx: &mut usize,
    last_desc: &mut String,
    draw_left: impl FnOnce(&mut OptContext<'_>),
) {
    let avail = ui.available_rect_before_wrap();
    let left_w = avail.width() * 0.48;
    let gap = 24. * scale;
    let left_rect = Rect::from_min_size(avail.min, vec2(left_w, avail.height()));
    let right_rect = Rect::from_min_max(pos2(avail.min.x + left_w + gap, avail.min.y), avail.max);

    let line_x = avail.min.x + left_w + gap * 0.5;
    ui.painter().line_segment(
        [pos2(line_x, avail.min.y), pos2(line_x, avail.max.y)],
        Stroke::new(1.0, accent.gamma_multiply(0.45)),
    );

    let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    let (nav_up, nav_down, nav_left, nav_right, nav_activate) = left_ui.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::ArrowRight),
            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
        )
    });
    let using_key_nav = nav_up || nav_down || nav_left || nav_right || nav_activate;
    egui::ScrollArea::vertical().id_salt((id, "left")).auto_shrink([false, false]).show(&mut left_ui, |ui| {
        let mut inner = OptContext {
            ui,
            scale,
            accent,
            hover_desc: None,
            focus_desc: None,
            first_desc: None,
            row_idx: 0,
            focused_idx,
            nav_up,
            nav_down,
            nav_left,
            nav_right,
            nav_activate,
            using_key_nav,
        };
        draw_left(&mut inner);
        let desc = inner.finish();
        if !desc.is_empty() {
            *last_desc = desc;
        }
    });

    let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink2(vec2(12. * scale, 6. * scale))));
    egui::ScrollArea::vertical().id_salt((id, "desc")).auto_shrink([false, false]).show(&mut right_ui, |ui| {
        ui.add(egui::Label::new(RichText::new(last_desc.as_str()).size(20. * scale).color(TEXT)).wrap_mode(egui::TextWrapMode::Wrap));
    });
}
