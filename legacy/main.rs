#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
mod fonts;
mod render;
mod segments;
mod skin;
mod ti59;

use eframe::egui::{self, Color32};
use hp41_core::{format_hpnum, CalcState};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    hp: CalcState,
    ti: ti59::Ti59,
    model: usize,
    programs: [String; 2],
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            hp: CalcState::new(),
            ti: Default::default(),
            model: 0,
            programs: [
                "# Área do círculo: informe o raio em X e execute\nENTER\n*\nPI\n*\nSTOP".into(),
                "# Área do círculo: digite o raio e execute\nSQR\n*\nPI\n=\nSTOP".into(),
            ],
        }
    }
}

#[derive(Default)]
struct Runner {
    lines: Vec<String>,
    pc: usize,
    count: usize,
    calls: Vec<usize>,
    model: usize,
}
struct App {
    data: Saved,
    error: String,
    register: u8,
    command: String,
    runner: Option<Runner>,
    recording: bool,
    powered: bool,
    help: bool,
    skins: [skin::Skin; 2],
    shifted: bool,
    inverse: bool,
    pending: Option<(String, String)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        fonts::install(&cc.egui_ctx);
        let mut data = cc
            .storage
            .and_then(|s| s.get_string("calculadoras-v1"))
            .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
            .unwrap_or_default();
        data.model = data.model.min(1);
        Self {
            data,
            error: String::new(),
            register: 0,
            command: String::new(),
            runner: None,
            recording: false,
            powered: true,
            help: false,
            skins: skin::load(),
            shifted: false,
            inverse: false,
            pending: None,
        }
    }
    fn key(&mut self, k: &str) {
        if !self.powered || self.runner.is_some() {
            return;
        }
        self.error.clear();
        if let Some((kind, mut digits)) = self.pending.take() {
            if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() {
                digits.push_str(k);
                if digits.len() == 2 {
                    self.key(&format!("{kind} {digits}"));
                } else {
                    self.pending = Some((kind, digits));
                }
            } else {
                self.error = "Use dois dígitos para selecionar o registrador".into();
            }
            return;
        }
        if k.starts_with("CALL ") || k.starts_with("XEQ ") {
            self.start();
            let target = format!("LBL {}", k[4..].trim());
            if let Some(r) = &mut self.runner {
                if let Some(pc) = r.lines.iter().position(|s| s == &target) {
                    r.pc = pc + 1;
                } else {
                    self.runner = None;
                    self.error = format!("Rótulo ausente: {}", k[4..].trim());
                }
            }
            return;
        }
        if let Some(letter) = k.strip_prefix("ALPHA:") {
            if let Some(c) = letter.chars().next() {
                let _ =
                    hp41_core::ops::dispatch(&mut self.data.hp, hp41_core::ops::Op::AlphaAppend(c));
            }
            return;
        }
        if self.recording {
            self.data.programs[self.data.model].push_str(k);
            self.data.programs[self.data.model].push('\n');
            return;
        }
        if let Err(e) = self.execute(k) {
            self.error = e;
        }
    }
    fn execute(&mut self, k: &str) -> Result<(), String> {
        if self.data.model == 0 {
            engine::hp_key(&mut self.data.hp, k)
        } else {
            self.data.ti.press(k)
        }
    }
    fn display(&self) -> String {
        if !self.powered {
            return String::new();
        }
        if !self.error.is_empty() {
            return "ERRO".into();
        }
        if self.data.model == 1 {
            return self.data.ti.display();
        }
        if !self.data.hp.entry_buf.is_empty() {
            return self.data.hp.entry_buf.clone();
        }
        format_hpnum(&self.data.hp.stack.x, &self.data.hp.display_mode)
    }
    fn start(&mut self) {
        if !self.powered {
            return;
        }
        self.recording = false;
        self.error.clear();
        let lines = self.data.programs[self.data.model]
            .lines()
            .map(|s| s.split('#').next().unwrap_or("").trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        self.runner = Some(Runner {
            lines,
            model: self.data.model,
            ..Default::default()
        });
    }
    fn tick(&mut self) {
        let Some(mut r) = self.runner.take() else {
            return;
        };
        for _ in 0..50 {
            if r.pc >= r.lines.len() {
                return;
            }
            if r.count >= 100_000 {
                self.error = "Programa interrompido após 100.000 instruções".into();
                return;
            }
            let line = r.lines[r.pc].clone();
            r.pc += 1;
            r.count += 1;
            let result: Result<(), String> = (|| {
                if line == "STOP" || line == "R/S" {
                    return Ok(());
                }
                if line.starts_with("LBL ") {
                    return Ok(());
                }
                if line.starts_with("GTO ") || line.starts_with("XEQ ") {
                    let label = format!("LBL {}", line[4..].trim());
                    let pos = r
                        .lines
                        .iter()
                        .position(|s| s == &label)
                        .ok_or("Rótulo não encontrado")?;
                    if line.starts_with("XEQ") {
                        if r.calls.len() >= 8 {
                            return Err("Limite de subprogramas atingido".into());
                        }
                        r.calls.push(r.pc);
                    }
                    r.pc = pos + 1;
                    return Ok(());
                }
                if line == "RTN" {
                    r.pc = r.calls.pop().unwrap_or(r.lines.len());
                    return Ok(());
                }
                if line.starts_with("NUM ") {
                    let text = line[4..].trim();
                    if r.model == 0 {
                        return engine::hp_number(&mut self.data.hp, text);
                    }
                    let value: f64 = text.parse().map_err(|_| "Número inválido")?;
                    if !value.is_finite() {
                        return Err("Número fora do intervalo".into());
                    }
                    self.data.ti.press("CE")?;
                    for c in text.to_lowercase().chars() {
                        let key = match c {
                            'e' => "EE".to_string(),
                            '-' => "+/-".to_string(),
                            _ => c.to_string(),
                        };
                        self.data.ti.press(&key)?;
                    }
                    return Ok(());
                }
                self.execute(&line)
            })();
            if let Err(e) = result {
                self.error = format!("Instrução {} ({line}): {e}", r.pc);
                return;
            }
            if line == "STOP" || line == "R/S" {
                return;
            }
        }
        self.runner = Some(r);
    }
    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(s) => {
                    for c in s.chars() {
                        let k = match c {
                            '0'..='9' | '.' | '+' | '-' | '*' | '/' | '(' | ')' | '^' | '=' => {
                                Some(c.to_string())
                            }
                            ',' => Some(".".into()),
                            _ => None,
                        };
                        if let Some(k) = k {
                            self.key(&k);
                        }
                    }
                }
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                } => self.key(if self.data.model == 0 { "ENTER" } else { "=" }),
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } => self.key("BACK"),
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } => {
                    self.runner = None;
                    self.pending = None;
                    self.shifted = false;
                    self.inverse = false;
                    self.error.clear();
                }
                _ => {}
            }
        }
    }
    fn calculator(&mut self, ui: &mut egui::Ui) {
        let display = if let Some((kind, digits)) = &self.pending {
            format!("{kind} {digits}_")
        } else if self.data.model == 0 && self.data.hp.alpha_mode {
            self.data.hp.alpha_reg.clone()
        } else {
            self.display()
        };
        let radians = if self.data.model == 1 {
            self.data.ti.radians
        } else {
            matches!(self.data.hp.angle_mode, hp41_core::AngleMode::Rad)
        };
        let action = render::draw(
            ui,
            &self.skins[self.data.model],
            render::DisplayState {
                text: &display,
                powered: self.powered,
                shifted: self.shifted,
                inverse: self.inverse,
                alpha: self.data.model == 0 && self.data.hp.alpha_mode,
                recording: self.recording,
                radians,
            },
        );
        if let Some(action) = action {
            self.physical_key(&action);
        }
    }

    fn physical_key(&mut self, action: &str) {
        match action {
            "POWER" => {
                self.powered = !self.powered;
                self.runner = None;
                return;
            }
            "SHIFT" => {
                self.shifted = !self.shifted;
                return;
            }
            "INV" => {
                self.inverse = !self.inverse;
                self.shifted = false;
                return;
            }
            "RECORD" => {
                self.recording = !self.recording;
                self.help = true;
                return;
            }
            "RUN" => {
                if self.runner.is_some() {
                    self.runner = None;
                } else {
                    self.start();
                }
                return;
            }
            "STO" | "RCL" => {
                self.pending = Some((action.into(), String::new()));
                self.shifted = false;
                return;
            }
            "XEQ" | "GTO" | "SBR" | "LBL" | "FIX" => {
                self.help = true;
                self.command = format!("{action} ");
                self.shifted = false;
                return;
            }
            "RST" => {
                self.runner = None;
                return;
            }
            "ALPHA" if self.data.model == 0 => {
                let _ =
                    hp41_core::ops::dispatch(&mut self.data.hp, hp41_core::ops::Op::AlphaToggle);
                return;
            }
            _ => {}
        }
        let action = if self.inverse {
            match action {
                "LN" => "EXP",
                "LOG" => "10^X",
                "SIN" => "ASIN",
                "COS" => "ACOS",
                "TAN" => "ATAN",
                "SQR" => "SQRT",
                "SQRT" => "SQR",
                _ => action,
            }
        } else {
            action
        };
        self.shifted = false;
        self.inverse = false;
        self.key(action);
    }

    fn bench(&mut self, ui: &mut egui::Ui) {
        ui.label("Programação em formato próprio • simulação parcial");
        if self.data.model == 0 {
            for (name, n) in [
                ("T", &self.data.hp.stack.t),
                ("Z", &self.data.hp.stack.z),
                ("Y", &self.data.hp.stack.y),
                ("X", &self.data.hp.stack.x),
            ] {
                ui.monospace(format!(
                    "{name}   {}",
                    format_hpnum(n, &self.data.hp.display_mode)
                ));
            }
        }
        ui.horizontal(|ui| {
            if ui
                .button(if self.recording {
                    "Encerrar gravação"
                } else {
                    "Gravar teclas"
                })
                .clicked()
            {
                self.recording = !self.recording;
            }
            if ui
                .button(if self.runner.is_some() {
                    "Parar"
                } else {
                    "Executar"
                })
                .clicked()
            {
                if self.runner.is_some() {
                    self.runner = None;
                } else {
                    self.start();
                }
            }
        });
        ui.add_enabled(
            self.runner.is_none(),
            egui::TextEdit::multiline(&mut self.data.programs[self.data.model])
                .font(egui::TextStyle::Monospace)
                .desired_width(340.)
                .desired_rows(14),
        );
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.command)
                    .desired_width(240.)
                    .hint_text("Comando: FIX 4, STO 01..."),
            );
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Enviar").clicked() || enter {
                let command = std::mem::take(&mut self.command).trim().to_uppercase();
                if !command.is_empty() {
                    self.key(&command);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Registro");
            ui.add(egui::DragValue::new(&mut self.register).range(0..=99));
            if ui.button("STO").clicked() {
                self.key(&format!("STO {:02}", self.register));
            }
            if ui.button("RCL").clicked() {
                self.key(&format!("RCL {:02}", self.register));
            }
        });
        ui.separator();
        ui.label("Um comando por linha: NUM 12.5, ENTER, +, *, STO 01, RCL 01, LBL A, GTO A, XEQ A, RTN, STOP. Cada execução começa na primeira linha. O botão R/S executa o texto deste editor.");
        ui.label("As teclas seguem a disposição original. Funções ainda ausentes informam isso ao clicar. A aparência é desenhada em Rust, a partir das skins em assets/.");
        ui.label("Estado salvo ao fechar normalmente. Sem ROMs, cartões originais ou periféricos nesta versão. Consulte README.md para os limites.");
        ui.separator();
        ui.hyperlink_to(
            "Referência de arquitetura: seu emulador HP-12C",
            "https://github.com/rkiaer/hp12c-emulator-rust",
        );
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(json) = serde_json::to_string(&self.data) {
            storage.set_string("calculadoras-v1", json);
        }
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_theme(egui::ThemePreference::Dark);
        self.tick();
        self.keyboard(ctx);
        if self.runner.is_some() {
            ctx.request_repaint();
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in ["HP-41CV", "TI-59"].iter().enumerate() {
                    if ui
                        .add_enabled(
                            self.runner.is_none(),
                            egui::Button::new(*name).selected(self.data.model == i),
                        )
                        .clicked()
                    {
                        self.data.model = i;
                        self.recording = false;
                        self.error.clear();
                        self.shifted = false;
                        self.inverse = false;
                        self.pending = None;
                    }
                }
                if ui.button("Programas e ajuda").clicked() {
                    self.help = !self.help;
                }
                if self.data.model == 1
                    && ui
                        .button(if self.powered { "Desligar" } else { "Ligar" })
                        .clicked()
                {
                    self.powered = !self.powered;
                    self.runner = None;
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(Color32::from_rgb(255, 145, 120), &self.error);
            } else {
                ui.label(if self.recording {
                    "Gravando teclas no programa"
                } else if self.runner.is_some() {
                    "Executando · Esc para parar"
                } else {
                    "Mouse ou teclado · Enter confirma · Esc cancela"
                });
            }
        });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(27, 29, 30))
                    .inner_margin(14.),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    self.calculator(ui);
                });
            });
        if self.help {
            let mut open = true;
            egui::Window::new("Programas e ajuda")
                .open(&mut open)
                .default_width(370.)
                .vscroll(true)
                .show(ctx, |ui| self.bench(ui));
            self.help = open;
        }
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([510.0, 900.0])
            .with_min_inner_size([390.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "HP-41CV & TI-59 — Calculadoras clássicas",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        App {
            data: Saved::default(),
            error: String::new(),
            register: 0,
            command: String::new(),
            runner: None,
            recording: false,
            powered: true,
            help: false,
            skins: skin::load(),
            shifted: false,
            inverse: false,
            pending: None,
        }
    }
    #[test]
    fn hp_program_with_subroutine() {
        let mut a = app();
        a.data.programs[0] = "NUM 3\nXEQ DOBRO\nSTOP\nLBL DOBRO\nENTER\n+\nRTN".into();
        a.start();
        while a.runner.is_some() {
            a.tick();
        }
        assert!(a.error.is_empty(), "{}", a.error);
        assert_eq!(a.data.hp.stack.x, hp41_core::HpNum::from(6));
    }
    #[test]
    fn ti_circle_program() {
        let mut a = app();
        a.data.model = 1;
        a.key("2");
        a.start();
        while a.runner.is_some() {
            a.tick();
        }
        assert!(a.error.is_empty(), "{}", a.error);
        assert!((a.data.ti.x - 4.0 * std::f64::consts::PI).abs() < 1e-12);
    }
    #[test]
    fn loop_is_bounded() {
        let mut a = app();
        a.data.programs[0] = "LBL A\nGTO A".into();
        a.start();
        for _ in 0..2002 {
            a.tick();
        }
        assert!(a.runner.is_none());
        assert!(a.error.contains("100.000"));
    }
    #[test]
    fn saved_state_round_trip() {
        let mut a = app();
        a.key("7");
        a.key("ENTER");
        a.key("STO 02");
        a.data.model = 1;
        a.key("9");
        a.key("STO 03");
        let json = serde_json::to_string(&a.data).unwrap();
        let data: Saved = serde_json::from_str(&json).unwrap();
        assert_eq!(data.ti.registers[3], 9.0);
        assert_eq!(data.hp.stack.x, hp41_core::HpNum::from(7));
        assert_eq!(data.programs, a.data.programs);
    }
}
