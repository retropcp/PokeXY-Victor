// Victor design coordinates match the 1280 x 720 launcher.
use egui::{Align2, FontId, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

#[derive(Clone, Copy)]
enum Glyph {
    Play,
    Folder,
    Up,
    Down,
    Layers,
    Disk,
    Restore,
    Check,
    Pad,
    None,
}

#[derive(Clone, Copy)]
enum BtnKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

struct Canvas<'a> {
    ui: &'a egui::Ui,
    origin: Pos2,
    scale: f32,
    theme: Theme,
}

impl Canvas<'_> {
    fn accent(&self) -> Color32 {
        self.theme.accent
    }

    fn point(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.point(x, y), vec2(w, h) * self.scale)
    }

    fn text(&self, x: f32, y: f32, size: f32, color: Color32, label: &str) {
        self.ui.painter().text(
            self.point(x, y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(size * self.scale),
            color,
        );
    }

    fn text_top(&self, x: f32, y: f32, size: f32, color: Color32, label: &str) -> f32 {
        let p = self.ui.painter();
        let galley = p.layout_no_wrap(label.into(), FontId::proportional(size * self.scale), color);
        let h = galley.size().y / self.scale;
        p.galley(self.point(x, y), galley, color);
        h
    }

    fn text_wrapped(&self, x: f32, y: f32, w: f32, size: f32, color: Color32, label: &str) -> f32 {
        let p = self.ui.painter();
        let galley = p.layout(label.into(), FontId::proportional(size * self.scale), color, w * self.scale);
        let h = galley.size().y / self.scale;
        p.galley(self.point(x, y), galley, color);
        h
    }

    fn measure(&self, size: f32, label: &str) -> f32 {
        self.ui
            .painter()
            .layout_no_wrap(label.into(), FontId::proportional(size * self.scale), TEXT)
            .size()
            .x
            / self.scale
    }

    fn panel(&self, x: f32, y: f32, w: f32, h: f32, fill: Color32, border: Color32, radius: f32) {
        let r = self.rect(x, y, w, h);
        let p = self.ui.painter();
        p.rect_filled(r, radius * self.scale, fill);
        if border != Color32::TRANSPARENT {
            p.rect_stroke(r, radius * self.scale, Stroke::new(1.2 * self.scale, border), StrokeKind::Inside);
        }
    }

    fn page_title(&self, x: f32, y: f32, kicker: &str, title: &str) {
        let p = self.ui.painter();
        p.rect_filled(self.rect(x, y + 6., 22., 3.), 1.5 * self.scale, self.accent());
        self.text_top(x + 32., y, 13., LILAC, kicker);
        self.text_top(x, y + 24., 44., TEXT, title);
    }

    fn icon(&self, kind: Glyph, x: f32, y: f32, size: f32, color: Color32) {
        let q = |a: f32, b: f32| self.point(x + (a - 12.) * size / 24., y + (b - 12.) * size / 24.);
        let painter = self.ui.painter();
        let stroke = Stroke::new(2.0 * size / 24. * self.scale, color);
        let line = |pts: &[(f32, f32)]| {
            for pair in pts.windows(2) {
                painter.line_segment([q(pair[0].0, pair[0].1), q(pair[1].0, pair[1].1)], stroke);
            }
        };
        match kind {
            Glyph::Play => {
                painter.add(egui::Shape::convex_polygon(vec![q(7., 4.), q(20., 12.), q(7., 20.)], color, Stroke::NONE));
            }
            Glyph::Folder => {
                line(&[(3., 6.), (9., 6.), (11., 8.), (21., 8.), (21., 19.), (3., 19.), (3., 6.)]);
            }
            Glyph::Up => {
                line(&[(7., 9.), (12., 4.), (17., 9.)]);
                line(&[(12., 4.), (12., 16.)]);
                line(&[(4., 20.), (20., 20.)]);
            }
            Glyph::Down => {
                line(&[(7., 11.), (12., 16.), (17., 11.)]);
                line(&[(12., 4.), (12., 16.)]);
                line(&[(4., 20.), (20., 20.)]);
            }
            Glyph::Layers => {
                line(&[(12., 3.), (21., 8.), (12., 13.), (3., 8.), (12., 3.)]);
                line(&[(3., 13.), (12., 18.), (21., 13.)]);
            }
            Glyph::Disk => {
                line(&[(5., 3.), (16., 3.), (19., 6.), (19., 21.), (5., 21.), (5., 3.)]);
                line(&[(8., 3.), (8., 9.), (16., 9.), (16., 3.)]);
            }
            Glyph::Restore => {
                let c = q(12., 12.);
                let rad = 8. * size / 24. * self.scale;
                let mut pts = Vec::with_capacity(17);
                for i in 0..=16 {
                    let a = std::f32::consts::PI * (1.15 + (1.8 * i as f32 / 16.0));
                    pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
                }
                painter.add(egui::Shape::line(pts, stroke));
                line(&[(4., 4.), (4., 8.), (8., 8.)]);
            }
            Glyph::Check => line(&[(5., 12.), (10., 17.), (19., 7.)]),
            Glyph::Pad => {
                line(&[(4., 8.), (20., 8.), (21., 15.), (18., 19.), (15., 18.), (13., 14.), (11., 14.), (9., 18.), (6., 19.), (3., 15.), (4., 8.)]);
                line(&[(6., 12.), (10., 12.)]);
                line(&[(8., 10.), (8., 14.)]);
                painter.circle_filled(q(15., 11.5), 1.3 * size / 24. * self.scale, color);
                painter.circle_filled(q(18., 11.5), 1.3 * size / 24. * self.scale, color);
            }
            Glyph::None => {}
        }
    }

    fn button_ex(&self, x: f32, y: f32, w: f32, h: f32, label: &str, glyph: Glyph, kind: BtnKind, enabled: bool) -> bool {
        let size = match kind {
            BtnKind::Primary if h >= 60. => 21.,
            BtnKind::Primary => 16.5,
            _ => 14.5,
        };
        let isz = if matches!(kind, BtnKind::Primary) && h >= 60. { 24. } else { 17. };
        let gap = if matches!(glyph, Glyph::None) { 0. } else { isz * 0.55 + isz };
        let tw = self.measure(size, label);
        let w = if w <= 0. { tw + h * 0.84 + gap } else { w };
        let rect = self.rect(x, y, w, h);
        let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
        let mut response = self.ui.interact(rect, self.ui.id().with((label, x as i32, y as i32)), sense);
        if enabled {
            response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let hot = enabled && (response.hovered() || response.has_focus());
        let painter = self.ui.painter();
        let rad = (h * 0.2).min(9.) * self.scale;
        let fg = if !enabled {
            painter.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(255, 255, 255, 14));
            painter.rect_stroke(rect, rad, Stroke::new(1.2 * self.scale, Color32::from_rgba_unmultiplied(255, 255, 255, 30)), StrokeKind::Inside);
            MUTED
        } else {
            match kind {
                BtnKind::Primary => {
                    painter.rect_filled(rect.translate(vec2(0., 3. * self.scale)), rad, self.theme.shadow);
                    painter.rect_filled(rect, rad, if hot { self.theme.accent_hi } else { self.theme.accent });
                    INK
                }
                BtnKind::Secondary => {
                    painter.rect_filled(
                        rect,
                        rad,
                        if hot { Color32::from_rgba_unmultiplied(255, 255, 255, 34) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 16) },
                    );
                    painter.rect_stroke(
                        rect,
                        rad,
                        Stroke::new(1.2 * self.scale, if hot { self.theme.accent } else { Color32::from_rgba_unmultiplied(255, 255, 255, 42) }),
                        StrokeKind::Inside,
                    );
                    TEXT
                }
                BtnKind::Danger => {
                    painter.rect_filled(
                        rect,
                        rad,
                        if hot { Color32::from_rgba_unmultiplied(255, 255, 255, 34) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 16) },
                    );
                    painter.rect_stroke(
                        rect,
                        rad,
                        Stroke::new(1.2 * self.scale, Color32::from_rgba_unmultiplied(255, 138, 112, if hot { 200 } else { 120 })),
                        StrokeKind::Inside,
                    );
                    ERR_RED
                }
                BtnKind::Ghost => {
                    if hot {
                        painter.rect_filled(rect, rad, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
                    }
                    if hot { TEXT } else { SOFT }
                }
            }
        };
        let total = tw + gap;
        let mut cx = x + (w - total) / 2.;
        if !matches!(glyph, Glyph::None) {
            self.icon(glyph, cx + isz * 0.5, y + h / 2., isz, fg);
            cx += gap;
        }
        self.text(cx, y + h / 2., size, fg, label);
        enabled && response.clicked()
    }

    fn button(&self, x: f32, y: f32, w: f32, h: f32, label: &str, glyph: Glyph, primary: bool) -> bool {
        self.button_ex(x, y, w, h, label, glyph, if primary { BtnKind::Primary } else { BtnKind::Secondary }, true)
    }

    fn badge(&self, x: f32, y: f32, kind: Glyph, label: &str) -> f32 {
        let p = self.ui.painter();
        let w = self.measure(14., label) + 52.;
        let rect = self.rect(x, y, w, 34.);
        p.rect_filled(rect, 17. * self.scale, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
        p.rect_stroke(rect, 17. * self.scale, Stroke::new(1.2 * self.scale, Color32::from_rgba_unmultiplied(255, 255, 255, 32)), StrokeKind::Inside);
        self.icon(kind, x + 22., y + 17., 16., LILAC);
        self.text(x + 36., y + 17., 14., TEXT, label);
        x + w + 8.
    }

    fn brand(&self) -> f32 {
        let p = self.ui.painter();
        let q = |x, y| self.point(x, y);
        let wing_neutral = Color32::from_rgb(184, 178, 216);
        let orb_neutral = Color32::from_rgb(226, 221, 245);
        for (points, col) in [
            (vec![q(26., 20.), q(41., 30.), q(46., 37.), q(41., 46.)], wing_neutral),
            (vec![q(41., 30.), q(56., 20.), q(41., 46.), q(36., 38.)], TEXT),
        ] {
            p.add(egui::Shape::convex_polygon(points, col, Stroke::NONE));
        }
        p.circle_filled(q(41., 23.), 3.8 * self.scale, orb_neutral);
        self.text(64., 32., 20., TEXT, "PokeXY-Victor");
        let title_w = self.measure(20., "PokeXY-Victor");
        let vx = 64. + title_w + 10.;
        self.text(vx, 33., 13., MUTED, VERSION_STR);
        vx + self.measure(13., VERSION_STR)
    }

    fn draw_left_fade(&self, image_rect: Rect) {
        let p = self.ui.painter();
        let edge = 580.0_f32;
        let fade_w = 330.0_f32;
        let solid = Rect::from_min_max(image_rect.min, pos2(self.origin.x + edge * self.scale, image_rect.max.y));
        p.rect_filled(solid, 0., INK);

        let mut mesh = egui::Mesh::default();
        let x0 = self.origin.x + edge * self.scale;
        let x1 = self.origin.x + (edge + fade_w) * self.scale;
        let y0 = image_rect.min.y;
        let y1 = image_rect.max.y;
        let clear = Color32::TRANSPARENT;
        mesh.colored_vertex(pos2(x0, y0), INK);
        mesh.colored_vertex(pos2(x1, y0), clear);
        mesh.colored_vertex(pos2(x1, y1), clear);
        mesh.colored_vertex(pos2(x0, y1), INK);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
    }

    /// Animates sparkles, facet shimmer, and floating motes on the gems near the XY tower
    /// for both Blue (Pokémon X) and Red (Pokémon Y) panoramas.
    fn draw_tower_sparkles(&self, time: f64) {
        let p = self.ui.painter();
        let (glow_col, core_col, star_col) = if self.theme.red {
            (
                Color32::from_rgb(255, 130, 155),
                Color32::from_rgb(255, 200, 165),
                Color32::from_rgb(255, 245, 235),
            )
        } else {
            (
                Color32::from_rgb(100, 215, 255),
                Color32::from_rgb(165, 242, 255),
                Color32::from_rgb(245, 252, 255),
            )
        };

        // Scene coordinates in 1280x608 panorama (drawn at y_offset = 64.0 in 1280x720)
        // Tower beacon at (991, 67) + 5 floating gems from tools/build/scenes.cjs
        let gems: [(f32, f32, f32, f64); 6] = [
            (991., 67., 1.35, 0.0),
            (760., 194., 1.0, 0.9),
            (1190., 130., 1.05, 1.8),
            (895., 105., 1.1, 2.7),
            (1230., 226., 0.95, 3.6),
            (842., 282., 1.0, 4.5),
        ];

        for (i, &(gx, gy, size_k, phase)) in gems.iter().enumerate() {
            let sy = 64.0 + gy;
            let bob = ((time * 1.4 + phase).sin() as f32) * 2.2;
            let pulse = (0.5 + 0.5 * (time * 2.3 + phase).sin()) as f32;
            let twinkle = ((time * 3.1 + phase * 1.7).sin().max(0.0).powf(2.0)) as f32;
            let center = self.point(gx, sy + bob);

            // Soft layered glow halo around each gem
            let r_outer = (22.0 + 9.0 * pulse) * size_k * self.scale;
            let r_inner = (11.0 + 4.0 * pulse) * size_k * self.scale;
            p.circle_filled(center, r_outer, glow_col.gamma_multiply(0.08 + 0.08 * pulse));
            p.circle_filled(center, r_inner, core_col.gamma_multiply(0.14 + 0.14 * pulse));

            // Shimmering diamond facet pulse
            let half_w = 10.0 * size_k;
            let top_h = 17.0 * size_k;
            let bot_h = 15.0 * size_k;
            let shimmer_alpha = 0.16 + 0.34 * pulse;
            let top_pt = self.point(gx, sy + bob - top_h);
            let right_pt = self.point(gx + half_w, sy + bob);
            let bot_pt = self.point(gx, sy + bob + bot_h);
            let left_pt = self.point(gx - half_w, sy + bob);
            p.add(egui::Shape::convex_polygon(
                vec![top_pt, right_pt, bot_pt, left_pt],
                core_col.gamma_multiply(shimmer_alpha),
                Stroke::NONE,
            ));

            // 4-point star glint at the gem's upper-left facet and orbiting sparklet
            let star_r = (5.0 + 6.5 * twinkle) * size_k;
            let sx = gx - 3.5 * size_k + ((time * 0.9 + phase).cos() as f32) * 2.0;
            let s_y = sy + bob - 5.0 * size_k;
            self.draw_star_sparkle(sx, s_y, star_r, star_col.gamma_multiply(0.35 + 0.65 * twinkle));

            // Secondary orbital sparkle around each gem
            let orb_t = time * 1.15 + phase * 2.1;
            let ox = gx + (orb_t.cos() as f32) * (18.0 + 4.0 * (i % 2) as f32);
            let oy = sy + (orb_t.sin() as f32) * 14.0;
            let orb_twinkle = (0.5 + 0.5 * (time * 3.8 + phase * 2.3).sin()).powf(3.0) as f32;
            if orb_twinkle > 0.08 {
                self.draw_star_sparkle(ox, oy, 3.2 + 3.8 * orb_twinkle, star_col.gamma_multiply(0.85 * orb_twinkle));
            }
        }

        // Ambient rising sparkle motes around the XY tower spire
        for k in 0..14 {
            let kf = k as f64;
            let cycle = ((time * 0.22 + kf * 0.173) % 1.0) as f32;
            let mx = 895.0 + ((kf * 73.1).sin() as f32 * 0.5 + 0.5) * 195.0 + ((time * 1.1 + kf).sin() as f32) * 6.0;
            let my = 64.0 + 360.0 - cycle * 280.0;
            let fade = (cycle * std::f32::consts::PI).sin().max(0.0);
            let tw = (0.4 + 0.6 * (time * 4.2 + kf * 1.9).sin().abs()) as f32;
            let alpha = fade * tw * 0.72;
            if alpha > 0.05 {
                let rad = (1.5 + 1.4 * tw) * self.scale;
                p.circle_filled(self.point(mx, my), rad, star_col.gamma_multiply(alpha));
            }
        }
    }

    fn draw_star_sparkle(&self, cx: f32, cy: f32, r: f32, color: Color32) {
        let p = self.ui.painter();
        let t = r * 0.22;
        // Horizontal and vertical needle triangles forming a crisp 4-point star
        let h_pts = vec![
            self.point(cx - r, cy),
            self.point(cx, cy - t),
            self.point(cx + r, cy),
            self.point(cx, cy + t),
        ];
        let v_pts = vec![
            self.point(cx, cy - r),
            self.point(cx + t, cy),
            self.point(cx, cy + r),
            self.point(cx - t, cy),
        ];
        p.add(egui::Shape::convex_polygon(h_pts, color, Stroke::NONE));
        p.add(egui::Shape::convex_polygon(v_pts, color, Stroke::NONE));
    }
}
