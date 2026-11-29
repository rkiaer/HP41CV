//! Uma janela nativa por calculadora, com painéis acoplados.
use crate::docking::{DockLayout, Panel};
use crate::program_file::{Preview, ProgramFile};
use crate::{
    fonts,
    hp_hardware::HpHardware,
    render,
    skin::{self, Skin},
    ti_hardware::TiHardware,
};
use eframe::egui::{self, vec2, Color32, Sense, ViewportCommand, WindowLevel};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};
#[derive(Clone, Copy)]
enum FileAction {
    Save,
    Load,
}
struct PendingProgram {
    path: PathBuf,
    file: ProgramFile,
    preview: Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Hp41,
    Ti59,
}
impl Model {
    fn index(self) -> usize {
        if self == Self::Hp41 {
            0
        } else {
            1
        }
    }
    fn name(self) -> &'static str {
        if self == Self::Hp41 {
            "HP41CV"
        } else {
            "TI59"
        }
    }
    fn title(self) -> &'static str {
        if self == Self::Hp41 {
            "HP-41CV"
        } else {
            "TI-59"
        }
    }
}
const POINTS_PER_MM: f32 = 96. / 25.4;
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    zoom: f32,
    top: bool,
    position: Option<[f32; 2]>,
    show_programs: bool,
    show_registers: bool,
    show_printer: bool,
    printer_connected: bool,
    printer_mode: u8,
    program_directory: Option<PathBuf>,
    register_base: crate::registers::Base,
    display_bold: bool,
    display_brightness: u16,
    hp_modules: crate::modules::HpModules,
    ti_library: crate::modules::TiLibrary,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom: 1.25,
            top: false,
            position: None,
            show_programs: true,
            show_registers: false,
            show_printer: false,
            printer_connected: false,
            printer_mode: 0,
            program_directory: None,
            register_base: Default::default(),
            display_bold: false,
            display_brightness: 100,
            hp_modules: Default::default(),
            ti_library: Default::default(),
        }
    }
}
fn local_file(model: Model, suffix: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_owned()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(format!("{}.{suffix}", model.name()))
}
fn save_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::copy(&temp, path)?;
    std::fs::remove_file(temp)?;
    Ok(())
}
enum Machine {
    Hp(HpHardware),
    Ti(TiHardware),
}
struct App {
    model: Model,
    skin: Skin,
    machine: Machine,
    settings: Settings,
    notice: Option<(String, f64)>,
    last_save: f64,
    shifted: bool,
    inverse: bool,
    last_paper: usize,
    program_panel: crate::program_panel::ProgramPanel,
    window_size: egui::Vec2,
    display_wheel: f32,
    hp_listing_page: Option<u8>,
    ti_browse_library: bool,
    file_action: Option<FileAction>,
    pending_program: Option<PendingProgram>,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, model: Model, skin: Skin, settings: Settings) -> Self {
        fonts::install(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        let machine = if model == Model::Hp41 {
            let hp = std::fs::read(local_file(model, "nut.json"))
                .ok()
                .and_then(|b| HpHardware::restore(&b))
                .unwrap_or_default();
            Machine::Hp(hp)
        } else {
            Machine::Ti(TiHardware::default())
        };
        let mut app = Self {
            model,
            skin,
            machine,
            settings,
            notice: None,
            last_save: 0.,
            shifted: false,
            inverse: false,
            last_paper: 0,
            program_panel: Default::default(),
            window_size: egui::Vec2::ZERO,
            display_wheel: 0.,
            hp_listing_page: None,
            ti_browse_library: false,
            file_action: None,
            pending_program: None,
        };
        match &mut app.machine {
            Machine::Hp(hp) => {
                hp.cpu.install_modules(app.settings.hp_modules);
            }
            Machine::Ti(ti) => {
                if app.settings.ti_library != ti.library {
                    let _ = ti.select_library(app.settings.ti_library);
                }
            }
        }
        app.connect_printer(app.settings.printer_connected);
        app.printer_mode();
        let args: Vec<_> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--keys") {
            if let Some(keys) = args.get(i + 1) {
                for key in keys.split_whitespace() {
                    app.pc_key(key);
                }
            }
        }
        app
    }
    fn index_key(&mut self, index: usize) {
        match &mut self.machine {
            Machine::Hp(hp) => {
                hp.key_index(index);
            }
            Machine::Ti(ti) => {
                let code = ((index / 5 + 1) * 10 + index % 5 + 1) as u8;
                ti.key(code);
                if code == 21 {
                    self.shifted = !self.shifted;
                } else if code == 22 {
                    self.inverse = !self.inverse;
                } else {
                    self.shifted = false;
                    self.inverse = false;
                }
            }
        }
    }
    fn pc_key(&mut self, text: &str) {
        if let Machine::Hp(hp) = &mut self.machine {
            if hp.alpha() && text.chars().count() == 1 {
                if let Some(i) = self
                    .skin
                    .keys
                    .iter()
                    .position(|k| k.alpha.eq_ignore_ascii_case(text))
                {
                    hp.key_index(i);
                    return;
                }
            }
            if text == "BST" {
                hp.key_index(14);
                hp.key_index(18);
                return;
            }
        }

        let action = match text {
            "=" if self.model == Model::Hp41 => "ENTER",
            "PRGM" | "LRN" => "RECORD",
            "R/S" => "RUN",
            "CHS" => "+/-",
            "EEX" => "EE",
            "2ND" => "SHIFT",
            "," => ".",
            other => other,
        };
        if let Some(index) = self.skin.keys.iter().position(|k| k.action == action) {
            self.index_key(index);
        } else if let Machine::Hp(hp) = &mut self.machine {
            if action == "ESC" {
                hp.key_index(22);
            }
        }
    }
    fn open_manual(&mut self, ctx: &egui::Context) {
        let model = if self.model == Model::Hp41 {
            crate::manual::Calculator::Hp41Cv
        } else {
            crate::manual::Calculator::Ti59
        };
        if let Err(error) = crate::manual::open(model) {
            self.notify(ctx, format!("Não consegui abrir o manual: {error}"));
        }
    }
    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.pending_program.is_some() {
            return;
        }
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(text) => {
                    if ctx.input(|i| i.modifiers.ctrl || i.modifiers.command) {
                        continue;
                    }
                    for c in text.chars() {
                        if matches!(&self.machine,Machine::Hp(hp)if hp.alpha()) {
                            self.pc_key(&c.to_string());
                            continue;
                        }
                        let action = match c {
                            '0'..='9' | '.' | '+' | '-' | '*' | '/' | '(' | ')' | '=' => {
                                c.to_string()
                            }
                            ',' => ".".into(),
                            'f' | 'F' => "SHIFT".into(),
                            'a' | 'A' if self.model == Model::Hp41 => "ALPHA".into(),
                            'p' | 'P' => "RECORD".into(),
                            's' | 'S' => "STO".into(),
                            'r' | 'R' => "RCL".into(),
                            'c' | 'C' => "+/-".into(),
                            'e' | 'E' => "EE".into(),
                            ' ' => "RUN".into(),
                            _ => continue,
                        };
                        self.pc_key(&action);
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => match key {
                    egui::Key::F1 if !repeat => self.open_manual(ctx),
                    egui::Key::S if modifiers.ctrl => self.file_action = Some(FileAction::Save),
                    egui::Key::O if modifiers.ctrl => self.file_action = Some(FileAction::Load),
                    egui::Key::F2 => {
                        self.settings.show_registers = !self.settings.show_registers;
                    }
                    egui::Key::F3 => self.toggle_printer(),
                    egui::Key::F4 => self.settings.show_programs = !self.settings.show_programs,
                    egui::Key::Enter => self.pc_key(if self.model == Model::Hp41 {
                        "ENTER"
                    } else {
                        "="
                    }),
                    egui::Key::Backspace => self.pc_key(if self.model == Model::Hp41 {
                        "BACK"
                    } else {
                        "CE"
                    }),
                    egui::Key::Escape => self.pc_key(if self.model == Model::Hp41 {
                        "ESC"
                    } else {
                        "CLR"
                    }),
                    egui::Key::ArrowDown => self.pc_key("SST"),
                    egui::Key::ArrowUp => self.pc_key("BST"),
                    egui::Key::Q if modifiers.ctrl => ctx.send_viewport_cmd(ViewportCommand::Close),
                    _ => {}
                },
                _ => {}
            }
        }
    }
    fn size(&self) -> egui::Vec2 {
        vec2(self.skin.size[0], self.skin.size[1]) * POINTS_PER_MM * self.settings.zoom
    }
    fn persist(&mut self, ctx: Option<&egui::Context>) {
        if let Some(ctx) = ctx {
            if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
                self.settings.position = Some([rect.min.x, rect.min.y]);
            }
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.settings) {
            let _ = save_file(&local_file(self.model, "settings.json"), &bytes);
        }
        if let Machine::Hp(hp) = &self.machine {
            if let Ok(bytes) = serde_json::to_vec(&hp.cpu) {
                let _ = save_file(&local_file(self.model, "nut.json"), &bytes);
            }
        }
    }
    fn connect_printer(&mut self, on: bool) {
        self.settings.printer_connected = on;
        match &mut self.machine {
            Machine::Hp(hp) => hp.cpu.set_printer(on),
            Machine::Ti(ti) => ti.set_printer(on),
        };
        self.printer_mode();
    }
    fn printer_mode(&mut self) {
        match &mut self.machine {
            Machine::Hp(hp) => hp.cpu.printer.set_mode(self.settings.printer_mode),
            Machine::Ti(ti) => ti.cpu.printer_trace(self.settings.printer_mode == 2),
        }
    }
    fn toggle_printer(&mut self) {
        self.settings.show_printer = !self.settings.show_printer;

        if self.settings.show_printer && !self.settings.printer_connected {
            self.connect_printer(true);
        }
    }
    fn dock_layout(&self) -> DockLayout {
        DockLayout::new(
            self.size(),
            self.settings.show_programs,
            self.settings.show_registers,
            self.settings.show_printer,
        )
    }
    fn registers_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Exibir:");
            ui.selectable_value(
                &mut self.settings.register_base,
                crate::registers::Base::Decimal,
                "Decimal",
            );
            ui.selectable_value(
                &mut self.settings.register_base,
                crate::registers::Base::Hexadecimal,
                "Hexadecimal",
            );
        });
        ui.label(
            egui::RichText::new(
                if self.settings.register_base == crate::registers::Base::Decimal {
                    "Memória: número BCD · internos: inteiro sem sinal"
                } else {
                    "Conteúdo bruto em nibbles hexadecimais"
                },
            )
            .small()
            .weak(),
        );
        let snapshot = match &self.machine {
            Machine::Hp(hp) => crate::registers::hp_snapshot_base(hp, self.settings.register_base),
            Machine::Ti(ti) => crate::registers::ti_snapshot_base(ti, self.settings.register_base),
        };
        crate::registers::show(ui, &snapshot);
    }
    fn printer_panel(&mut self, ui: &mut egui::Ui) {
        let paper = match &self.machine {
            Machine::Hp(hp) => crate::printer_ui::Paper::Hp(&hp.cpu.printer.paper),
            Machine::Ti(ti) => crate::printer_ui::Paper::Ti(&ti.paper),
        };
        let actions = crate::printer_ui::show(
            ui,
            &paper,
            self.settings.printer_connected,
            self.settings.printer_mode,
        );
        if let Some(on) = actions.connected {
            self.connect_printer(on);
        }
        if let Some(mode) = actions.mode {
            self.settings.printer_mode = mode;
            self.printer_mode();
        }
        if actions.clear {
            match &mut self.machine {
                Machine::Hp(hp) => hp.cpu.printer.paper.clear(),
                Machine::Ti(ti) => ti.paper.clear(),
            };
        }
        if let Some(advance) = actions.button {
            match &mut self.machine {
                Machine::Hp(hp) => hp.print_button(advance),
                Machine::Ti(ti) => ti.print_button(advance),
            };
        }
    }
    fn calculator_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let body = ui.max_rect();
        let background = ui.interact(body, ui.id().with("case"), Sense::click_and_drag());
        let (text, powered, shifted, inverse, alpha, recording, radians) = match &self.machine {
            Machine::Hp(hp) => (
                hp.cpu.text(),
                hp.cpu.display_enable,
                hp.cpu.ann & 0x80 != 0,
                false,
                hp.alpha(),
                hp.cpu.ann & 2 != 0,
                hp.cpu.ann & 0x100 != 0,
            ),
            Machine::Ti(ti) => (
                ti.text.clone(),
                ti.powered,
                self.shifted,
                self.inverse,
                false,
                false,
                false,
            ),
        };
        let action = render::draw(
            ui,
            &self.skin,
            render::DisplayState {
                bold: self.settings.display_bold,
                brightness: self.settings.display_brightness,
                raw: match &self.machine {
                    Machine::Hp(hp) => Some((&hp.cpu.segments, hp.cpu.ann)),
                    _ => None,
                },
                text: &text,
                powered,
                shifted,
                inverse,
                alpha,
                recording,
                radians,
            },
        );
        if self.pending_program.is_none() {
            if let Some(delta) = action.display_scroll {
                self.display_wheel += delta;
                let steps = (self.display_wheel / 40.).trunc() as i32;
                self.display_wheel -= steps as f32 * 40.;
                if steps != 0 {
                    self.settings.display_brightness = (self.settings.display_brightness as i32)
                        .saturating_add(steps.saturating_mul(5))
                        .clamp(20, 150)
                        as u16;
                    if matches!(self.settings.display_brightness, 20 | 150) {
                        self.display_wheel = 0.;
                    }
                    ctx.request_repaint();
                }
            } else {
                self.display_wheel = 0.;
            }
        }
        if let Some(index) = action.key.filter(|_| self.pending_program.is_none()) {
            self.index_key(index);
        }
        let over_key = ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
            let scale = body.width() / self.skin.size[0];
            self.skin
                .keys
                .iter()
                .any(|k| k.contains((p.x - body.left()) / scale, (p.y - body.top()) / scale))
        });
        if background.drag_started() && !over_key {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        background.context_menu(|ui| self.context_menu(ui));
        if let Some((text, until)) = &self.notice {
            if ctx.input(|i| i.time) < *until {
                let rect = egui::Rect::from_center_size(
                    body.center_bottom() - vec2(0., 16.),
                    vec2(body.width() - 12., 26.),
                );
                ui.painter()
                    .rect_filled(rect, 3., Color32::from_black_alpha(230));
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
        }
    }
    fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.notice = Some((text.into(), ctx.input(|i| i.time) + 7.));
    }
    fn program_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame, action: FileAction) {
        let ready = match &self.machine {
            Machine::Hp(hp) => hp.program_file_ready(),
            Machine::Ti(ti) => ti.program_file_ready(),
        };
        if !ready {
            self.notify(
                ctx,
                "Ligue a calculadora e pare o programa antes de salvar ou carregar",
            );
            return;
        }
        let extension = if self.model == Model::Hp41 {
            "hp41prog"
        } else {
            "ti59prog"
        };
        let mut dialog = rfd::FileDialog::new()
            .set_parent(frame)
            .add_filter(self.model.title(), &[extension]);
        if let Some(dir) = &self.settings.program_directory {
            dialog = dialog.set_directory(dir);
        }
        match action {
            FileAction::Save => {
                let result = match &self.machine {
                    Machine::Hp(hp) => ProgramFile::capture_hp(hp),
                    Machine::Ti(ti) => ProgramFile::capture_ti(ti),
                };
                let file = match result {
                    Ok(file) => file,
                    Err(error) => {
                        self.notify(ctx, error);
                        return;
                    }
                };
                if let Some(mut path) = dialog
                    .set_title("Salvar programas")
                    .set_file_name(format!("Programas-{}.{}", self.model.name(), extension))
                    .save_file()
                {
                    if path.extension().is_none() {
                        path.set_extension(extension);
                    }
                    match file.write(&path) {
                        Ok(()) => {
                            self.settings.program_directory = path.parent().map(|p| p.to_owned());
                            self.notify(ctx, "Programas salvos");
                        }
                        Err(error) => self.notify(ctx, format!("Não consegui salvar: {error}")),
                    }
                }
            }
            FileAction::Load => {
                if let Some(path) = dialog.set_title("Carregar programas").pick_file() {
                    let result = ProgramFile::read(&path).and_then(|file| {
                        let preview = match &self.machine {
                            Machine::Hp(hp) => file.preview_hp(hp),
                            Machine::Ti(ti) => file.preview_ti(ti),
                        }?;
                        Ok(PendingProgram {
                            path,
                            file,
                            preview,
                        })
                    });
                    match result {
                        Ok(pending) => self.pending_program = Some(pending),
                        Err(error) => self.notify(ctx, error),
                    }
                }
            }
        }
    }
    fn confirm_program_load(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_program else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        egui::Window::new("Carregar programas")
            .id(egui::Id::new("program-load"))
            .collapsible(false)
            .resizable(false)
            .default_width(440.)
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .show(ctx, |ui| {
                ui.heading("Substituir os programas atuais?");
                ui.label(
                    pending
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                );
                ui.separator();
                ui.label(&pending.preview.description);
                if !pending.preview.lost_registers.is_empty() {
                    ui.colored_label(
                        Color32::from_rgb(230, 170, 80),
                        "Estes registradores têm valores e deixarão de caber:",
                    );
                    egui::ScrollArea::vertical().max_height(80.).show(ui, |ui| {
                        ui.label(
                            pending
                                .preview
                                .lost_registers
                                .iter()
                                .map(|n| format!("R{n:02}"))
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                    });
                }
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    accept = ui.button("Carregar e substituir").clicked();
                    cancel = ui.button("Cancelar").clicked();
                });
            });
        cancel |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if accept {
            let pending = self.pending_program.take().unwrap();
            let result = match &mut self.machine {
                Machine::Hp(hp) => pending.file.apply_hp(hp),
                Machine::Ti(ti) => pending.file.apply_ti(ti),
            };
            match result {
                Ok(()) => {
                    self.settings.program_directory = pending.path.parent().map(|p| p.to_owned());
                    self.connect_printer(self.settings.printer_connected);
                    self.printer_mode();
                    self.persist(None);
                    self.notify(ctx, "Programas carregados");
                }
                Err(error) => self.notify(ctx, error),
            }
        } else if cancel {
            self.pending_program = None;
        }
    }
    fn context_menu(&mut self, ui: &mut egui::Ui) {
        ui.label(self.model.title());
        if ui.button("Manual ilustrado  (F1)").clicked() {
            self.open_manual(ui.ctx());
            ui.close_menu();
        }

        ui.separator();
        if ui.button("Salvar programas…  Ctrl+S").clicked() {
            self.file_action = Some(FileAction::Save);
            ui.close_menu();
        }
        if ui.button("Carregar programas…  Ctrl+O").clicked() {
            self.file_action = Some(FileAction::Load);
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button("Módulos e bibliotecas", |ui| {
            let ready = match &self.machine {
                Machine::Hp(hp) => hp.module_ready(),
                Machine::Ti(ti) => ti.module_ready(),
            };
            if !ready {
                ui.label("Pare o programa e conclua a entrada pelas teclas para trocar.");
            }
            let mut error = None;
            ui.add_enabled_ui(ready, |ui| match &mut self.machine {
                Machine::Hp(hp) => {
                    let mut selection = hp.cpu.modules;
                    let changed = ui
                        .checkbox(&mut selection.math_stat, "Math/Stat · porta 1")
                        .changed()
                        | ui.checkbox(&mut selection.surveying, "Surveying · porta 2")
                            .changed()
                        | ui.checkbox(&mut selection.financial, "Financeiro · porta 3")
                            .changed();
                    if changed {
                        match hp.select_modules(selection) {
                            Ok(()) => {
                                self.settings.hp_modules = selection;
                                self.hp_listing_page = None;
                            }
                            Err(e) => error = Some(e),
                        }
                    }
                }
                Machine::Ti(ti) => {
                    for selection in crate::modules::TiLibrary::ALL {
                        if ui
                            .selectable_label(ti.library == selection, selection.title())
                            .clicked()
                            && ti.library != selection
                        {
                            match ti.select_library(selection) {
                                Ok(()) => {
                                    self.settings.ti_library = selection;
                                    self.ti_browse_library = false;
                                }
                                Err(e) => error = Some(e),
                            }
                        }
                    }
                }
            });
            if let Some(error) = error {
                ui.label(error);
            }
            ui.label("Programas e pontos de parada: painel F4.");
        });
        ui.menu_button("Zoom", |ui| {
            for zoom in [0.75, 1., 1.25, 1.5, 2., 2.5, 3.] {
                if ui
                    .selectable_label(self.settings.zoom == zoom, format!("{:.0}%", zoom * 100.))
                    .clicked()
                {
                    self.settings.zoom = zoom;
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::InnerSize(self.dock_layout().size));
                    ui.close_menu();
                }
            }
        });
        if ui
            .checkbox(&mut self.settings.top, "Sempre no topo")
            .changed()
        {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(if self.settings.top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
        }
        ui.checkbox(&mut self.settings.display_bold, "Visor em negrito")
            .on_hover_text(
                "Engrossa os segmentos e a pontuação do visor para facilitar a leitura.",
            );
        ui.add(
            egui::Slider::new(&mut self.settings.display_brightness, 20..=150)
                .text(if self.model == Model::Hp41 {
                    "Contraste do visor"
                } else {
                    "Brilho do visor"
                })
                .suffix("%"),
        )
        .on_hover_text("Ajusta a intensidade dos segmentos; 100% corresponde à aparência padrão.");
        if ui.small_button("Restaurar intensidade: 100%").clicked() {
            self.settings.display_brightness = 100;
        }
        if ui.button("Copiar visor").clicked() {
            let text = match &self.machine {
                Machine::Hp(hp) => hp.cpu.text(),
                Machine::Ti(ti) => ti.text.clone(),
            };
            ui.ctx().copy_text(text);
            ui.close_menu();
        }
        if ui.button("Ligar / desligar").clicked() {
            match &mut self.machine {
                Machine::Hp(hp) => hp.key_index(0),
                Machine::Ti(ti) => ti.toggle_power(),
            };
            ui.close_menu();
        }
        ui.separator();
        ui.checkbox(&mut self.settings.show_registers, "Registradores  (F2)");
        ui.checkbox(&mut self.settings.show_programs, "Programas  (F4)");
        let mut show = self.settings.show_printer;
        if ui.checkbox(&mut show, "Impressora  (F3)").changed() {
            self.toggle_printer();
        }
        if let Machine::Ti(ti) = &mut self.machine {
            ui.separator();
            if ui.button("Inserir cartão TI59.card").clicked() {
                if let Ok(bytes) = std::fs::read(local_file(self.model, "card")) {
                    ti.insert_card(&bytes);
                } else {
                    self.notice = Some((
                        "Não encontrei TI59.card ao lado do executável".into(),
                        ui.input(|i| i.time) + 4.,
                    ));
                }
                ui.close_menu();
            }
            if ui.button("Inserir cartão em branco").clicked() {
                ti.insert_card(&[]);
                ui.close_menu();
            }
            if ui.button("Ejetar e salvar cartão").clicked() {
                let bytes = ti.eject_card();
                if !bytes.is_empty() {
                    if let Err(e) = save_file(&local_file(self.model, "card"), &bytes) {
                        self.notice = Some((e.to_string(), ui.input(|i| i.time) + 4.));
                    }
                }
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Minimizar").clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
            ui.close_menu();
        }
        if ui.button("Sair").clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn persist_egui_memory(&self) -> bool {
        false
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.keyboard(ctx);
        let dt = (ctx.input(|i| i.stable_dt) * 1000.).clamp(1., 100.) as u32;
        if self.pending_program.is_none() {
            match &mut self.machine {
                Machine::Hp(hp) => {
                    hp.tick(dt);
                    if hp.cpu.printer.paper.len() != self.last_paper {
                        self.last_paper = hp.cpu.printer.paper.len();
                        let text = hp
                            .cpu
                            .printer
                            .paper
                            .iter()
                            .map(|l| l.text())
                            .collect::<Vec<_>>()
                            .join("\n");
                        let _ = save_file(&local_file(self.model, "printer.txt"), text.as_bytes());
                    }
                }
                Machine::Ti(ti) => {
                    ti.tick(dt);
                    if ti.paper.len() != self.last_paper {
                        self.last_paper = ti.paper.len();
                        let _ =
                            save_file(&local_file(self.model, "printer.txt"), ti.paper.as_bytes());
                    }
                }
            }
        }
        let layout = self.dock_layout();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(0.),
            )
            .show(ctx, |ui| {
                if self.pending_program.is_some() {
                    ui.disable();
                }
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(layout.calculator), |ui| {
                    ui.set_clip_rect(layout.calculator);
                    self.calculator_ui(ctx, ui);
                });
                if let Some(sidebar) = layout.sidebar {
                    ui.painter()
                        .rect_filled(sidebar, 0., Color32::from_rgb(25, 26, 27));
                    let header = egui::Rect::from_min_size(sidebar.min, vec2(sidebar.width(), 30.));
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(header.shrink2(vec2(8., 3.))),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut self.settings.show_programs, "Programas (F4)");
                                ui.checkbox(
                                    &mut self.settings.show_registers,
                                    "Registradores (F2)",
                                );
                                let mut show = self.settings.show_printer;
                                if ui.checkbox(&mut show, "Impressora (F3)").changed() {
                                    self.toggle_printer();
                                }
                            });
                        },
                    );
                    for (panel, rect) in &layout.panels {
                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(*rect), |ui| {
                            ui.set_clip_rect(*rect);
                            ui.push_id(format!("{panel:?}"), |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(match panel {
                                        Panel::Programs => "Programas",
                                        Panel::Registers => "Registradores",
                                        Panel::Printer => "Impressora",
                                    });
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("Recolher painel")
                                        .clicked()
                                    {
                                        match panel {
                                            Panel::Programs => self.settings.show_programs = false,
                                            Panel::Registers => {
                                                self.settings.show_registers = false
                                            }
                                            Panel::Printer => self.settings.show_printer = false,
                                        }
                                    }
                                });
                                ui.separator();
                                match panel {
                                    Panel::Programs => {
                                        match &self.machine {
                                            Machine::Hp(hp) => {
                                                let title = match self.hp_listing_page {
                                                    None => "Automática".to_owned(),
                                                    Some(0) => "RAM".to_owned(),
                                                    Some(p) => hp
                                                        .cpu
                                                        .modules
                                                        .pages()
                                                        .into_iter()
                                                        .find(|(page, _)| *page == p)
                                                        .map(|(_, name)| name.to_owned())
                                                        .unwrap_or("RAM".into()),
                                                };
                                                egui::ComboBox::from_id_salt("hp-list-source")
                                                    .selected_text(title)
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut self.hp_listing_page,
                                                            None,
                                                            "Automática",
                                                        );
                                                        ui.selectable_value(
                                                            &mut self.hp_listing_page,
                                                            Some(0),
                                                            "RAM",
                                                        );
                                                        for (page, name) in hp.cpu.modules.pages() {
                                                            ui.selectable_value(
                                                                &mut self.hp_listing_page,
                                                                Some(page),
                                                                name,
                                                            );
                                                        }
                                                    });
                                            }
                                            Machine::Ti(ti) => {
                                                egui::ComboBox::from_id_salt("ti-list-source")
                                                    .selected_text(if self.ti_browse_library {
                                                        ti.library.title()
                                                    } else {
                                                        "Automática / RAM"
                                                    })
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut self.ti_browse_library,
                                                            false,
                                                            "Automática / RAM",
                                                        );
                                                        ui.selectable_value(
                                                            &mut self.ti_browse_library,
                                                            true,
                                                            ti.library.title(),
                                                        );
                                                    });
                                            }
                                        }
                                        let list = match &self.machine {
                                            Machine::Hp(hp) => crate::program_listing::hp_view(
                                                hp,
                                                self.hp_listing_page,
                                            ),
                                            Machine::Ti(ti) => crate::program_listing::ti_view(
                                                ti,
                                                &self.skin,
                                                self.ti_browse_library,
                                            ),
                                        };
                                        let status = match &self.machine {
                                            Machine::Hp(hp) => hp.execution_status(),
                                            Machine::Ti(ti) => ti.execution_status(),
                                        };
                                        let command = match &mut self.machine {
                                            Machine::Hp(hp) => self.program_panel.show(
                                                ui,
                                                &list,
                                                &status,
                                                &mut hp.breakpoints,
                                                list.source_id,
                                            ),
                                            Machine::Ti(ti) => {
                                                let source = list.source_id;
                                                self.program_panel.show(
                                                    ui,
                                                    &list,
                                                    &status,
                                                    &mut ti.breakpoints,
                                                    source,
                                                )
                                            }
                                        };
                                        if let Some(command) = command {
                                            let result = match &mut self.machine {
                                                Machine::Hp(hp) => hp.execution_command(command),
                                                Machine::Ti(ti) => ti.execution_command(command),
                                            };
                                            if let Err(error) = result {
                                                self.notify(ctx, error);
                                            }
                                        }
                                    }
                                    Panel::Registers => self.registers_panel(ui),
                                    Panel::Printer => self.printer_panel(ui),
                                }
                            });
                        });
                    }
                }
            });
        let now = ctx.input(|i| i.time);
        if now - self.last_save > 1. {
            self.last_save = now;
            self.persist(Some(ctx));
        }
        let size = self.dock_layout().size;
        if self.window_size != size {
            self.window_size = size;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        if let Some(action) = self.file_action.take() {
            self.program_dialog(ctx, frame, action);
        }
        if self.pending_program.is_some() {
            self.confirm_program_load(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.persist(None);
    }
}
pub fn run(model: Model) -> eframe::Result<()> {
    let skin = skin::load().into_iter().nth(model.index()).unwrap();
    let mut settings = std::fs::read(local_file(model, "settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
        .unwrap_or_default();
    if !settings.zoom.is_finite() {
        settings.zoom = 1.25;
    }
    settings.zoom = settings.zoom.clamp(0.75, 3.);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(model.title())
        .with_inner_size(
            DockLayout::new(
                vec2(skin.size[0], skin.size[1]) * POINTS_PER_MM * settings.zoom,
                settings.show_programs,
                settings.show_registers,
                settings.show_printer,
            )
            .size,
        )
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_maximize_button(false);
    if let Some(position) = settings.position {
        viewport = viewport.with_position(position);
    }
    if settings.top {
        viewport = viewport.with_window_level(WindowLevel::AlwaysOnTop);
    }
    eframe::run_native(
        model.title(),
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(App::new(cc, model, skin, settings)))),
    )
}
