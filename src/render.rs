//! Desenho vetorial. A geometria que desenha uma tecla também recebe seu clique.
use crate::{
    segments,
    skin::{Key, Skin},
};
use eframe::egui::{
    self, epaint::Mesh, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense,
    Shape, Stroke, Vec2,
};

#[derive(Clone, Copy)]
pub struct Transform {
    pub origin: Pos2,
    pub scale: f32,
}
impl Transform {
    fn pos(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }
    fn rect(self, r: [f32; 4]) -> Rect {
        Rect::from_min_size(self.pos(r[0], r[1]), vec2(r[2], r[3]) * self.scale)
    }
    fn mm(self, p: Pos2) -> [f32; 2] {
        let v = (p - self.origin) / self.scale;
        [v.x, v.y]
    }
}
fn color(hex: &str) -> Color32 {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("cor da skin inválida");
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("key-label".into()))
}

// Malha vetorial com cantos arredondados, sem textura ou imagem.
fn gradient(p: &egui::Painter, rect: Rect, r: f32, top: Color32, bottom: Color32) {
    let r = r.min(rect.height() / 2.).min(rect.width() / 2.);
    let mut outline = Vec::new();
    for (center, start) in [
        (pos2(rect.right() - r, rect.top() + r), -90f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.),
        (pos2(rect.left() + r, rect.bottom() - r), 90.),
        (pos2(rect.left() + r, rect.top() + r), 180.),
    ] {
        for i in 0..=6 {
            let a = (start + i as f32 * 15.).to_radians();
            outline.push(center + vec2(a.cos(), a.sin()) * r);
        }
    }
    let shade =
        |y: f32| top.lerp_to_gamma(bottom, ((y - rect.top()) / rect.height()).clamp(0., 1.));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), shade(rect.center().y));
    for point in &outline {
        mesh.colored_vertex(*point, shade(point.y));
    }
    for i in 0..outline.len() as u32 {
        mesh.add_triangle(0, i + 1, 1 + (i + 1) % outline.len() as u32);
    }
    p.add(Shape::mesh(mesh));
}

