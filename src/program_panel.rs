use crate::execution::{Breakpoints, Command, Status};
use crate::program_listing::Listing;
use eframe::egui::{self, Align, Color32, RichText};
pub struct ProgramPanel {
    follow: bool,
    last: Option<(String, usize)>,
}
impl Default for ProgramPanel {
    fn default() -> Self {
        Self {
            follow: true,
            last: None,
        }
    }
}
impl ProgramPanel {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        list: &Listing,
        status: &Status,
        points: &mut Breakpoints,
        source: u8,
    ) -> Option<Command> {
        let mut command = None;
        let mut jump = None;
        ui.label(RichText::new(&list.source).small().weak());
        ui.horizontal_wrapped(|ui| {
            for (action, label, enabled, tip) in [
                (
                    Command::Run,
                    "Executar",
                    status.run,
                    "R/S: executar ou retomar",
                ),
                (
                    Command::Pause,
                    "Pausar",
                    status.pause,
                    "R/S: interromper mantendo a posição",
                ),
                (
                    Command::Stop,
                    "Parar",
                    status.stop,
                    "R/S e retorno ao início: GTO .000 (HP), RST (TI)",
                ),
                (
                    Command::Step,
                    "Avançar 1",
                    status.step,
                    "SST quando parado; no ponto de parada, executar a instrução pela ROM até o próximo passo",
                ),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::new(label))
                    .on_hover_text(tip)
                    .clicked()
                {
                    command = Some(action);
                }
            }
        });
        ui.label(
            RichText::new(status.label)
                .small()
                .color(Color32::from_rgb(226, 169, 59)),
        );
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.follow, "Seguir passo atual");
            if ui.button("Copiar listagem").clicked() {
                ui.ctx().copy_text(
                    list.lines
                        .iter()
                        .map(|l| format!("{:03} {}", l.number, l.text))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        });
        ui.label(
            RichText::new("Edição pelas teclas · no depurador: R/S continua, SST avança.")
                .small()
                .weak(),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Clique no passo para marcar ou remover").small()).on_hover_text("Suspende antes de executar o passo. Executar continua; Avançar 1 executa uma instrução pela ROM.");
            if ui.small_button("Limpar pontos").clicked() { points.clear(); }
        });
        if let Some((hit_source, address)) = points.hit {
            if hit_source == source {
                if let Some(line) = list.lines.iter().find(|l| l.address == address) {
                    ui.label(
                        RichText::new(format!(
                            "Antes do passo: {:03} {} · registradores: F2",
                            line.number, line.text
                        ))
                        .small(),
                    );
                }
            }
        }
        if !list.entry_points.is_empty() {
            egui::ComboBox::from_id_salt("program-label-jump")
                .selected_text("Ir para programa…")
                .show_ui(ui, |ui| {
                    for (address, name) in &list.entry_points {
                        if ui.selectable_label(false, name).clicked() {
                            jump = list.lines.iter().position(|l| l.address == *address);
                        }
                    }
                });
        }
        ui.separator();
        let cursor = list
            .active
            .map(|i| (list.source.clone(), list.lines[i].address));
        let changed = cursor != self.last;
        self.last = cursor;
        egui::ScrollArea::both()
            .id_salt("program-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if list.lines.is_empty() {
                    ui.label("Nenhum programa na memória.");
                }
                for (i, line) in list.lines.iter().enumerate() {
                    let selected = list.active == Some(i);
                    let marked = points.contains(source, line.address);
                    let mut label = RichText::new(format!(
                        "{} {} {:03}  {}",
                        if marked {
                            "●"
                        } else if line.executable {
                            "○"
                        } else {
                            " "
                        },
                        if selected { "▶" } else { " " },
                        line.number,
                        line.text
                    ))
                    .monospace();
                    if selected {
                        label = label
                            .color(Color32::from_rgb(226, 169, 59))
                            .strong()
                            .background_color(Color32::from_rgb(57, 47, 27));
                    } else if marked {
                        label = label.color(Color32::from_rgb(240, 110, 100));
                    }
                    let response = ui.add(
                        egui::Label::new(label)
                            .sense(egui::Sense::click())
                            .selectable(false)
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                    if response.clicked() && line.executable {
                        points.toggle(source, line.address);
                    }
                    if jump == Some(i) || selected && self.follow && changed {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    response.on_hover_text(format!(
                        "{} · Endereço {} · bytes {}",
                        if line.executable {
                            "Clique para alternar ponto de parada"
                        } else {
                            "Diretório da biblioteca: dado, sem execução"
                        },
                        line.address,
                        line.bytes
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            });
        command
    }
}
