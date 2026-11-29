//! Processador Nut e controlador LCD Coconut, em Rust.
//! Tradução do modelo GPLv3 hp41-nut.js, baseado no Nonpareil de Eric Smith.
//! Procedência e referência preservada: vendor/hp41-nut/.
use serde::{Deserialize, Serialize};
type Reg = [u8; 14];
const TMAP: [i8; 16] = [3, 4, 5, 10, 8, 6, 11, -1, 2, 9, 7, 13, 1, 12, 0, -1];
pub const GLYPHS:&str="@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]?_ !\"#$%&'()*+?-?/0123456789?;<=>??abcde???????????????????????????abcdefghijklmnopqrstuvwxyz{?)??";
const CHAR_SEG: [u32; 128] = [
    443, 247, 911, 57, 783, 249, 241, 189, 246, 777, 30, 5232, 56, 3126, 6198, 63, 243, 4159, 4339,
    237, 769, 62, 9264, 12342, 15360, 3584, 9225, 57, 6144, 15, 9219, 8, 0, 768, 288, 974, 1005,
    15588, 15373, 256, 5120, 10240, 16320, 960, 5312, 192, 10432, 9216, 9279, 6, 219, 207, 230,
    2189, 253, 7, 255, 239, 16383, 8256, 9224, 200, 6152, 675, 240, 4188, 252, 216, 222, 88, 1,
    257, 8449, 12545, 12609, 12737, 8578, 9416, 10249, 9736, 12480, 12296, 13385, 704, 4832, 8400,
    1, 51, 8449, 12545, 12609, 12737, 8578, 9416, 14336, 9736, 257, 4188, 252, 216, 222, 88, 1664,
    4236, 244, 16, 12, 4336, 48, 708, 196, 220, 2160, 6240, 208, 4232, 4544, 28, 8208, 8208, 8896,
    4108, 8264, 5248, 13320, 10304, 10249, 240,
];

