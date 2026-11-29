//! Teclado, prefixos e programa da HP-41CV. Não usa o editor de texto antigo.
use hp41_core::{
    format_hpnum,
    ops::{self, FlagTestKind, Op, StoArithKind, TestKind},
    CalcState,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
enum Pending {
    Number {
        command: String,
        text: String,
        count: usize,
        indirect: bool,
    },
    Name {
        command: String,
        text: String,
        alpha: bool,
    },
    Assign(String),
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Hp41 {
    pub state: CalcState,
    pub powered: bool,
    pub shifted: bool,
    pub error: String,
    pending: Option<Pending>,
    cursor: usize,
    assignments: BTreeMap<String, String>,
    alpha_line: Option<String>,
    #[serde(skip)]
    pub running: bool,
    #[serde(skip)]
    pause_ms: u64,
    #[serde(skip)]
    catalog: Option<usize>,
    #[serde(skip)]
    catalog_kind: u8,
    #[serde(skip)]
    catalog_running: bool,
    #[serde(skip)]
    catalog_ms: u32,
}
impl Default for Hp41 {
    fn default() -> Self {
        let mut state = CalcState::new();
        state.regs.resize(273, Default::default());
        Self {
            state,
            powered: true,
            shifted: false,
            error: String::new(),
            pending: None,
            cursor: 0,
            assignments: BTreeMap::new(),
            alpha_line: None,
            running: false,
            pause_ms: 0,
            catalog: None,
            catalog_kind: 3,
            catalog_running: false,
            catalog_ms: 0,
        }
    }
}

impl Hp41 {
    pub fn alpha(&self) -> bool {
        self.state.alpha_mode || matches!(self.pending, Some(Pending::Name { alpha: true, .. }))
    }
    pub fn display(&self) -> String {
        if !self.error.is_empty() {
            return self.error.clone();
        }
        if let Some(p) = &self.pending {
            return match p {
                Pending::Number {
                    command,
                    text,
                    indirect,
                    ..
                } => format!("{command} {}{text}_", if *indirect { "IND " } else { "" }),
                Pending::Name {
                    command,
                    text,
                    alpha,
                } => format!("{command} {}{text}_", if *alpha { "\"" } else { "" }),
                Pending::Assign(name) => format!("ASN {name}"),
            };
        }
        if let Some(i) = self.catalog {
            let items = self.catalog_items();
            return items.get(i).cloned().unwrap_or_default();
        }
        if let Some(text) = &self.alpha_line {
            return format!("{:03} \"{text}_", self.cursor + 1);
        }
        if self.state.prgm_mode {
            if !self.state.entry_buf.is_empty() {
                return format!("{:03} {}", self.cursor + 1, self.state.entry_buf);
            }
            if self.cursor == 0 {
                return format!("00 REG {}", self.available_registers());
            }
            return format!(
                "{:03} {}",
                self.cursor,
                self.state
                    .program
                    .get(self.cursor - 1)
                    .map(instruction_name)
                    .unwrap_or_default()
            );
        }
        if let Some(y) = &self.state.pending_yield {
            if !y.text.is_empty() {
                return y.text.clone();
            }
        }
        if let Some(text) = &self.state.display_override {
            return text.clone();
        }
        if self.state.alpha_mode {
            return self.state.alpha_reg.chars().take(12).collect();
        }
        if !self.state.entry_buf.is_empty() {
            return self.state.entry_buf.clone();
        }
        format_hpnum(&self.state.stack.x, &self.state.display_mode)
    }
    pub fn available_registers(&self) -> usize {
        319usize.saturating_sub(self.state.regs.len() + self.program_bytes().div_ceil(7))
    }
    fn catalog_items(&self) -> Vec<String> {
        if self.catalog_kind == 1 {
            let mut items: Vec<String> = self
                .state
                .program
                .iter()
                .filter_map(|op| {
                    if let Op::Lbl(name) = op {
                        if !name.chars().all(|c| c.is_ascii_digit()) {
                            Some(name.clone())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();
            items.push(format!(".END. REG {}", self.available_registers()));
            items
        } else {
            FUNCTIONS.iter().map(|s| s.to_string()).collect()
        }
    }
    pub fn program_bytes(&self) -> usize {
        self.state
            .program
            .iter()
            .map(|op| match op {
                Op::PushNum(n) => n.to_string().len(),
                Op::DesktopText(text, _) => text.len() + 1,
                Op::DesktopBase(name, n) => match name.as_str() {
                    "END" => 3,
                    "STO" | "RCL" => {
                        if *n <= 15 {
                            1
                        } else {
                            2
                        }
                    }
                    "STOIND" | "RCLIND" | "SIGMAREG" | "X<>" => 2,
                    _ => 1,
                },
                Op::Lbl(s) | Op::Xeq(s) | Op::Gto(s) => {
                    if s.len() == 2 && s.chars().all(|c| c.is_ascii_digit()) {
                        2
                    } else {
                        s.len() + 2
                    }
                }
                Op::StoReg(_)
                | Op::RclReg(_)
                | Op::Isg(_)
                | Op::Dse(_)
                | Op::SfFlag(_)
                | Op::CfFlag(_) => 2,
                _ => 1,
            })
            .sum()
    }
    fn flush(&mut self) -> Result<(), String> {
        if self.state.entry_buf.is_empty() {
            return Ok(());
        }
        if self.state.prgm_mode {
            let previous = self.state.program.len();
            ops::flush_entry_buf(&mut self.state).map_err(|e| e.to_string())?;
            let added: Vec<_> = self.state.program.drain(previous..).collect();
            for op in added {
                self.insert(op)?;
            }
        } else {
            ops::flush_entry_buf(&mut self.state).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    fn insert(&mut self, op: Op) -> Result<(), String> {
        self.cursor = self.cursor.min(self.state.program.len());
        self.state.program.insert(self.cursor, op);
        self.cursor += 1;
        if self.program_bytes().div_ceil(7) + self.state.regs.len() > 319 {
            self.cursor -= 1;
            self.state.program.remove(self.cursor);
            return Err("NO ROOM".into());
        }
        Ok(())
    }
    fn perform(&mut self, op: Op) -> Result<(), String> {
        self.flush()?;
        if self.state.prgm_mode {
            return self.insert(op);
        }
        if let Op::Xeq(label) = &op {
            return self.start_label(label.clone());
        }
        if let Op::Gto(label) = &op {
            return self.goto(label);
        }
        let snapshot = self.state.clone();
        if let Err(e) = ops::dispatch(&mut self.state, op) {
            self.state = snapshot;
            return Err(e.to_string());
        }
        Ok(())
    }
    fn goto(&mut self, label: &str) -> Result<(), String> {
        if label == ".." {
            self.cursor = self.state.program.len();
            self.state.pc = self.cursor;
            return Ok(());
        }
        if let Some(step) = label.strip_prefix('.') {
            let n: usize = step.parse().map_err(|_| "NONEXISTENT")?;
            if n > self.state.program.len() {
                return Err("NONEXISTENT".into());
            }
            self.cursor = n;
            self.state.pc = n;
            return Ok(());
        }
        let pos = ops::program::find_label(&self.state.program, self.state.pc, label)
            .map_err(|_| "NONEXISTENT")?;
        self.cursor = pos + 1;
        self.state.pc = pos + 1;
        Ok(())
    }
    fn start_label(&mut self, label: String) -> Result<(), String> {
        if let Some(op) = named(&label) {
            return self.perform(op);
        }
        if parameter_count(&label).is_some()
            || ["GTO", "LBL", "ASN", "CLP", "XEQ"].contains(&label.as_str())
        {
            self.prompt(&label);
            return Ok(());
        }
        self.goto(&label)?;
        self.state.call_stack.clear();
        self.state.prgm_mode = false;
        self.state.pending_yield = None;
        self.running = true;
        Ok(())
    }
    fn prompt(&mut self, name: &str) {
        let name = match name {
            "ST+" => "STO+",
            "ST-" => "STO-",
            "ST*" | "ST×" => "STO*",
            "ST/" | "ST÷" => "STO/",
            name => name,
        };
        self.pending = Some(if let Some(n) = parameter_count(name) {
            Pending::Number {
                command: name.into(),
                text: String::new(),
                count: n,
                indirect: false,
            }
        } else {
            Pending::Name {
                command: name.into(),
                text: String::new(),
                alpha: false,
            }
        });
    }
    fn accept_name(&mut self, command: &str, text: String) -> Result<(), String> {
        match command {
            "XEQ" => {
                if parameter_count(&text).is_some()
                    || ["GTO", "LBL", "ASN", "CLP", "XEQ"].contains(&text.as_str())
                {
                    self.prompt(&text);
                    Ok(())
                } else if let Some(op) = named(&text) {
                    self.perform(op)
                } else {
                    self.perform(Op::Xeq(text))
                }
            }
            "GTO" => {
                if self.state.prgm_mode && !text.starts_with('.') {
                    self.perform(Op::Gto(text))
                } else {
                    self.flush()?;
                    self.goto(&text)
                }
            }
            "LBL" => self.perform(Op::Lbl(text)),
            "CLP" => {
                self.flush()?;
                let at = ops::program::find_label(&self.state.program, self.state.pc, &text)
                    .map_err(|_| "NONEXISTENT")?;
                let end_marker = |op: &Op| matches!(op,Op::DesktopBase(name,_) if name=="END");
                let start = self.state.program[..at]
                    .iter()
                    .rposition(end_marker)
                    .map(|n| n + 1)
                    .unwrap_or(0);
                let end = self.state.program[at..]
                    .iter()
                    .position(end_marker)
                    .map(|n| at + n + 1)
                    .unwrap_or(self.state.program.len());
                self.state.program.drain(start..end);
                self.state.pc = start;
                self.cursor = 0;
                Ok(())
            }
            "ASN" => {
                self.pending = Some(Pending::Assign(text));
                Ok(())
            }
            _ => Err("NONEXISTENT".into()),
        }
    }
    pub fn key(&mut self, key: &str) {
        if key == "SHIFT" {
            if let Some(Pending::Number {
                indirect, count, ..
            }) = &mut self.pending
            {
                *indirect = true;
                *count = 2;
                return;
            }
            if let Some(Pending::Name { command, .. }) = &self.pending {
                if command == "GTO" || command == "XEQ" {
                    let command = format!("{command}IND");
                    self.pending = Some(Pending::Number {
                        command,
                        text: String::new(),
                        count: 2,
                        indirect: false,
                    });
                    return;
                }
            }
        }
        let mapped = if self.shifted && key != "SHIFT" {
            crate::skin::load()[0]
                .keys
                .iter()
                .find(|k| k.action == key)
                .map(|k| k.action(true, self.alpha()))
                .unwrap_or_else(|| key.into())
        } else {
            key.into()
        };
        if key != "SHIFT" {
            self.shifted = false;
        }
        if let Err(e) = self.press(&mapped) {
            self.error = hardware_error(&e);
            self.running = false;
            self.state.is_running = false;
        }
        if self
            .state
            .event_buffer
            .last()
            .is_some_and(|s| s == "power:off")
        {
            self.state.event_buffer.pop();
            self.powered = false;
        }
    }
    fn press(&mut self, key: &str) -> Result<(), String> {
        if key == "POWER" {
            self.powered = !self.powered;
            self.running = false;
            return Ok(());
        }
        if !self.powered {
            return Ok(());
        }
        if key == "ESC" {
            self.pending = None;
            self.shifted = false;
            self.error.clear();
            self.running = false;
            return Ok(());
        }
        if !self.error.is_empty() {
            self.error.clear();
            if key == "BACK" || key == "CLX" {
                return Ok(());
            }
        }
        if key == "SHIFT" {
            self.shifted = !self.shifted;
            return Ok(());
        }
        if let Some(pending) = self.pending.take() {
            match pending {
                Pending::Assign(name) => {
                    self.assignments.insert(key.into(), name);
                    return Ok(());
                }
                Pending::Name {
                    command,
                    mut text,
                    mut alpha,
                } => {
                    if key == "ALPHA" {
                        if alpha {
                            return self.accept_name(&command, text);
                        }
                        alpha = true;
                    } else if key == "BACK" {
                        if text.is_empty() {
                            return Ok(());
                        }
                        text.pop();
                    } else if key == "ENTER" {
                        return self.accept_name(&command, text);
                    } else if alpha {
                        let ch = key.strip_prefix("ALPHA:").unwrap_or(key);
                        if ch.chars().count() == 1 && text.len() < 7 {
                            text.push_str(ch);
                        }
                    } else if key == "." && command == "GTO" {
                        text.push('.');
                        if text == ".." {
                            return self.accept_name(&command, text);
                        }
                    } else if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
                        text.push_str(key);
                        let need = if text.starts_with('.') { 4 } else { 2 };
                        if text.len() >= need {
                            return self.accept_name(&command, text);
                        }
                    }
                    self.pending = Some(Pending::Name {
                        command,
                        text,
                        alpha,
                    });
                    return Ok(());
                }
                Pending::Number {
                    mut command,
                    mut text,
                    count,
                    mut indirect,
                } => {
                    if key == "BACK" {
                        if text.is_empty() {
                            return Ok(());
                        }
                        text.pop();
                    } else if key == "SHIFT" || key == "IND" {
                        indirect = true;
                    } else if command == "STO" && ["+", "-", "*", "/"].contains(&key) {
                        command.push_str(key);
                    } else if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
                        text.push_str(key);
                        if text.len() == count {
                            return self.parameter(&command, &text, indirect);
                        }
                    }
                    self.pending = Some(Pending::Number {
                        command,
                        text,
                        count,
                        indirect,
                    });
                    return Ok(());
                }
            }
        }
        if self.running {
            self.running = false;
            self.state.is_running = false;
            return Ok(());
        }
        if key == "RECORD" {
            if let Some(text) = self.alpha_line.take() {
                if !text.is_empty() {
                    self.insert(Op::DesktopText(text, false))?;
                }
                self.state.alpha_mode = false;
            }
            self.flush()?;
            self.state.prgm_mode = !self.state.prgm_mode;
            self.catalog = None;
            return Ok(());
        }
        if key == "ALPHA" {
            if self.state.prgm_mode {
                if let Some(text) = self.alpha_line.take() {
                    if !text.is_empty() {
                        self.insert(Op::DesktopText(text, false))?;
                    }
                } else {
                    self.alpha_line = Some(String::new());
                }
            }
            self.state.alpha_mode = !self.state.alpha_mode;
            return Ok(());
        }
        if key == "USER" {
            self.state.user_mode = !self.state.user_mode;
            return Ok(());
        }
        if let Some(c) = key.strip_prefix("ALPHA:") {
            if let Some(text) = &mut self.alpha_line {
                if text.chars().count() < 24 {
                    text.push_str(c);
                }
                return Ok(());
            }
            if self.state.prgm_mode {
                self.perform(Op::AlphaAppend(c.chars().next().unwrap_or(' ')))?;
            } else {
                ops::dispatch(
                    &mut self.state,
                    Op::AlphaAppend(c.chars().next().unwrap_or(' ')),
                )
                .map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        if key == "BACK" {
            if let Some(text) = &mut self.alpha_line {
                text.pop();
                return Ok(());
            }
            if self.state.alpha_mode {
                if self.state.prgm_mode {
                    if self.cursor > 0 {
                        self.cursor -= 1;
                        self.state.program.remove(self.cursor);
                    }
                } else {
                    self.state.alpha_reg.pop();
                }
            } else if !self.state.entry_buf.is_empty() {
                self.state.entry_buf.pop();
            } else if self.state.prgm_mode {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.state.program.remove(self.cursor);
                }
            } else {
                self.perform(Op::Clx)?;
            }
            return Ok(());
        }
        if key == "SST" || key == "BST" {
            self.flush()?;
            let catalog_len = self.catalog_items().len();
            if let Some(i) = &mut self.catalog {
                self.catalog_running = false;
                *i = if key == "SST" {
                    (*i + 1) % catalog_len
                } else {
                    (*i + catalog_len - 1) % catalog_len
                };
                return Ok(());
            }
            if self.state.prgm_mode {
                self.cursor = if key == "SST" {
                    (self.cursor + 1).min(self.state.program.len())
                } else {
                    self.cursor.saturating_sub(1)
                };
                self.state.pc = self.cursor;
            } else if key == "BST" {
                self.state.pc = self.state.pc.saturating_sub(1);
            } else {
                self.state.prgm_mode = false;
                ops::program::run_slice(&mut self.state, 1).map_err(|e| e.to_string())?;
                self.state.is_running = false;
            }
            return Ok(());
        }
        if key == "RUN" {
            if self.catalog.is_some() {
                self.catalog_running = !self.catalog_running;
                return Ok(());
            }
            self.flush()?;
            if self.state.prgm_mode {
                return self.insert(Op::Stop);
            }
            self.catalog = None;
            if self.state.pc >= self.state.program.len() {
                self.state.pc = 0;
            }
            self.state.prgm_mode = false;
            self.state.pending_yield = None;
            self.running = true;
            return Ok(());
        }
        if ["XEQ", "GTO", "LBL", "ASN", "CLP"].contains(&key) {
            self.flush()?;
            self.prompt(key);
            return Ok(());
        }
        if parameter_count(key).is_some() {
            self.flush()?;
            self.prompt(key);
            return Ok(());
        }
        if self.state.user_mode {
            if let Some(name) = self.assignments.get(key).cloned() {
                return self.start_label(name);
            }
        }
        self.catalog = None;
        if key.len() == 1 && (key.as_bytes()[0].is_ascii_digit() || key == ".") {
            return crate::engine::hp_key(&mut self.state, key);
        }
        if key == "EE" || key == "+/-" && !self.state.entry_buf.is_empty() {
            return crate::engine::hp_key(&mut self.state, key);
        }
        let op = named(key).ok_or("NONEXISTENT")?;
        self.perform(op)
    }
    fn parameter(&mut self, command: &str, text: &str, indirect: bool) -> Result<(), String> {
        let mut n: u16 = text.parse().map_err(|_| "DATA ERROR")?;
        if command == "GTOIND" || command == "XEQIND" {
            let op = if command == "GTOIND" {
                Op::GtoInd(n as u8)
            } else {
                Op::XeqInd(n as u8)
            };
            if self.state.prgm_mode {
                return self.perform(op);
            }
            let value = self
                .state
                .regs
                .get(n as usize)
                .ok_or("NONEXISTENT")?
                .as_numeric()
                .map_err(|_| "ALPHA DATA")?
                .to_f64()
                .ok_or("DATA ERROR")?;
            let label = format!("{:02}", value.trunc() as i32);
            if command == "GTOIND" {
                return self.goto(&label);
            }
            return self.start_label(label);
        }
        if indirect {
            let name = if command == "ΣREG" {
                "SIGMAREG"
            } else {
                command
            };
            return self.perform(Op::DesktopBase(format!("{name}IND"), n));
        }
        if indirect {
            let v = self
                .state
                .regs
                .get(n as usize)
                .ok_or("NONEXISTENT")?
                .as_numeric()
                .map_err(|e| e.to_string())?;
            n = v
                .to_string()
                .parse::<f64>()
                .map_err(|_| "DATA ERROR")?
                .trunc() as u16;
        }
        if command == "SIZE" {
            if n as usize + self.program_bytes().div_ceil(7) > 319 {
                return Err("NO ROOM".into());
            }
            return ops::dispatch(&mut self.state, Op::Size(n)).map_err(|e| e.to_string());
        }
        if command == "CATALOG" {
            self.catalog_kind = n as u8;
            self.catalog = if n == 2 { None } else { Some(0) };
            self.catalog_running = true;
            self.catalog_ms = 0;
            return Ok(());
        }
        if command == "X<>" {
            return self.perform(Op::DesktopBase("X<>".into(), n));
        }
        if command == "DEL" {
            let start = self.cursor.saturating_sub(1).min(self.state.program.len());
            let end = (start + n as usize).min(self.state.program.len());
            self.state.program.drain(start..end);
            self.cursor = start;
            self.state.pc = start;
            return Ok(());
        }
        if command == "SIGMAREG" || command == "ΣREG" {
            return self.perform(Op::DesktopBase("SIGMAREG".into(), n));
        }
        if command == "STO" || command == "RCL" {
            return self.perform(Op::DesktopBase(
                format!("{command}{}", if indirect { "IND" } else { "" }),
                if indirect {
                    text.parse().map_err(|_| "DATA ERROR")?
                } else {
                    n
                },
            ));
        }
        if [
            "ASTO", "ARCL", "VIEW", "X<>", "STO+", "STO-", "STO*", "STO/",
        ]
        .contains(&command)
        {
            return self.perform(Op::DesktopBase(command.into(), n));
        }
        let r = u8::try_from(n).map_err(|_| "NONEXISTENT")?;
        let op = match command {
            "STO" => {
                if indirect {
                    Op::StoInd(text.parse().map_err(|_| "DATA ERROR")?)
                } else {
                    Op::StoReg(r)
                }
            }
            "RCL" => {
                if indirect {
                    Op::RclInd(text.parse().map_err(|_| "DATA ERROR")?)
                } else {
                    Op::RclReg(r)
                }
            }
            "STO+" | "STO-" | "STO*" | "STO/" => Op::StoArith {
                reg: r,
                kind: match command {
                    "STO+" => StoArithKind::Add,
                    "STO-" => StoArithKind::Sub,
                    "STO*" => StoArithKind::Mul,
                    _ => StoArithKind::Div,
                },
            },
            "ISG" => Op::Isg(r),
            "DSE" => Op::Dse(r),
            "FIX" => Op::FmtFix(r),
            "SCI" => Op::FmtSci(r),
            "ENG" => Op::FmtEng(r),
            "SF" => Op::SfFlag(r),
            "CF" => Op::CfFlag(r),
            "FS?" | "FC?" | "FS?C" | "FC?C" => Op::FlagTest {
                kind: match command {
                    "FS?" => FlagTestKind::IsSet,
                    "FC?" => FlagTestKind::IsClear,
                    "FS?C" => FlagTestKind::IsSetThenClear,
                    _ => FlagTestKind::IsClearThenClear,
                },
                flag: r,
            },
            "VIEW" => Op::View(r),
            "TONE" => Op::Tone(r),
            "ARCL" => Op::Arcl(r),
            "ASTO" => Op::Asto(r),
            "DEL" => Op::Del(r),
            _ => return Err("NONEXISTENT".into()),
        };
        self.perform(op)
    }
    pub fn tick(&mut self, ms: u32) {
        if self.catalog_running && self.catalog.is_some() {
            self.catalog_ms += ms;
            if self.catalog_ms >= 500 {
                self.catalog_ms = 0;
                let i = self.catalog.unwrap() + 1;
                if i >= self.catalog_items().len() {
                    self.catalog = None;
                    self.catalog_running = false;
                } else {
                    self.catalog = Some(i);
                }
            }
        }
        if !self.running {
            return;
        }
        if self.pause_ms > 0 {
            self.pause_ms = self.pause_ms.saturating_sub(ms as u64);
            if self.pause_ms > 0 {
                return;
            }
            self.state.pending_yield = None;
        }
        match ops::program::run_slice(&mut self.state, 50) {
            Err(e) => {
                self.error = hardware_error(&e.to_string());
                self.running = false;
            }
            Ok(true) => {
                if let Some(y) = &self.state.pending_yield {
                    self.pause_ms = y.resume_ms;
                    if self.pause_ms == 0 {
                        self.running = false;
                    }
                } else {
                    self.running = false;
                    self.cursor = self.state.pc;
                }
            }
            Ok(false) => {}
        }
    }
}

fn parameter_count(name: &str) -> Option<usize> {
    match name {
        "SIZE" | "DEL" => Some(3),
        "FIX" | "SCI" | "ENG" | "CATALOG" | "TONE" => Some(1),
        "STO" | "RCL" | "ISG" | "DSE" | "SF" | "CF" | "FS?" | "FC?" | "FS?C" | "FC?C" | "VIEW"
        | "ASTO" | "ARCL" | "ΣREG" | "SIGMAREG" | "X<>" | "ST+" | "ST-" | "ST*" | "ST/" | "ST×"
        | "ST÷" | "STO+" | "STO-" | "STO*" | "STO/" => Some(2),
        _ => None,
    }
}

pub const FUNCTIONS: &[&str] = &[
    "ABS", "ACOS", "ADV", "AOFF", "AON", "ARCL", "ASHF", "ASIN", "ASN", "ASTO", "ATAN", "AVIEW",
    "BEEP", "CATALOG", "CF", "CHS", "CLA", "CLD", "CLP", "CLRG", "CLST", "CLX", "CLΣ", "COS",
    "D-R", "DEC", "DEG", "DEL", "DSE", "E^X", "E^X-1", "END", "ENG", "ENTER", "FACT", "FC?",
    "FC?C", "FIX", "FRC", "FS?", "FS?C", "GTO", "HMS", "HMS+", "HMS-", "HR", "INT", "ISG", "LASTX",
    "LBL", "LN", "LN1+X", "LOG", "MEAN", "MOD", "OCT", "OFF", "P-R", "PACK", "PSE", "R-D", "R-P",
    "RCL", "RDN", "RND", "RTN", "SCI", "SDEV", "SF", "SIGN", "SIN", "SIZE", "SQRT", "STO", "TAN",
    "TONE", "VIEW", "X=0?", "X≠0?", "X<0?", "X>0?", "X≤0?", "X=Y?", "X≠Y?", "X<Y?", "X>Y?", "X≤Y?",
    "X<>Y", "X↑2", "Y↑X", "Σ+", "Σ-", "ΣREG", "%", "%CH", "1/X", "10^X", "ST+", "ST-", "ST*",
    "ST/", "X<>", "XEQ", "RUP", "ON", "STOP",
];
pub fn named(name: &str) -> Option<Op> {
    Some(match name {
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "/" => Op::Div,
        "ENTER" => Op::Enter,
        "CLX" => Op::Clx,
        "CHS" | "+/-" => Op::Chs,
        "RDN" | "R↓" => Op::Rdn,
        "RUP" => Op::Rup,
        "X<>Y" => Op::XySwap,
        "LASTX" => Op::Lastx,
        "PI" | "π" => Op::Pi,
        "ABS" => Op::Abs,
        "SIGN" => Op::Sign,
        "FACT" => Op::Fact,
        "FRC" => Op::Frc,
        "INT" => Op::Int,
        "RND" => Op::Rnd,
        "MOD" => Op::Mod,
        "1/X" => Op::Recip,
        "SQRT" => Op::Sqrt,
        "SQR" | "X↑2" | "X^2" => Op::Sq,
        "^" | "Y↑X" | "Y^X" => Op::YPow,
        "%CH" => Op::PctChange,
        "%" | "PERCENT" => Op::DesktopBase("%".into(), 0),
        "ASHF" | "ADV" | "OFF" | "D-R" | "R-D" | "DEC" | "OCT" | "E^X-1" | "LN1+X" => {
            Op::DesktopBase(name.into(), 0)
        }
        "LN" => Op::Ln,
        "LOG" => Op::Log,
        "EXP" | "E^X" => Op::Exp,
        "10^X" => Op::TenPow,
        "SIN" => Op::Sin,
        "COS" => Op::Cos,
        "TAN" => Op::Tan,
        "ASIN" => Op::Asin,
        "ACOS" => Op::Acos,
        "ATAN" => Op::Atan,
        "DEG" => Op::SetDeg,
        "RAD" => Op::SetRad,
        "GRAD" => Op::SetGrad,
        "P-R" | "P->R" => Op::PolarToRect,
        "R-P" | "R->P" => Op::RectToPolar,
        "CLREG" | "CLRG" => Op::Clreg,
        "CLST" => Op::Clst,
        "CLA" => Op::Cla,
        "CLD" => Op::Cld,
        "AON" => Op::Aon,
        "AOFF" => Op::Aoff,
        "AVIEW" => Op::AView,
        "PROMPT" => Op::Prompt,
        "SIGMA+" | "Σ+" => Op::DesktopBase("SIGMA+".into(), 0),
        "SIGMA-" | "Σ-" => Op::DesktopBase("SIGMA-".into(), 0),
        "CLSIGMA" | "CLΣ" => Op::DesktopBase("CLSIGMA".into(), 0),
        "MEAN" | "SDEV" | "LR" | "YHAT" | "CORR" => Op::DesktopBase(name.into(), 0),
        "HMS" => Op::HToHms,
        "HR" => Op::HmsToH,
        "HMS+" => Op::HmsAdd,
        "HMS-" => Op::HmsSub,
        "BEEP" => Op::Beep,
        "PSE" => Op::Pse,
        "STOP" => Op::Stop,
        "RTN" => Op::Rtn,
        "PACK" => Op::Pack,
        "END" => Op::DesktopBase("END".into(), 0),
        "ON" => Op::Null,
        "PRX" => Op::PRX,
        "PRA" => Op::PRA,
        "PRSTK" => Op::PRSTK,
        "X=Y?" => Op::Test(TestKind::XEqY),
        "X<=Y?" | "X≤Y?" => Op::Test(TestKind::XLeY),
        "X>Y?" => Op::Test(TestKind::XGtY),
        "X<Y?" => Op::Test(TestKind::XLtY),
        "X≠Y?" => Op::Test(TestKind::XNeY),
        "X=0?" => Op::Test(TestKind::XEqZero),
        "X≠0?" => Op::Test(TestKind::XNeZero),
        "X<0?" => Op::Test(TestKind::XLtZero),
        "X>0?" => Op::Test(TestKind::XGtZero),
        "X≤0?" => Op::Test(TestKind::XLeZero),
        _ => return None,
    })
}
pub fn instruction_name(op: &Op) -> String {
    match op {
        Op::PushNum(n) => n.to_string(),
        Op::Lbl(n) => format!("LBL {n}"),
        Op::Gto(n) => format!("GTO {n}"),
        Op::Xeq(n) => format!("XEQ {n}"),
        Op::StoReg(n) => format!("STO {n:02}"),
        Op::RclReg(n) => format!("RCL {n:02}"),
        Op::FmtFix(n) => format!("FIX {n}"),
        Op::Rtn => "RTN".into(),
        Op::Stop => "R/S".into(),
        Op::DesktopText(text, _) => format!("\"{text}\""),
        Op::DesktopBase(name, arg) => {
            if ["STO", "RCL", "STOIND", "RCLIND", "SIGMAREG", "X<>"].contains(&name.as_str()) {
                format!("{name} {arg:02}")
            } else {
                name.clone()
            }
        }
        other => format!("{other:?}").to_uppercase(),
    }
}

fn hardware_error(message: &str) -> String {
    match message {
        "divide by zero" | "domain error" | "invalid input" => "DATA ERROR".into(),
        "overflow" | "out of range" => "OUT OF RANGE".into(),
        "invalid operation" => "NONEXISTENT".into(),
        other => other.to_uppercase(),
    }
}