fn label(p: &egui::Painter, center: Pos2, text: &str, size: f32, ink: Color32, max_width: f32) {
    if text.is_empty() {
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    let (base, exponent) = text
        .split_once('^')
        .map(|(a, b)| (a, Some(b)))
        .unwrap_or((text, None));
    job.append(
        base,
        0.,
        egui::TextFormat {
            font_id: font(size),
            color: ink,
            valign: Align::Center,
            ..Default::default()
        },
    );
    if let Some(power) = exponent {
        job.append(
            power,
            0.,
            egui::TextFormat {
                font_id: font(size * 0.66),
                color: ink,
                valign: Align::TOP,
                ..Default::default()
            },
        );
    }
    let mut galley = p.layout_job(job.clone());
    if galley.size().x > max_width {
        let ratio = max_width / galley.size().x;
        for section in &mut job.sections {
            section.format.font_id.size *= ratio;
        }
        galley = p.layout_job(job);
    }
    p.galley(center - galley.size() / 2., galley, ink);
}

fn body(p: &egui::Painter, tr: Transform, s: &Skin) {
    let [w, h] = s.size;
    let c = &s.colors;
    let hp = s.display.segments == 14;
    let case = tr.rect([0., 0., w, h]);
    p.rect_filled(
        case.translate(vec2(0., 1.2 * tr.scale))
            .expand(0.5 * tr.scale),
        s.corner_radius * tr.scale,
        Color32::from_black_alpha(70),
    );
    gradient(
        p,
        case,
        s.corner_radius * tr.scale,
        color(&c.key_top),
        color(&c.edge),
    );
    gradient(
        p,
        tr.rect([1., 1., w - 2., h - 2.]),
        (s.corner_radius - 0.8) * tr.scale,
        color(&c.body),
        color(&c.panel),
    );
    p.rect_stroke(
        tr.rect([1.3, 1.3, w - 2.6, h - 2.6]),
        (s.corner_radius - 1.) * tr.scale,
        Stroke::new(0.18 * tr.scale, color(&c.key_top)),
    );
    let panel = tr.rect(s.panel);
    p.rect_filled(panel, 1.6 * tr.scale, color(&c.panel));
    p.rect_stroke(
        panel,
        1.6 * tr.scale,
        Stroke::new(if hp { 0.55 } else { 0.42 } * tr.scale, color(&c.trim)),
    );
    p.rect_stroke(
        panel.shrink(0.65 * tr.scale),
        1. * tr.scale,
        Stroke::new(0.14 * tr.scale, color(&c.edge)),
    );
    if hp {
        // Nervures moulées et séparateur sous les touches de mode.
        for x in [2.4, w - 2.4] {
            p.line_segment(
                [tr.pos(x, 4.), tr.pos(x, h - 4.)],
                Stroke::new(0.18 * tr.scale, color(&c.key_top)),
            );
        }
        p.line_segment(
            [tr.pos(3., 34.7), tr.pos(w - 3., 34.7)],
            Stroke::new(0.5 * tr.scale, color(&c.edge)),
        );
        label(
            p,
            tr.pos(29., 3.1),
            "HEWLETT·PACKARD",
            1.35 * tr.scale,
            color(&c.trim),
            45. * tr.scale,
        );
        label(
            p,
            tr.pos(69., 3.1),
            "41CV",
            1.7 * tr.scale,
            color(&c.key_text),
            12. * tr.scale,
        );
        gradient(
            p,
            tr.rect([35., 28., 9., 5.]),
            0.5 * tr.scale,
            color(&c.key_top),
            color(&c.edge),
        );
        for y in [29., 30.2, 31.4] {
            p.line_segment(
                [tr.pos(35.8, y), tr.pos(43.2, y)],
                Stroke::new(0.3 * tr.scale, color(&c.edge)),
            );
        }
    } else {
        // La baie de cartelle reste vide : aucune bibliothèque n'est simulée ici.
        gradient(
            p,
            tr.rect([4., 31., 73., 11.4]),
            0.5 * tr.scale,
            color(&c.edge),
            color(&c.key_face),
        );
        p.line_segment(
            [tr.pos(5., 42.4), tr.pos(76., 42.4)],
            Stroke::new(0.3 * tr.scale, color(&c.trim)),
        );
        label(
            p,
            tr.pos(40.5, 154.2),
            "TI Programmable 59",
            3.2 * tr.scale,
            color(&c.key_text),
            67. * tr.scale,
        );
        label(
            p,
            tr.pos(49., 158.4),
            "Solid State Software",
            2.1 * tr.scale,
            color(&c.trim),
            53. * tr.scale,
        );
        // Logo typographique, sans image incorporée.
        label(
            p,
            tr.pos(13., 9.),
            "ti",
            4.4 * tr.scale,
            color(&c.key_text),
            8. * tr.scale,
        );
        label(
            p,
            tr.pos(45., 9.),
            "TEXAS INSTRUMENTS",
            2.7 * tr.scale,
            color(&c.key_text),
            56. * tr.scale,
        );
        for x in [5.3, 75.7] {
            p.line_segment(
                [tr.pos(x, 48.5), tr.pos(x, 151.)],
                Stroke::new(0.1 * tr.scale, color(&c.edge)),
            );
        }
    }
}

pub struct DisplayState<'a> {
    pub bold: bool,
    pub brightness: u16,
    pub raw: Option<(&'a [u32; 12], u16)>,
    pub text: &'a str,
    pub powered: bool,
    pub shifted: bool,
    pub inverse: bool,
    pub alpha: bool,
    pub recording: bool,
    pub radians: bool,
}

// LCD: contraste contra o fundo; LED: intensidade luminosa dos segmentos.
fn display_ink(ink: Color32, background: Color32, brightness: u16, lcd: bool) -> Color32 {
    let brightness = brightness.clamp(20, 150) as f32;
    if brightness <= 100. {
        background.lerp_to_gamma(ink, brightness / 100.)
    } else {
        ink.lerp_to_gamma(
            if lcd {
                Color32::BLACK
            } else {
                Color32::from_rgb(255, 120, 95)
            },
            (brightness - 100.) / 50.,
        )
    }
}

fn display(p: &egui::Painter, tr: Transform, s: &Skin, state: &DisplayState<'_>) {
    let c = &s.colors;
    let hp = s.display.segments == 14;
    let ink = display_ink(color(&c.ink), color(&c.lcd), state.brightness, hp);
    let bezel = tr.rect(s.display.bezel);
    let glass = tr.rect(s.display.glass);
    gradient(p, bezel, 0.9 * tr.scale, color(&c.edge), color(&c.key_top));
    p.rect_stroke(
        bezel,
        0.9 * tr.scale,
        Stroke::new(0.3 * tr.scale, color(&c.key_face)),
    );
    gradient(
        p,
        glass,
        0.25 * tr.scale,
        if hp {
            color(&c.lcd).gamma_multiply(0.86)
        } else {
            color(&c.lcd)
        },
        color(&c.lcd),
    );
    p.line_segment(
        [glass.left_top(), glass.right_top()],
        Stroke::new(0.3 * tr.scale, Color32::from_black_alpha(90)),
    );
    if !hp {
        label(
            p,
            tr.pos(13., 9.),
            "ti",
            4.4 * tr.scale,
            color(&c.key_text),
            8. * tr.scale,
        );
        label(
            p,
            tr.pos(45., 9.),
            "TEXAS INSTRUMENTS",
            2.7 * tr.scale,
            color(&c.key_text),
            56. * tr.scale,
        );
    }
    if !state.powered {
        return;
    }
    let digits = Rect::from_min_max(
        glass.min + vec2(1.3, 0.9) * tr.scale,
        glass.max - vec2(1.3, 2.5) * tr.scale,
    );
    if let Some((bits, ann)) = state.raw {
        segments::draw_raw(p, digits, bits, ink, state.bold);
        for (i, name) in [
            "BAT", "USER", "G", "RAD", "SHIFT", "0", "1", "2", "3", "4", "PRGM", "ALPHA",
        ]
        .iter()
        .enumerate()
        {
            if ann & (1 << (11 - i)) != 0 {
                p.text(
                    glass.left_bottom() + vec2(1.0 + i as f32 * 5.5, -0.8) * tr.scale,
                    Align2::LEFT_BOTTOM,
                    name,
                    font(1.05 * tr.scale),
                    ink,
                );
            }
        }
        return;
    }
    segments::draw(p, digits, state.text, s.display.digits, hp, ink, state.bold);
    let mut status = Vec::new();
    if state.shifted {
        status.push("SHIFT");
    }
    if state.inverse {
        status.push("INV");
    }
    if state.alpha {
        status.push("ALPHA");
    }
    if state.recording {
        status.push("PRGM");
    }
    if state.radians {
        status.push("RAD");
    }
    p.text(
        glass.left_bottom() + vec2(1.5, -0.8) * tr.scale,
        Align2::LEFT_BOTTOM,
        status.join("   "),
        font(1.25 * tr.scale),
        ink,
    );
}

fn draw_key(
    p: &egui::Painter,
    tr: Transform,
    s: &Skin,
    k: &Key,
    pressed: bool,
    latched: bool,
    hovered: bool,
) {
    let c = &s.colors;
    let hp = s.display.segments == 14;
    let rect = tr.rect(k.rect);
    let mode = k.style == "mode";
    let upper_size = if hp { 1.95 } else { 2.15 } * tr.scale;
    label(
        p,
        pos2(rect.center().x, rect.top() - 1.8 * tr.scale),
        &k.upper,
        upper_size,
        color(&c.secondary),
        rect.width() + 2. * tr.scale,
    );
    let gold = k.style == "gold";
    let light = k.style == "light";
    let (top, face, ink) = if gold {
        (
            color(&c.accent),
            color(&c.accent).gamma_multiply(0.62),
            color(&c.edge),
        )
    } else if light {
        (
            color(&c.light),
            color(&c.light).gamma_multiply(0.65),
            color(&c.edge),
        )
    } else {
        (color(&c.key_top), color(&c.key_face), color(&c.key_text))
    };
    let radius = if mode { 0.4 } else { 0.7 } * tr.scale;
    p.rect_filled(
        rect.expand(0.3 * tr.scale),
        radius + 0.2 * tr.scale,
        color(&c.edge),
    );
    let sink = if pressed { 0.35 } else { 0. } * tr.scale;
    let rect = rect.translate(vec2(0., sink));
    p.rect_filled(rect, radius, face);
    let top_rect = Rect::from_min_max(
        rect.min + vec2(0.35, 0.3) * tr.scale,
        rect.max - vec2(0.35, if hp && !mode { 2.25 } else { 0.95 }) * tr.scale,
    );
    gradient(
        p,
        top_rect,
        radius * 0.7,
        top.gamma_multiply(if pressed { 0.85 } else { 1.17 }),
        top,
    );
    p.line_segment(
        [
            top_rect.left_top() + vec2(radius, 0.),
            top_rect.right_top() - vec2(radius, 0.),
        ],
        Stroke::new(
            0.13 * tr.scale,
            Color32::from_white_alpha(if pressed { 12 } else { 42 }),
        ),
    );
    let single = k.main.chars().count() == 1;
    let size = if mode {
        2.05
    } else if single && !k.main.chars().all(char::is_alphabetic) {
        if hp {
            3.55
        } else {
            4.0
        }
    } else if hp {
        2.65
    } else {
        2.9
    };
    label(
        p,
        top_rect.center(),
        &k.main,
        size * tr.scale,
        ink,
        top_rect.width() - 0.6 * tr.scale,
    );
    if !k.lower.is_empty() {
        label(
            p,
            pos2(rect.center().x, rect.bottom() - 1.1 * tr.scale),
            &k.lower,
            1.65 * tr.scale,
            color(&c.alpha),
            rect.width() - tr.scale,
        );
    }
    if latched {
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(0.28 * tr.scale, color(&c.secondary)),
        );
    } else if hovered {
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(0.15 * tr.scale, Color32::from_white_alpha(65)),
        );
    }
}

