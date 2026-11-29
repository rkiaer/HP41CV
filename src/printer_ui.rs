use crate::helios::PaperLine;
use eframe::egui::{self, pos2, vec2, Color32, FontId, RichText};
pub enum Paper<'a> {
    Hp(&'a [PaperLine]),
    Ti(&'a str),
}
#[derive(Default)]
pub struct Actions {
    pub connected: Option<bool>,
    pub mode: Option<u8>,
    pub button: Option<bool>,
    pub clear: bool,
}
pub fn show(ui: &mut egui::Ui, paper: &Paper<'_>, connected: bool, mode: u8) -> Actions {
    let mut actions = Actions::default();
    let hp = matches!(paper, Paper::Hp(_));
    ui.heading(if hp { "HP 82143A" } else { "TI PC-100C" });
    ui.horizontal(|ui| {
        let mut on = connected;
        if ui.checkbox(&mut on, "Conectada").changed() {
            actions.connected = Some(on);
        }
        if hp {
            for (m, name) in [(0, "MAN"), (1, "NORM"), (2, "TRACE")] {
                if ui.selectable_label(mode == m, name).clicked() {
                    actions.mode = Some(m);
                }
            }
        } else {
            let mut trace = mode == 2;
            if ui.checkbox(&mut trace, "TRACE").changed() {
                actions.mode = Some(if trace { 2 } else { 0 });
            }
        }
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(connected, egui::Button::new("PRINT"))
            .clicked()
        {
            actions.button = Some(false);
        }
        if ui
            .add_enabled(connected, egui::Button::new("ADV"))
            .clicked()
        {
            actions.button = Some(true);
        }
        if ui.button("Copiar papel").clicked() {
            let text = match paper {
                Paper::Ti(s) => (*s).to_owned(),
                Paper::Hp(lines) => lines
                    .iter()
                    .map(|l| l.text())
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            ui.ctx().copy_text(text);
        }
        if ui.button("Limpar papel").clicked() {
            actions.clear = true;
        }
    });
    ui.label(
        RichText::new(if hp {
            "PRA e PRX: use XEQ, ALPHA, nome, ALPHA."
        } else {
            "Prt: 2nd +/−. Adv: 2nd ponto."
        })
        .small()
        .weak(),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::none()
                .fill(Color32::from_rgb(248, 243, 224))
                .inner_margin(12.)
                .show(ui, |ui| {
                    ui.set_min_width((ui.available_width()).max(280.));
                    ui.set_min_height(250.);
                    let ink = Color32::from_rgb(43, 40, 34);
                    match paper {
                        Paper::Ti(text) => {
                            if text.is_empty() {
                                ui.label(RichText::new(" ").color(ink));
                            } else {
                                for line in text.lines() {
                                    ui.label(
                                        RichText::new(if line.is_empty() { " " } else { line })
                                            .monospace()
                                            .size(18.)
                                            .color(ink),
                                    );
                                }
                            }
                        }
                        Paper::Hp(lines) => {
                            let scale = (ui.available_width() / 168.).min(3.);
                            for line in *lines {
                                let (rect, _) = ui.allocate_exact_size(
                                    vec2(168. * scale, 12. * scale),
                                    egui::Sense::hover(),
                                );
                                for (col, data) in line.columns.iter().enumerate() {
                                    for row in 0..7 {
                                        if data & (1 << row) != 0 {
                                            let point = rect.min
                                                + vec2(col as f32, (row + 1) as f32) * scale;
                                            ui.painter().rect_filled(
                                                egui::Rect::from_min_size(
                                                    point,
                                                    vec2(scale, scale),
                                                ),
                                                0.,
                                                ink,
                                            );
                                        }
                                    }
                                }
                                for glyph in &line.glyphs {
                                    let width = if glyph.wide { 14. } else { 7. };
                                    let at = pos2(
                                        rect.left() + glyph.column as f32 * scale,
                                        rect.top() + scale,
                                    );
                                    let font = FontId::monospace(9. * scale);
                                    let galley = ui.painter().layout_no_wrap(
                                        glyph.ch.to_string(),
                                        font,
                                        ink,
                                    );
                                    if glyph.wide {
                                        let mut enlarged = (*galley).clone();
                                        for row in &mut enlarged.rows {
                                            for vertex in &mut row.visuals.mesh.vertices {
                                                vertex.pos.x *= 2.;
                                            }
                                            row.visuals.mesh_bounds.max.x *= 2.;
                                            row.rect.max.x *= 2.;
                                        }
                                        enlarged.rect.max.x *= 2.;
                                        enlarged.mesh_bounds.max.x *= 2.;
                                        ui.painter().galley(at, std::sync::Arc::new(enlarged), ink);
                                    } else {
                                        ui.painter().galley(
                                            at + vec2(
                                                (width * scale - galley.size().x).max(0.) / 2.,
                                                0.,
                                            ),
                                            galley,
                                            ink,
                                        );
                                    }
                                }
                            }
                        }
                    }
                });
        });
    actions
}
