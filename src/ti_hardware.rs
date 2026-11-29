//! TI-59: ROM original executada pelo TMC0501 em Rust, sem FFI.

use std::collections::VecDeque;

use crate::execution::{self, Command, Job, Phase, Status};
use crate::tmc0501::Tmc0501;

fn rom_words(text: &str) -> Vec<u16> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(a, _)| a.len() == 4 && u16::from_str_radix(a, 16).is_ok())
        .flat_map(|(_, data)| {
            data.split_whitespace()
                .filter_map(|x| u16::from_str_radix(x, 16).ok())
                .map(|x| x & 8191)
        })
        .collect()
}

fn constants(text: &str) -> Vec<u8> {
    let mut inside = false;

    let mut out = Vec::new();

    for line in text.lines() {
        if line.contains("CONSTANT ROM (NUMBER)") {
            inside = true;

            continue;
        }

        if inside && line.starts_with("---") {
            break;
        }

        if !inside {
            continue;
        }

        if let Some((_, data)) = line.split_once(':') {
            let data = data.trim();

            if data.len() == 16 {
                out.extend(
                    data.chars()
                        .rev()
                        .filter_map(|c| c.to_digit(16).map(|n| n as u8)),
                );
            }
        }
    }

    out
}

fn library(text: &str) -> Vec<u8> {
    let mut out = vec![0; 5000];

    let mut end = 0;

    for line in text.lines() {
        if let Some((addr, data)) = line.split_once(':') {
            if let Ok(addr) = addr.trim().parse::<usize>() {
                for (i, value) in data.split_whitespace().enumerate() {
                    if let Ok(byte) = u8::from_str_radix(value, 16) {
                        if addr + i < out.len() {
                            out[addr + i] = byte;

                            end = end.max(addr + i + 1);
                        }
                    }
                }
            }
        }
    }

    out.truncate(end);

    out
}

pub struct TiHardware {
    pub cpu: Tmc0501,
    pub library: crate::modules::TiLibrary,
    printer_held: Option<(bool, u32)>,
    queue: VecDeque<u8>,
    held: Option<(u8, u32)>,
    release_wait: u32,
    control: Option<Job>,
    debugger: execution::Debugger,
    paused: bool,
    pub breakpoints: execution::Breakpoints,
    step_operand: bool,

    pub text: String,
    pub powered: bool,
    pub printer: bool,
    pub paper: String,
}

impl Default for TiHardware {
    fn default() -> Self {
        Self::new().expect("ROM TI-59 incorporada inválida")
    }
}

