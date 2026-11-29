//! Teclado físico e temporização do Nut; funções executadas pela ROM.
use crate::execution::{self, Command, Job, Phase, Status};
use crate::nut::Nut;
use std::collections::VecDeque;
pub const KEYS: [u8; 39] = [
    0x18, 0xc6, 0xc5, 0xc4, 0x10, 0x30, 0x70, 0x80, 0xc0, 0x11, 0x31, 0x71, 0x81, 0xc1, 0x12, 0x32,
    0x72, 0x82, 0xc2, 0x13, 0x73, 0x83, 0xc3, 0x14, 0x34, 0x74, 0x84, 0x15, 0x35, 0x75, 0x85, 0x16,
    0x36, 0x76, 0x86, 0x17, 0x37, 0x77, 0x87,
];
pub struct HpHardware {
    pub cpu: Nut,
    queue: VecDeque<u8>,
    held: usize,
    cooldown: usize,
    printer_held: Option<(bool, usize)>,
    control: Option<Job>,
    debugger: execution::Debugger,
    paused: bool,
    pub breakpoints: execution::Breakpoints,
}
impl Default for HpHardware {
    fn default() -> Self {
        Self {
            cpu: Nut::boot(),
            queue: VecDeque::new(),
            held: 0,
            cooldown: 0,
            printer_held: None,
            control: None,
            debugger: Default::default(),
            paused: false,
            breakpoints: Default::default(),
        }
    }
}
impl HpHardware {
    pub fn breakpoint_cursor(&self) -> Option<(u8, usize)> {
        self.debugger.suspended
    }
    pub fn program_running(&self) -> bool {
        self.debugger.suspended.is_none() && self.firmware_running()
    }
    fn firmware_running(&self) -> bool {
        self.cpu.s[13] != 0 || self.cpu.ram[14][0] & 2 != 0
    }
    fn control_mode(&self) -> bool {
        self.cpu.display_enable && self.cpu.ann & 0x83 == 0 && self.cpu.ram[14][2] & 2 == 0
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
            && self.held == 0
            && self.cooldown == 0
            && self.printer_held.is_none();
        let mut status = execution::status(
            self.program_running(),
            self.control_mode() && free && self.cpu.idle(),
            self.cpu.display_enable && free,
            self.control,
            self.paused,
        );
        if self.control.is_none() && !self.program_running() {
            if !self.cpu.display_enable {
                status.label = "Desligada";
            } else if self.cpu.ann & 2 != 0 {
                status.label = "PRGM · edição pelas teclas";
            } else if !self.control_mode() {
                status.label = "Saia de ALPHA ou conclua o argumento";
            }
        }
        if self.paused && self.breakpoints.hit.is_some() {
            status.label = "Ponto de parada";
        }
        status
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
                "Espere a operação terminar e saia de PRGM, ALPHA ou da entrada de argumentos"
                    .into(),
            );
        }
        if matches!(command, Command::Run | Command::Step | Command::Stop) {
            self.breakpoints.hit = None;
        }
        let phase = match command {
            Command::Run => {
                self.queue.push_back(KEYS[38]);
                self.paused = false;
                Phase::Drain
            }
            Command::Step => {
                self.queue.push_back(KEYS[18]);
                Phase::Drain
            }
            Command::Pause => Phase::Interrupt { sent: false },
            Command::Stop => {
                self.paused = false;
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

        let Some(location) = self.cpu.program_dispatch() else {
            return false;
        };
        // A listagem agrupa dígitos de uma entrada e bytes de argumentos.
        let list = if location.0 == 1 {
            crate::program_listing::hp_rom(&self.cpu, (location.1 / 4096) as u8)
        } else {
            crate::program_listing::hp(&self.cpu)
        };
        if !list.lines.iter().any(|l| l.address == location.1) {
            return false;
        }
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
        let free = self.queue.is_empty() && self.held == 0 && self.cooldown == 0;
        match job.phase {
            Phase::Interrupt { sent: false } => {
                if !self.program_running() {
                    job.phase = if job.command == Command::Stop {
                        Phase::Reset
                    } else {
                        Phase::Drain
                    };
                } else if free {
                    self.cpu.press(KEYS[38]);
                    self.held = 400;
                    job.phase = Phase::Interrupt { sent: true };
                }
            }
            Phase::Interrupt { sent: true } => {
                if free && !self.program_running() && self.cpu.idle() {
                    job.phase = if job.command == Command::Stop {
                        Phase::Reset
                    } else {
                        Phase::Drain
                    };
                }
            }
            Phase::Reset => {
                if free && self.cpu.idle() {
                    if self.alpha() {
                        self.queue.push_back(KEYS[3]);
                    }
                    self.queue
                        .extend([KEYS[14], KEYS[17], KEYS[37], KEYS[36], KEYS[36], KEYS[36]]);
                    job.phase = Phase::Drain;
                }
            }
            Phase::Drain => {
                if free
                    && (job.command == Command::Run || !self.program_running() && self.cpu.idle())
                {
                    self.paused = job.command == Command::Pause;
                    self.control = None;
                    return;
                }
            }
        }
        self.control = Some(job);
    }
    pub fn module_ready(&self) -> bool {
        self.control.is_none()
            && self.debugger.suspended.is_none()
            && !self.firmware_running()
            && self.queue.is_empty()
            && self.held == 0
            && self.cooldown == 0
            && self.printer_held.is_none()
            && self.cpu.idle()
    }
    pub fn select_modules(&mut self, selection: crate::modules::HpModules) -> Result<(), String> {
        if !self.module_ready() {
            return Err(
                "Pare o programa e conclua a entrada pelas teclas antes de trocar módulos".into(),
            );
        }
        self.cpu.install_modules(selection);
        self.breakpoints.clear();
        // Ciclo ON/OFF original: atualiza o catálogo, mantendo o estado ligado/desligado.
        self.cpu.tap(KEYS[0]);
        self.cpu.tap(KEYS[0]);
        Ok(())
    }
    pub fn program_file_ready(&self) -> bool {
        self.queue.is_empty()
            && self.control.is_none()
            && !self.program_running()
            && self.held == 0
            && self.printer_held.is_none()
            && self.cpu.program_file_ready()
    }
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let mut cpu: Nut = serde_json::from_slice(bytes).ok()?;
        if !cpu.attach_rom() {
            return None;
        }
        Some(Self {
            cpu,
            queue: VecDeque::new(),
            held: 0,
            cooldown: 0,
            printer_held: None,
            control: None,
            debugger: Default::default(),
            paused: false,
            breakpoints: Default::default(),
        })
    }
    pub fn alpha(&self) -> bool {
        self.cpu.ann & 1 != 0
    }
    pub fn key_index(&mut self, index: usize) {
        if self.debugger.suspended.is_some() {
            if index == 0 {
                self.debugger.cancel();
                self.breakpoints.hit = None;
            } else {
                let command = match index {
                    38 => Some(Command::Run),
                    18 => Some(Command::Step),
                    _ => None,
                };
                if let Some(command) = command {
                    let _ = self.execution_command(command);
                }
                return;
            }
        }
        if self.control.is_some() {
            if index != 0 {
                return;
            }
            self.cpu.release();
            self.held = 0;
            self.cooldown = 0;
            self.queue.clear();
            self.control = None;
        }
        if self.cpu.ann & 2 != 0 || index == 2 {
            self.breakpoints.clear();
        }
        self.paused = false;
        if let Some(key) = KEYS.get(index) {
            self.queue.push_back(*key);
        }
    }
    pub fn print_button(&mut self, advance: bool) {
        if self.cpu.printer.connected {
            self.cpu.printer.button(advance, true);
            self.cpu.awake = true;
            self.printer_held = Some((advance, 670));
        }
    }
    pub fn tick(&mut self, ms: u32) {
        for _ in 0..(ms as usize * 67 / 10).max(1) {
            if self.service_breakpoints() {
                return;
            }
            self.service_control();
            if self.held == 0 && self.cooldown == 0 {
                if let Some(key) = self.queue.pop_front() {
                    self.cpu.press(key);
                    self.held = 400;
                }
            }
            self.cpu.cycle();
            if let Some((advance, left)) = self.printer_held {
                if left <= 1 {
                    self.cpu.printer.button(advance, false);
                    self.printer_held = None;
                } else {
                    self.printer_held = Some((advance, left - 1));
                }
            }
            if self.held > 0 {
                self.held -= 1;
                if self.held == 0 {
                    if matches!(
                        self.control,
                        Some(Job {
                            phase: Phase::Interrupt { sent: true },
                            ..
                        })
                    ) && self.program_running()
                    {
                        self.held = 1;
                        continue;
                    }
                    self.cpu.release();
                    self.cooldown = 800;
                }
            } else {
                self.cooldown = self.cooldown.saturating_sub(1);
            }
        }
        if !self.firmware_running() && self.cpu.idle() {
            self.debugger.stepping = false;
        }
        self.cpu.update_display();
    }
}