pub struct Actions {
    pub key: Option<usize>,
    pub display_scroll: Option<f32>,
}
pub fn draw(ui: &mut egui::Ui, s: &Skin, state: DisplayState<'_>) -> Actions {
    debug_assert_eq!(s.units, "mm");
    let available = ui.available_size();
    let scale = (available.x / s.size[0])
        .min(available.y / s.size[1])
        .max(0.1);
    let size = Vec2::new(s.size[0], s.size[1]) * scale;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let tr = Transform {
        origin: rect.min,
        scale,
    };
    body(ui.painter(), tr, s);
    display(ui.painter(), tr, s, &state);
    let visor = ui.interact(
        tr.rect(s.display.glass),
        ui.id().with("display-wheel"),
        Sense::hover(),
    );
    let display_scroll = visor.hovered().then(|| {
        ui.input_mut(|i| {
            let delta = i.raw_scroll_delta.y;
            i.raw_scroll_delta.y = 0.;
            i.smooth_scroll_delta.y = 0.;
            delta
        })
    });
    visor.on_hover_text(format!(
        "Roda do mouse: ajustar intensidade ({}%)",
        state.brightness
    ));
    let mut action = None;
    for (i, key) in s.keys.iter().enumerate() {
        let key_rect = tr.rect(key.rect);
        let response = ui.interact(key_rect, ui.id().with((&s.name, i)), Sense::click());
        let selected = key.action == "SHIFT" && state.shifted
            || key.action == "INV" && state.inverse
            || key.action == "ALPHA" && state.alpha
            || key.action == "RECORD" && state.recording;
        draw_key(
            ui.painter(),
            tr,
            s,
            key,
            response.is_pointer_button_down_on(),
            selected,
            response.hovered(),
        );
        if response.clicked() {
            let cursor = response.interact_pointer_pos().map(|p| tr.mm(p));
            if cursor.is_none_or(|[x, y]| key.contains(x, y)) {
                action = Some(i);
            }
        }
        response.on_hover_text(key.action(state.shifted, state.alpha));
    }
    Actions {
        key: action,
        display_scroll,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_and_click_use_the_same_coordinates() {
        for scale in [1.0, 3.2, 6.0] {
            let t = Transform {
                origin: pos2(17., 43.),
                scale,
            };
            for s in crate::skin::load() {
                for key in s.keys {
                    let center = t.rect(key.rect).center();
                    let [x, y] = t.mm(center);
                    assert!(key.contains(x, y));
                }
            }
        }
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::*;
    #[test]
    fn wheel_only_on_glass_preserves_scroll_direction_for_both_skins() {
        for skin in crate::skin::load() {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx);
            let mut point = Pos2::ZERO;
            let mut run = |events: Vec<egui::Event>| {
                let mut scroll = None;
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 900.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let size = ui.available_size();
                            let scale = (size.x / skin.size[0]).min(size.y / skin.size[1]);
                            let g = skin.display.glass;
                            point = ui.next_widget_position()
                                + vec2(g[0] + g[2] / 2., g[1] + g[3] / 2.) * scale;
                            scroll = draw(
                                ui,
                                &skin,
                                DisplayState {
                                    bold: false,
                                    brightness: 100,
                                    raw: None,
                                    text: "8888",
                                    powered: true,
                                    shifted: false,
                                    inverse: false,
                                    alpha: false,
                                    recording: false,
                                    radians: false,
                                },
                            )
                            .display_scroll;
                        });
                    },
                );
                (point, scroll)
            };
            let (point, _) = run(vec![]);
            for delta in [-40., 40.] {
                let (_, scroll) = run(vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0., delta),
                        modifiers: Default::default(),
                    },
                ]);
                assert_eq!(scroll, Some(delta), "{}", skin.name);
            }
            let (_, scroll) = run(vec![
                egui::Event::PointerMoved(pos2(790., 890.)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., 40.),
                    modifiers: Default::default(),
                },
            ]);
            assert_eq!(scroll, None, "{}", skin.name);
        }
    }
}