impl TiHardware {
    pub fn breakpoint_cursor(&self) -> Option<(u8, usize)> {
        self.debugger.suspended
    }
    pub fn program_running(&self) -> bool {
        self.debugger.suspended.is_none() && self.firmware_running()
    }
    fn firmware_running(&self) -> bool {
        self.cpu.fb & 1 != 0 || self.cpu.program_source() != 0 && !self.idle()
    }
    fn control_mode(&self) -> bool {
        self.powered && self.cpu.fb & 0x1400 == 0 && self.cpu.fa & 0x381 == 0
    }
    pub fn execution_status(&self) -> Status {
        if self.debugger.suspended.is_some() {
            return Status {
                label: "Ponto de parada · antes do passo",
                run: true,
                pause: false,
                stop: true,
                step: true,
            };
        }
        let free = self.queue.is_empty()
            && self.held.is_none()
            && self.release_wait == 0
            && self.printer_held.is_none();
        {
            let mut status = execution::status(
                self.program_running(),
                self.control_mode() && free && self.idle(),
                self.powered && free,
                self.control,
                self.paused,
            );
            if self.control.is_none()
                && free
                && self.idle()
                && self.powered
                && self.cpu.fb & 0x400 == 0
                && self.step_operand
                && (self.cpu.fb & 0x1000 != 0 || self.cpu.fa & 1 != 0)
            {
                status.step = true;
                status.stop = true;
                status.label = "SST · leitura de argumento";
            }
            if self.control.is_none() && !self.program_running() {
                if !self.powered {
                    status.label = "Desligada";
                } else if self.cpu.fb & 0x400 != 0 {
                    status.label = "LRN · edição pelas teclas";
                } else if !self.control_mode() && !self.step_operand {
                    status.label = "Conclua a entrada de argumento";
                }
            }
            if self.paused && self.breakpoints.hit.is_some() {
                status.label = "Ponto de parada";
            }
            status
        }
    }
    pub fn execution_command(&mut self, command: Command) -> Result<(), String> {
        if self.debugger.suspended.is_some() {
            match command {
                Command::Run | Command::Step => {
                    self.debugger.resume(command == Command::Step);
                    self.breakpoints.hit = None;
                    self.paused = false;
                    return Ok(());
                }
                Command::Stop => {
                    self.debugger.cancel();
                    self.breakpoints.hit = None;
                    self.paused = false;
                    self.control = Some(Job {
                        command: Command::Stop,
                        phase: Phase::Interrupt { sent: false },
                    });
                    return Ok(());
                }
                Command::Pause => return Err("O depurador já está parado antes do passo".into()),
            }
        }
        let s = self.execution_status();
        let allowed = match command {
            Command::Run => s.run,
            Command::Pause => s.pause,
            Command::Stop => s.stop,
            Command::Step => s.step,
        };
        if !allowed {
            return Err(
                "Espere a operação terminar e saia de LRN ou da entrada de argumentos".into(),
            );
        }
        if matches!(command, Command::Run | Command::Step | Command::Stop) {
            self.breakpoints.hit = None;
        }
        let phase = match command {
            Command::Run => {
                self.queue.push_back(91);
                self.paused = false;
                self.step_operand = false;
                Phase::Drain
            }
            Command::Step => {
                self.step_operand = true;
                self.queue.push_back(41);
                Phase::Drain
            }
            Command::Pause => Phase::Interrupt { sent: false },
            Command::Stop => {
                self.paused = false;
                self.step_operand = false;
                if self.program_running() {
                    Phase::Interrupt { sent: false }
                } else {
                    Phase::Reset
                }
            }
        };
        self.control = Some(Job { command, phase });
        Ok(())
    }