#[derive(Clone, Serialize, Deserialize)]
pub struct Nut {
    #[serde(default, skip_serializing_if = "crate::modules::HpModules::is_empty")]
    pub modules: crate::modules::HpModules,
    pub r: [Reg; 5],
    pub g: [u8; 2],
    pub p: usize,
    pub q: usize,
    pub qsel: bool,
    pub fo: u8,
    pub decimal: bool,
    pub carry: u8,
    pub prev_carry: u8,
    pub s: [u8; 14],
    pub pc: u16,
    pub stack: [u16; 4],
    cxisa: u16,
    first_word: u16,
    inst: u8,
    pub awake: bool,
    key_down: bool,
    kb_state: u8,
    kb_debounce: u8,
    key_buf: u8,
    ram_addr: usize,
    pf_addr: u8,
    pub ram: Vec<Reg>,
    pub lcd: [[u8; 12]; 3],
    pub ann: u16,
    pub display_enable: bool,
    display_count: u8,
    pub cycles: u64,
    pub segments: [u32; 12],
    #[serde(skip)]
    pub printer: crate::helios::Helios,
    #[serde(default)]
    selpf: u8,
    #[serde(skip)]
    rom: Vec<u16>,
}
impl Default for Nut {
    fn default() -> Self {
        Self::new()
    }
}
impl Nut {
    pub fn program_file_ready(&self) -> bool {
        !self.awake && !self.key_down && self.inst == 0 && self.display_enable
    }
    pub fn new() -> Self {
        Self {
            modules: Default::default(),
            r: [[0; 14]; 5],
            g: [0; 2],
            p: 0,
            q: 0,
            qsel: false,
            fo: 0,
            decimal: false,
            carry: 1,
            prev_carry: 0,
            s: [0; 14],
            pc: 0,
            stack: [0; 4],
            cxisa: 0,
            first_word: 0,
            inst: 0,
            awake: true,
            key_down: false,
            kb_state: 0,
            kb_debounce: 0,
            key_buf: 0,
            ram_addr: 0,
            pf_addr: 0,
            ram: vec![[0; 14]; 1024],
            lcd: [[0; 12]; 3],
            ann: 0,
            display_enable: false,
            display_count: 0,
            cycles: 0,
            segments: [0; 12],
            printer: crate::helios::Helios::default(),
            selpf: 0,
            rom: load_rom(),
        }
    }
    pub fn install_modules(&mut self, selection: crate::modules::HpModules) {
        self.rom[0x8000..0xd000].fill(0);
        for (page, words) in crate::modules::hp_images(selection) {
            let start = page as usize * 4096;
            self.rom[start..start + 4096].copy_from_slice(&words);
        }
        self.modules = selection;
    }
    pub fn rom_word(&self, address: usize) -> u16 {
        self.rom.get(address).copied().unwrap_or(0)
    }
    pub fn rom_pointer(&self) -> usize {
        let r = self.ram[12];
        r[0] as usize + 16 * r[1] as usize + 256 * r[2] as usize + 4096 * r[3] as usize
    }
    pub fn set_printer(&mut self, on: bool) {
        self.printer.connected = on;
        if on {
            let bytes = include_bytes!("../assets/roms/hp41cv/82143a.mod");
            let data = &bytes[729 + 36..729 + 36 + 5120];
            for (i, part) in data.chunks_exact(5).enumerate() {
                let packed =
                    u64::from_le_bytes([part[0], part[1], part[2], part[3], part[4], 0, 0, 0]);
                for j in 0..4 {
                    self.rom[0x6000 + i * 4 + j] = ((packed >> (j * 10)) & 1023) as u16;
                }
            }
        } else {
            self.rom[0x6000..0x7000].fill(0);
        }
    }
    pub fn attach_rom(&mut self) -> bool {
        if self.p >= 14
            || self.q >= 14
            || self.ram_addr >= 1024
            || self.ram.len() != 1024
            || self.inst > 4
            || self.kb_state > 4
            || self.selpf > 15
            || self.carry > 1
            || self.prev_carry > 1
            || self.first_word > 1023
            || self.g.iter().any(|n| *n > 15)
            || self.s.iter().any(|n| *n > 1)
            || self.lcd.iter().flatten().any(|n| *n > 15)
        {
            return false;
        }
        if self
            .r
            .iter()
            .chain(self.ram.iter())
            .flatten()
            .any(|n| *n > 15)
        {
            return false;
        }
        self.rom = load_rom();
        self.install_modules(self.modules);
        self.release();
        true
    }
    fn ram_exists(n: usize) -> bool {
        n < 16 || (0xc0..0x200).contains(&n)
    }
    fn pointer(&self) -> usize {
        if self.qsel {
            self.q
        } else {
            self.p
        }
    }
    fn set_pointer(&mut self, n: usize) {
        if self.qsel {
            self.q = n
        } else {
            self.p = n
        }
    }
    fn pop(&mut self) -> u16 {
        let value = self.stack[0];
        self.stack.rotate_left(1);
        self.stack[3] = 0;
        value
    }
    fn push(&mut self, value: u16) {
        self.stack.rotate_right(1);
        self.stack[0] = value;
    }
    fn get_s(&self, start: usize, n: usize) -> u8 {
        (0..n).fold(0, |v, i| v | ((self.s[start + i] != 0) as u8) << i)
    }
    fn set_s(&mut self, start: usize, n: usize, value: u8) {
        for i in 0..n {
            self.s[start + i] = (value >> i) & 1;
        }
    }
    fn c_address(&self) -> u16 {
        let c = &self.r[2];
        ((c[6] as u16) << 12) | ((c[5] as u16) << 8) | ((c[4] as u16) << 4) | c[3] as u16
    }
    fn c_from_word(&mut self, value: u16) {
        self.r[2][2] = (value >> 8) as u8;
        self.r[2][1] = ((value >> 4) & 15) as u8;
        self.r[2][0] = (value & 15) as u8;
    }
    fn digit(&mut self, sub: bool, x: u8, mut y: u8) -> u8 {
        let mut carry = self.carry ^ (sub as u8);
        if sub {
            y ^= 15;
        }
        let mut value = x as u16 + y as u16 + carry as u16;
        carry = (value > 15) as u8;
        if self.decimal {
            if sub {
                if carry == 0 {
                    value += 10;
                }
            } else {
                if value > 9 {
                    carry = 1;
                }
                if carry != 0 {
                    value += 6;
                }
            }
        }
        self.carry = carry ^ (sub as u8);
        (value & 15) as u8
    }
    fn arithmetic(&mut self, opcode: u16) {
        let pt = self.pointer();
        let (first, last) = match (opcode >> 2) & 7 {
            0 => (pt, pt),
            1 => (0, 2),
            2 => (0, pt),
            3 => (0, 13),
            4 => (self.p, if self.p > self.q { 13 } else { self.q }),
            5 => (2, 2),
            6 => (3, 12),
            _ => (13, 13),
        };
        let (a, b, c) = (self.r[0], self.r[1], self.r[2]);
        match opcode >> 5 {
            0..=2 => {
                let index = (opcode >> 5) as usize;
                for i in first..=last {
                    self.r[index][i] = 0;
                }
            }
            3 | 5 | 7 => {
                let (x, y) = match opcode >> 5 {
                    3 => (0, 1),
                    5 => (0, 2),
                    _ => (1, 2),
                };
                for i in first..=last {
                    let t = self.r[x][i];
                    self.r[x][i] = self.r[y][i];
                    self.r[y][i] = t;
                }
            }
            4 | 6 | 8 => {
                let (dst, src) = match opcode >> 5 {
                    4 => (1, 0),
                    6 => (2, 1),
                    _ => (0, 2),
                };
                for i in first..=last {
                    self.r[dst][i] = self.r[src][i];
                }
            }
            9..=21 | 24 | 25 => {
                let op = opcode >> 5;
                if [11, 13, 17, 19, 21].contains(&op) {
                    self.carry = 1;
                }
                let dst = if op <= 14 {
                    Some(0)
                } else if op <= 21 {
                    Some(2)
                } else {
                    None
                };
                for i in first..=last {
                    let (x, y, sub) = match op {
                        9 => (a[i], b[i], false),
                        10 => (a[i], c[i], false),
                        11 => (a[i], 0, false),
                        12 => (a[i], b[i], true),
                        13 => (a[i], 0, true),
                        14 => (a[i], c[i], true),
                        15 => (c[i], c[i], false),
                        16 => (a[i], c[i], false),
                        17 => (c[i], 0, false),
                        18 => (a[i], c[i], true),
                        19 => (c[i], 0, true),
                        20 | 21 => (0, c[i], true),
                        24 => (a[i], c[i], true),
                        _ => (a[i], b[i], true),
                    };
                    let value = self.digit(sub, x, y);
                    if let Some(dst) = dst {
                        self.r[dst][i] = value;
                    }
                }
            }
            22 | 23 | 26 | 27 => {
                let op = opcode >> 5;
                self.carry = (first..=last).any(|i| match op {
                    22 => b[i] != 0,
                    23 => c[i] != 0,
                    26 => a[i] != 0,
                    _ => a[i] != c[i],
                }) as u8;
            }
            28..=30 => {
                let dst = (opcode >> 5) as usize - 28;
                let old = self.r[dst];
                for i in first..=last {
                    self.r[dst][i] = if i == last { 0 } else { old[i + 1] };
                }
            }
            31 => {
                for i in (first..=last).rev() {
                    self.r[0][i] = if i == first { 0 } else { a[i - 1] };
                }
            }
            _ => {}
        }
    }
    fn lcd_rotate(&mut self, reg: usize, left: bool) {
        if left {
            self.lcd[reg].rotate_right(1);
        } else {
            self.lcd[reg].rotate_left(1);
        }
    }
    fn lcd_io(&mut self, mask: u8, count: usize, left: bool, write: bool) {
        let dir = if left { 11 } else { 0 };
        let mut j = 0;
        for _ in 0..count {
            for reg in 0..3 {
                if mask & (1 << reg) == 0 {
                    continue;
                }
                if write {
                    self.lcd_rotate(reg, !left);
                    self.lcd[reg][dir] = self.r[2][j] & if reg == 2 { 1 } else { 15 };
                } else {
                    self.r[2][j] = self.lcd[reg][dir];
                    self.lcd_rotate(reg, left);
                }
                j += 1;
            }
        }
    }
    fn lcd_read(&mut self, n: u16) {
        let (mask, count, left) = match n {
            0 => (1, 12, true),
            1 => (2, 12, true),
            2 => (4, 12, true),
            3 => (3, 6, true),
            4 => (7, 4, true),
            5 => {
                self.c_from_word(self.ann);
                return;
            }
            6 => (4, 1, true),
            7 => (1, 1, false),
            8 => (2, 1, false),
            9 => (4, 1, false),
            10 => (1, 1, true),
            11 => (2, 1, true),
            12 => (3, 1, false),
            13 => (3, 1, true),
            14 => (7, 1, false),
            _ => (7, 1, true),
        };
        self.lcd_io(mask, count, left, false);
    }
    fn lcd_write(&mut self, n: u16) {
        let (mask, count, left) = match n {
            0 => (1, 12, true),
            1 => (2, 12, true),
            2 => (4, 12, true),
            3 => (3, 6, true),
            4 => (7, 4, true),
            5 => (3, 6, false),
            6 => (7, 4, false),
            7 => (1, 1, true),
            8 => (2, 1, true),
            9 => (4, 1, true),
            10 => (1, 1, false),
            11 => (2, 1, false),
            12 => (4, 1, false),
            13 => (3, 1, false),
            14 => (7, 1, true),
            _ => (7, 1, false),
        };
        self.lcd_io(mask, count, left, true);
    }
    pub fn update_display(&mut self) {
        for j in 0..12 {
            let i = 11 - j;
            let b = self.lcd[1][i];
            let code = (((self.lcd[2][i] as usize) << 6)
                | (((b & 3) as usize) << 4)
                | self.lcd[0][i] as usize)
                & 127;
            let mut bits = 0;
            if self.display_enable {
                bits = CHAR_SEG[code];
                bits |= match b >> 2 {
                    1 => 1 << 14,
                    2 => (1 << 14) | (1 << 16),
                    3 => (1 << 14) | (1 << 15),
                    _ => 0,
                };
                if self.ann & (1 << i) != 0 {
                    bits |= 1 << 17;
                }
            }
            self.segments[j] = bits;
        }
    }
    pub fn text(&self) -> String {
        let chars: Vec<_> = GLYPHS.chars().collect();
        let mut text = String::new();
        if self.display_enable {
            for i in (0..12).rev() {
                let b = self.lcd[1][i];
                let code = (((self.lcd[2][i] as usize) << 6)
                    | (((b & 3) as usize) << 4)
                    | self.lcd[0][i] as usize)
                    & 127;
                text.push(*chars.get(code).unwrap_or(&'?'));
                match b >> 2 {
                    1 => text.push('.'),
                    2 => text.push(':'),
                    3 => text.push(','),
                    _ => {}
                }
            }
        }
        text.trim().to_owned()
    }
    pub fn press(&mut self, key: u8) {
        if !self.awake && !self.display_enable && key != 0x18 {
            return;
        }
        self.key_buf = key;
        self.key_down = true;
        if self.kb_state == 0 {
            self.kb_state = 1;
        }
        self.awake = true;
        self.update_display();
    }
    pub fn release(&mut self) {
        self.key_down = false;
        if self.kb_state == 1 {
            self.kb_state = 2;
        }
    }
    pub fn idle(&self) -> bool {
        !self.awake
    }
    /// GFF XCUTE (octal 0533): byte carregado, antes da decodificação FOCAL.
    pub(crate) fn program_dispatch(&self) -> Option<(u8, usize)> {
        if self.pc != 0x15b || self.inst != 0 || self.s[13] == 0 {
            return None;
        }
        if self.s[10] != 0 {
            return Some((1, self.rom_pointer()));
        }
        let r = self.ram[12];
        let reg = r[0] as usize + 16 * r[1] as usize + 256 * r[2] as usize;
        ((0xc0..0x200).contains(&reg) && r[3] < 7).then_some((0, reg * 7 + r[3] as usize))
    }
    pub fn cycle(&mut self) {
        if self.kb_state == 4 {
            self.kb_debounce = self.kb_debounce.saturating_sub(1);
            if self.kb_debounce == 0 {
                if self.key_down {
                    self.kb_state = 1;
                    self.awake = true;
                } else {
                    self.kb_state = 0;
                }
            }
        }
        if self.display_count == 0 {
            self.update_display();
            self.display_count = 15;
        } else {
            self.display_count -= 1;
        }
        if !self.awake {
            return;
        }
        let address = if self.inst == 2 { self.cxisa } else { self.pc };
        let opcode = self.rom[address as usize];
        self.prev_carry = self.carry;
        self.carry = 0;
        match self.inst {
            0 => {
                self.pc = self.pc.wrapping_add(1);
                self.decode(opcode);
            }
            1 => {
                self.pc = self.pc.wrapping_add(1);
                self.inst = 0;
                let target = (self.first_word >> 2) | ((opcode & 0x3fc) << 6);
                if opcode & 1 == self.prev_carry as u16 {
                    if opcode & 2 != 0 {
                        self.pc = target;
                    } else {
                        self.push(self.pc);
                        self.pc = target;
                        if self.rom[self.pc as usize] == 0 {
                            self.pc = self.pop();
                        }
                    }
                }
            }
            2 => {
                self.c_from_word(opcode);
                self.inst = 0;
            }
            3 => {
                self.pc = self.pc.wrapping_add(1);
                self.c_from_word(opcode);
                self.inst = 0;
            }
            4 => {
                self.pc = self.pc.wrapping_add(1);
                let flag = if self.selpf == 9 {
                    self.printer.op(opcode, &mut self.r[2])
                } else {
                    0
                };
                if opcode & 0x3f == 3 {
                    self.carry = flag;
                }
                if opcode & 1 != 0 {
                    self.inst = 0;
                }
            }
            _ => {
                self.inst = 0;
            }
        }
        self.cycles += 1;
    }
    fn decode(&mut self, op: u16) {
        match op & 3 {
            1 => {
                self.inst = 1;
                self.first_word = op;
                self.carry = self.prev_carry;
                return;
            }
            2 => {
                self.arithmetic(op);
                return;
            }
            3 => {
                let mut offset = ((op >> 3) & 63) as i16;
                if op & 0x200 != 0 {
                    offset -= 64;
                }
                if (op >> 2) & 1 == self.prev_carry as u16 {
                    self.pc = self.pc.wrapping_add_signed(offset - 1);
                }
                return;
            }
            _ => {}
        }
        let c = self.r[2];
        let pt = self.pointer();
        match op {
            0x000 | 0x040 | 0x100 | 0x140 | 0x180 | 0x1c0 | 0x3fc => {}
            0x3c4 => self.set_s(0, 8, 0),
            0x3c8 => {
                if self.kb_state == 2 {
                    self.kb_state = 3;
                }
            }
            0x3cc => {
                self.carry = (self.kb_state == 1 || self.kb_state == 2) as u8;
                if self.kb_state == 3 {
                    self.kb_state = 4;
                    self.kb_debounce = 32;
                }
            }
            0x3d4 => self.set_pointer(if pt == 0 { 13 } else { pt - 1 }),
            0x3dc => self.set_pointer((pt + 1) % 14),
            0x058 | 0x098 | 0x0d8 => {
                let (i, j) = if pt < 13 { (pt, pt + 1) } else { (0, 13) };
                match op {
                    0x058 => self.g = [c[i], c[j]],
                    0x098 => {
                        self.r[2][i] = self.g[0];
                        self.r[2][j] = self.g[1];
                    }
                    _ => {
                        let old = self.g;
                        self.g = [c[i], c[j]];
                        self.r[2][i] = old[0];
                        self.r[2][j] = old[1];
                    }
                }
            }
            0x158 => self.r[3] = c,
            0x198 => self.r[2] = self.r[3],
            0x1d8 => self.r.swap(2, 3),
            0x070 => self.r[4] = c,
            0x0b0 => self.r[2] = self.r[4],
            0x0f0 => self.r.swap(2, 4),
            0x258 => self.fo = self.get_s(0, 8),
            0x298 => self.set_s(0, 8, self.fo),
            0x2d8 => {
                let old = self.fo;
                self.fo = self.get_s(0, 8);
                self.set_s(0, 8, old);
            }
            0x358 => {
                self.set_s(0, 4, c[0]);
                self.set_s(4, 4, c[1]);
            }
            0x398 => {
                self.r[2][0] = self.get_s(0, 4);
                self.r[2][1] = self.get_s(4, 4);
            }
            0x3d8 => {
                let old = [self.get_s(0, 4), self.get_s(4, 4)];
                self.set_s(0, 4, c[0]);
                self.set_s(4, 4, c[1]);
                self.r[2][..2].copy_from_slice(&old);
            }
            0x020 => {
                self.pop();
            }
            0x060 => {
                self.awake = false;
                self.pc = 0;
                if self.kb_state == 1 {
                    self.awake = true;
                }
                if self.kb_state == 4 {
                    if self.key_down {
                        self.kb_state = 1;
                        self.awake = true;
                    } else {
                        self.kb_state = 0;
                    }
                }
                self.update_display();
                self.display_count = 15;
                if !self.display_enable {
                    self.carry = 1;
                }
            }
            0x0a0 => self.qsel = false,
            0x0e0 => self.qsel = true,
            0x120 => {
                if self.p == self.q {
                    self.carry = 1;
                }
            }
            0x160 => self.carry = 0,
            0x1a0 => {
                self.r[0] = [0; 14];
                self.r[1] = [0; 14];
                self.r[2] = [0; 14];
            }
            0x1e0 => self.pc = self.c_address(),
            0x220 => {
                self.r[2][4] = self.key_buf >> 4;
                self.r[2][3] = self.key_buf & 15;
            }
            0x260 => self.decimal = false,
            0x2a0 => self.decimal = true,
            0x360 => {
                if self.prev_carry != 0 {
                    self.pc = self.pop();
                }
            }
            0x3a0 => {
                if self.prev_carry == 0 {
                    self.pc = self.pop();
                }
            }
            0x3e0 => self.pc = self.pop(),
            0x130 => self.inst = 3,
            0x170 => self.push(self.c_address()),
            0x1b0 => {
                let value = self.pop();
                self.r[2][6] = (value >> 12) as u8;
                self.r[2][5] = ((value >> 8) & 15) as u8;
                self.r[2][4] = ((value >> 4) & 15) as u8;
                self.r[2][3] = (value & 15) as u8;
            }
            0x230 => self.pc = (self.pc & 0xff00) | self.key_buf as u16,
            0x270 => {
                self.ram_addr =
                    (((c[2] as usize) << 8) | ((c[1] as usize) << 4) | c[0] as usize) & 1023
            }
            0x2f0 => {
                if self.pf_addr == 0xfd {
                    self.ann = (((c[2] as u16) << 8) | ((c[1] as u16) << 4) | c[0] as u16) & 4095;
                }
                if Self::ram_exists(self.ram_addr) {
                    self.ram[self.ram_addr] = c;
                }
            }
            0x330 => {
                self.cxisa = self.c_address();
                self.inst = 2;
            }
            0x370 => {
                for i in 0..14 {
                    self.r[2][i] |= self.r[0][i];
                }
            }
            0x3b0 => {
                for i in 0..14 {
                    self.r[2][i] &= self.r[0][i];
                }
            }
            0x3f0 => self.pf_addr = (c[1] << 4) | c[0],
            0x2e0 => {
                self.display_enable = false;
                self.display_count = 2;
            }
            0x320 => {
                self.display_enable = !self.display_enable;
                self.display_count = 0;
            }
            _ => {
                let n = (op >> 6) as usize;
                let mapped = TMAP[n];
                match op & 63 {
                    4 | 8 | 12 | 20 | 28 | 44 | 60 if mapped >= 0 => {
                        let i = mapped as usize;
                        match op & 63 {
                            4 => self.s[i] = 0,
                            8 => self.s[i] = 1,
                            12 => self.carry = self.s[i],
                            20 => self.carry = (pt == i) as u8,
                            28 => self.set_pointer(i),
                            44 => self.carry = 0,
                            _ => {
                                for j in 0..14 {
                                    self.r[2][j] = c[(i + j) % 14];
                                }
                            }
                        }
                    }
                    16 => {
                        self.r[2][pt] = n as u8;
                        self.set_pointer(if pt == 0 { 13 } else { pt - 1 });
                    }
                    36 => {
                        self.selpf = (op >> 6) as u8;
                        self.inst = 4;
                    }
                    40 => {
                        self.ram_addr = (self.ram_addr & !15) | n;
                        if self.pf_addr == 0xfd {
                            self.lcd_write(n as u16);
                        }
                        if Self::ram_exists(self.ram_addr) {
                            self.ram[self.ram_addr] = c;
                        }
                    }
                    56 => {
                        self.r[2] = [0; 14];
                        if n != 0 {
                            self.ram_addr = (self.ram_addr & !15) | n;
                        }
                        if self.pf_addr == 0xfd {
                            self.lcd_read(n as u16);
                        }
                        if Self::ram_exists(self.ram_addr) {
                            self.r[2] = self.ram[self.ram_addr];
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    pub fn run_cycles(&mut self, n: usize) {
        for _ in 0..n {
            self.cycle();
        }
    }
    pub fn settle(&mut self, limit: usize) {
        for _ in 0..limit {
            self.cycle();
            if !self.awake {
                break;
            }
        }
        self.update_display();
    }
    pub fn tap(&mut self, key: u8) {
        self.press(key);
        self.run_cycles(2000);
        self.release();
        self.settle(1_600_000);
    }
    pub fn boot() -> Self {
        let mut cpu = Self::new();
        cpu.settle(1_600_000);
        cpu.tap(0xc3);
        cpu
    }
}
fn load_rom() -> Vec<u16> {
    let mut rom = vec![0; 65536];
    let mut words = 0;
    for line in include_str!("../assets/roms/hp41cv/41-gff.rom").lines() {
        if let Some((address, word)) = line.split_once(':') {
            if let (Ok(address), Ok(word)) = (
                usize::from_str_radix(address, 16),
                u16::from_str_radix(word, 16),
            ) {
                if address < rom.len() {
                    rom[address] = word & 1023;
                    words += 1;
                }
            }
        }
    }
    assert_eq!(words, 12288);
    rom
}