    fn service_breakpoints(&mut self) -> bool {
        if self.debugger.suspended.is_some() {
            return true;
        }
        if self.breakpoints.is_empty() && !self.debugger.monitoring() {
            return false;
        }
        if !self.firmware_running() {
            return false;
        }
        if self
            .control
            .is_some_and(|j| !matches!(j.command, Command::Run | Command::Step))
        {
            return false;
        }

        // STEP_DISPATCH: byte já buscado, antes da execução, em todas as origens.
        if self.cpu.pc != 0x837 {
            return false;
        }
        let source = self.cpu.program_source();
        let address = if source == 1 {
            let Some(address) = self.cpu.active_library_step() else {
                return false;
            };
            address
        } else {
            self.cpu.program_counter()
        };
        let location = (source, address);
        if self
            .debugger
            .checkpoint(location, self.breakpoints.contains(location.0, location.1))
        {
            self.breakpoints.hit = Some(location);
            return true;
        }
        false
    }
    fn service_control(&mut self) {
        let Some(mut job) = self.control else {
            return;
        };
        let free = self.queue.is_empty() && self.held.is_none() && self.release_wait == 0;
        match job.phase {
            Phase::Interrupt { sent: false } => {
                if !self.program_running() {
                    job.phase = if job.command == Command::Stop {
                        Phase::Reset
                    } else {
                        Phase::Drain
                    };
                } else if free {
                    self.cpu.key(91, true);
                    self.held = Some((91, 1422));
                    job.phase = Phase::Interrupt { sent: true };
                }
            }
            Phase::Interrupt { sent: true } => {
                if free && !self.program_running() && self.idle() {
                    job.phase = if job.command == Command::Stop {
                        Phase::Reset
                    } else {
                        Phase::Drain
                    };
                }
            }
            Phase::Reset => {
                if free && self.idle() {
                    self.queue.push_back(81);
                    job.phase = Phase::Drain;
                }
            }
            Phase::Drain => {
                if free && (job.command == Command::Run || !self.program_running() && self.idle()) {
                    self.paused = job.command == Command::Pause;
                    if job.command == Command::Step {
                        self.step_operand = self.cpu.fb & 0x1000 != 0 || self.cpu.fa & 1 != 0;
                    }
                    self.control = None;
                    return;
                }
            }
        }
        self.control = Some(job);
    }
    pub fn module_ready(&self) -> bool {
        self.program_file_ready() && self.control_mode() && self.release_wait == 0
    }
    pub fn select_library(&mut self, selection: crate::modules::TiLibrary) -> Result<(), String> {
        if !self.module_ready() {
            return Err(
                "Pare o programa e conclua a entrada pelas teclas antes de trocar a biblioteca"
                    .into(),
            );
        }
        self.cpu.replace_library(library(selection.image()));
        self.library = selection;
        self.breakpoints.clear();
        // Pgm 00 e RST originais, para não reaproveitar a posição de outra biblioteca.
        for code in [21, 31, 92, 92, 81] {
            self.tap(code);
        }
        Ok(())
    }
    pub fn program_file_ready(&self) -> bool {
        self.powered
            && self.control.is_none()
            && !self.program_running()
            && self.queue.is_empty()
            && self.held.is_none()
            && self.printer_held.is_none()
            && self.idle()
    }
    pub fn new() -> Result<Self, String> {
        let words: Vec<u16> = [
            include_str!("../assets/roms/ti59/TMC0582.txt"),
            include_str!("../assets/roms/ti59/TMC0583.txt"),
            include_str!("../assets/roms/ti59/TMC0571B.txt"),
        ]
        .into_iter()
        .flat_map(rom_words)
        .collect();

        let k: Vec<u8> = [
            include_str!("../assets/roms/ti59/TMC0582-CONST-K.txt"),
            include_str!("../assets/roms/ti59/TMC0583-CONST-K.txt"),
        ]
        .into_iter()
        .flat_map(constants)
        .collect();

        let lib = library(include_str!("../assets/roms/ti59/TMC0541.txt"));

        if words.len() != 6144
            || words[0] != 0xa01
            || words[6143] != 0x1987
            || k.len() != 1024
            || lib.is_empty()
        {
            return Err("ROM TI-59 incompleta".into());
        }

        let mut cpu = Tmc0501::new(words, k, lib);
        cpu.reset();
        cpu.steps(30000);

        let mut m = Self {
            cpu,
            library: Default::default(),
            printer_held: None,
            queue: VecDeque::new(),
            held: None,
            release_wait: 0,
            control: None,
            debugger: Default::default(),
            paused: false,
            breakpoints: Default::default(),
            step_operand: false,
            text: String::new(),
            powered: true,
            printer: false,
            paper: String::new(),
        };
        m.refresh();
        Ok(m)
    }

    pub fn key(&mut self, code: u8) {
        if self.debugger.suspended.is_some() {
            let command = match code {
                91 => Some(Command::Run),
                41 => Some(Command::Step),
                81 => Some(Command::Stop),
                _ => None,
            };
            if let Some(command) = command {
                let _ = self.execution_command(command);
            }
            return;
        }
        if self.control.is_some() {
            return;
        }
        if self.cpu.fb & 0x400 != 0 || code == 31 {
            self.breakpoints.clear();
        }
        self.paused = false;
        self.step_operand = code == 41;
        if self.powered && (11..=95).contains(&code) && (1..=5).contains(&(code % 10)) {
            self.queue.push_back(code);
        }
    }

    pub fn tick(&mut self, ms: u32) {
        if !self.powered {
            return;
        }
        let mut cycles = ms.min(100) * 1421875 / 100000;

        while cycles > 0 {
            if self.service_breakpoints() {
                return;
            }
            self.service_control();
            let interrupt_key =
                self.program_running() && matches!(self.queue.front(), Some(91 | 81));
            if self.held.is_none() && self.release_wait == 0 && (self.idle() || interrupt_key) {
                if let Some(code) = self.queue.pop_front() {
                    self.cpu.key(code, true);
                    self.held = Some((code, 1422));
                }
            }

            let n = cycles.min(
                if self.breakpoints.is_empty() && !self.debugger.monitoring() {
                    100
                } else {
                    1
                },
            );
            if let Some((advance, left)) = self.printer_held {
                if left <= n {
                    self.cpu.printer_button(advance, false);
                    self.printer_held = None;
                } else {
                    self.printer_held = Some((advance, left - n));
                }
            }
            self.release_wait = self.release_wait.saturating_sub(n);
            self.cpu.steps(n);
            cycles -= n;

            if let Some((code, left)) = self.held {
                if left <= n {
                    if matches!(
                        self.control,
                        Some(Job {
                            phase: Phase::Interrupt { sent: true },
                            ..
                        })
                    ) && self.program_running()
                    {
                        self.held = Some((code, 1));
                        continue;
                    }
                    self.cpu.key(code, false);
                    self.held = None;
                    self.release_wait = 1422;
                } else {
                    self.held = Some((code, left - n));
                }
            }
        }
        if !self.firmware_running() && self.idle() {
            self.debugger.stepping = false;
        }
        self.refresh();
    }

    pub fn idle(&self) -> bool {
        self.cpu.idle()
    }

    pub fn refresh(&mut self) {
        let d = self.cpu.take_display();
        let mut text = String::new();

        for i in (0..12).rev() {
            if d.lit[i] > 0 {
                let ch = match d.ctrl[i] {
                    0 | 1 | 8 | 9 => (b'0' + (d.digits[i] & 15) % 10) as char,
                    2 => '"',
                    4 => '\'',
                    5 => 'o',
                    6 => '-',
                    _ => ' ',
                };
                text.push(ch);
                if d.dp[i] > 0 {
                    text.push('.');
                }
            } else {
                text.push(' ');
            }
        }

        self.text = text;
        for line in self.cpu.drain_paper() {
            self.paper.push_str(&line);
            self.paper.push('\n');
        }
    }

    pub fn toggle_power(&mut self) {
        self.debugger.cancel();
        self.breakpoints.hit = None;
        self.control = None;
        self.paused = false;
        self.step_operand = false;
        self.powered = !self.powered;
        self.queue.clear();
        self.held = None;
        self.release_wait = 0;
        if self.powered {
            self.cpu.reset();
            self.cpu.steps(30000);
            self.refresh();
        }
    }

    pub fn print_button(&mut self, advance: bool) {
        if self.printer {
            self.cpu.printer_button(advance, true);
            self.printer_held = Some((advance, 1422));
        }
    }
    pub fn set_printer(&mut self, on: bool) {
        self.printer = on;
        self.cpu.set_printer(on);
    }

    pub fn program_step(&self, n: usize) -> u8 {
        if n >= 960 {
            return 0;
        }
        let r = self.cpu.ram[n / 8];
        r[(n % 8) * 2 + 1] * 10 + r[(n % 8) * 2]
    }

    pub fn partition(&self) -> usize {
        self.cpu.scom[9][0] as usize * 80
    }

    pub fn data_register_count(&self) -> usize {
        let r = self.cpu.scom[13];
        let top = r[5] as usize * 100 + r[4] as usize * 10 + r[3] as usize;
        if top == 0 {
            120
        } else {
            (top + 1).min(120)
        }
    }

    pub fn data_register_raw(&self, n: usize) -> Option<&[u8; 16]> {
        self.data_register_count()
            .checked_sub(n + 1)
            .and_then(|i| self.cpu.ram.get(i))
    }

    pub fn register(&self, n: usize) -> f64 {
        let Some(r) = self.data_register_raw(n) else {
            return 0.;
        };
        decode_bcd(r)
    }

    pub fn insert_card(&mut self, bytes: &[u8]) {
        self.cpu.insert_card(bytes);
    }

    pub fn eject_card(&mut self) -> Vec<u8> {
        self.cpu.eject_card()
    }

    pub fn tap(&mut self, code: u8) {
        self.step_operand = code == 41;
        self.cpu.key(code, true);
        self.cpu.steps(1422);
        self.cpu.key(code, false);
        self.cpu.steps(1422);

        for _ in 0..20000 {
            if self.idle() {
                break;
            }
            self.cpu.steps(100);
        }

        self.cpu.steps(300);
        self.refresh();
        self.cpu.steps(300);
        self.refresh();
    }
}

/// Conversão apenas para inspeção; o processador calcula com dígitos BCD.

pub fn decode_bcd(r: &[u8; 16]) -> f64 {
    let exp = (r[2] as i32 * 10 + r[1] as i32) * if r[0] & 4 != 0 { -1 } else { 1 };
    let m = r[3..]
        .iter()
        .rev()
        .fold(0., |v, n| v * 10. + (*n & 15) as f64)
        / 1e12;
    m * 10f64.powi(exp) * if r[0] & 2 != 0 { -1. } else { 1. }
}
