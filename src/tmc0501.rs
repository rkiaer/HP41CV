//! TMC0501, SCOM e periféricos da TI-59. Porte Rust do Calc-U-59 (GPL-3.0).
//! Aritmética BCD serial; funções da calculadora são executadas pela ROM.
pub type Reg = [u8; 16];
const IDLE: u16 = 1;
const HOLD: u16 = 2;
const JUMP: u16 = 4;
const RECALL: u16 = 0x10;
const STORE: u16 = 0x20;
const RAM_OP: u16 = 0x40;
const RAM_READ: u16 = 0x80;
const RAM_WRITE: u16 = 0x100;
const EXT_VALID: u16 = 0x200;
const IO_VALID: u16 = 0x400;
const COND: u16 = 0x800;
const BUSY: u16 = 0x8000;
#[derive(Clone, Copy)]
struct Mask {
    start: usize,
    end: usize,
    cpos: usize,
    cval: u8,
}
const MASKS: [Mask; 16] = [
    Mask {
        start: 255,
        end: 0,
        cpos: 0,
        cval: 0,
    },
    Mask {
        start: 0,
        end: 15,
        cpos: 0,
        cval: 0,
    },
    Mask {
        start: 0,
        end: 0,
        cpos: 0,
        cval: 0,
    },
    Mask {
        start: 0,
        end: 0,
        cpos: 0,
        cval: 1,
    },
    Mask {
        start: 0,
        end: 0,
        cpos: 0,
        cval: 12,
    },
    Mask {
        start: 3,
        end: 3,
        cpos: 3,
        cval: 1,
    },
    Mask {
        start: 1,
        end: 2,
        cpos: 1,
        cval: 0,
    },
    Mask {
        start: 1,
        end: 2,
        cpos: 1,
        cval: 1,
    },
    Mask {
        start: 255,
        end: 0,
        cpos: 0,
        cval: 0,
    },
    Mask {
        start: 3,
        end: 15,
        cpos: 3,
        cval: 0,
    },
    Mask {
        start: 255,
        end: 0,
        cpos: 0,
        cval: 0,
    },
    Mask {
        start: 3,
        end: 15,
        cpos: 3,
        cval: 5,
    },
    Mask {
        start: 1,
        end: 15,
        cpos: 1,
        cval: 0,
    },
    Mask {
        start: 1,
        end: 15,
        cpos: 3,
        cval: 1,
    },
    Mask {
        start: 1,
        end: 15,
        cpos: 15,
        cval: 1,
    },
    Mask {
        start: 1,
        end: 15,
        cpos: 1,
        cval: 1,
    },
];
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Display {
    pub digits: [u8; 12],
    pub ctrl: [u8; 12],
    pub lit: [u32; 12],
    pub dp: [u32; 12],
    pub ticks: u64,
}
pub struct Tmc0501 {
    active_ram_step: Option<usize>,
    active_library_step: Option<usize>,
    pub r: [Reg; 5],
    pub scom: [Reg; 16],
    pub ram: [Reg; 120],
    pub sout: Reg,
    pub pc: u16,
    pub kr: u16,
    pub sr: u16,
    pub fa: u16,
    pub fb: u16,
    pub ext: u16,
    pub preg: u16,
    pub flags: u16,
    pub r5: u8,
    pub digit: u8,
    pub reg_addr: u8,
    pub ram_addr: u8,
    pub ram_op: u8,
    ram_mask: Mask,
    rom: Vec<u16>,
    constants: [Reg; 64],
    library: Vec<u8>,
    lib_addr: u16,
    lib_pos: u8,
    lib_writing: bool,
    key: [u8; 16],
    segments_a: [u8; 12],
    segments_b: [u8; 12],
    lit: [u32; 12],
    dp: [u32; 12],
    poll: u64,
    last_display: Display,
    zero: bool,
    pub ticks: u64,
    pub printer: bool,
    print_buf: [String; 20],
    print_ptr: usize,
    print_ready: bool,
    print_busy: u32,
    paper: Vec<String>,
    card: [u8; 984],
    bank: [u8; 246],
    card_ptr: usize,
    card_mode: u8,
    pub card_present: bool,
    pub waiting_card: bool,
    last_bank: Option<usize>,
}
impl Tmc0501 {
    pub fn program_source(&self) -> u8 {
        self.scom[0][3]
    }
    pub fn program_counter(&self) -> usize {
        let r = self.scom[0];
        r[4] as usize + 8 * (r[5] as usize + 10 * r[6] as usize + 100 * r[7] as usize)
    }
    pub fn active_ram_step(&self) -> Option<usize> {
        if self.fb & 1 != 0 || self.fb & 0x2000 != 0 {
            self.active_ram_step
        } else {
            None
        }
    }
    pub fn active_library_step(&self) -> Option<usize> {
        self.active_library_step
    }
    pub(crate) fn replace_library(&mut self, mut bytes: Vec<u8>) {
        bytes.resize(5000, 0);
        self.library = bytes;
        self.lib_addr = 0;
        self.lib_pos = 0;
        self.lib_writing = false;
        self.active_library_step = None;
    }
    pub fn library_bytes(&self) -> &[u8] {
        &self.library
    }
    pub fn constant_steps(&self) -> Vec<u8> {
        (0..384)
            .map(|i| {
                let r = self.constants[16 + i / 8];
                r[(i % 8) * 2] + 10 * r[(i % 8) * 2 + 1]
            })
            .collect()
    }
    pub fn new(rom: Vec<u16>, constants: Vec<u8>, mut library: Vec<u8>) -> Self {
        let mut constant_regs = [[0; 16]; 64];
        for (i, n) in constants.into_iter().take(1024).enumerate() {
            constant_regs[i / 16][i % 16] = n;
        }
        library.resize(5000, 0);
        let mut cpu = Self {
            active_ram_step: None,
            active_library_step: None,
            r: [[0; 16]; 5],
            scom: [[0; 16]; 16],
            ram: [[0; 16]; 120],
            sout: [0; 16],
            pc: 0,
            kr: 0,
            sr: 0,
            fa: 0,
            fb: 0,
            ext: 0,
            preg: 0,
            flags: COND,
            r5: 0,
            digit: 0,
            reg_addr: 0,
            ram_addr: 0,
            ram_op: 0,
            ram_mask: MASKS[0],
            rom,
            constants: constant_regs,
            library,
            lib_addr: 0,
            lib_pos: 0,
            lib_writing: false,
            key: [0; 16],
            segments_a: [0; 12],
            segments_b: [0; 12],
            lit: [0; 12],
            dp: [0; 12],
            poll: 0,
            last_display: Display::default(),
            zero: true,
            ticks: 0,
            printer: false,
            print_buf: std::array::from_fn(|_| " ".to_owned()),
            print_ptr: 0,
            print_ready: false,
            print_busy: 0,
            paper: Vec::new(),
            card: [0; 984],
            bank: [0; 246],
            card_ptr: 0,
            card_mode: 0,
            card_present: false,
            waiting_card: false,
            last_bank: None,
        };
        cpu.key[10] = 16;
        cpu
    }
    pub fn reset(&mut self) {
        self.active_ram_step = None;
        self.active_library_step = None;
        self.r = [[0; 16]; 5];
        self.scom = [[0; 16]; 16];
        self.sout = [0; 16];
        self.key = [0; 16];
        self.key[10] = 16;
        self.pc = 0;
        self.kr = 0;
        self.sr = 0;
        self.fa = 0;
        self.fb = 0;
        self.ext = 0;
        self.preg = 0;
        self.flags = COND;
        self.r5 = 0;
        self.digit = 0;
        self.reg_addr = 0;
        self.ram_addr = 0;
        self.ram_op = 0;
        self.lib_addr = 0;
        self.lib_pos = 0;
        self.lib_writing = false;
        self.ticks = 0;
        self.segments_a = [0; 12];
        self.segments_b = [0; 12];
        self.lit = [0; 12];
        self.dp = [0; 12];
        self.last_display = Display::default();
        self.zero = true;
        self.card_present = false;
        self.waiting_card = false;
        self.card = [0; 984];
        self.bank = [0; 246];
        self.card_ptr = 0;
        self.card_mode = 0;
        self.last_bank = None;
        self.print_buf = std::array::from_fn(|_| " ".to_owned());
        self.print_ptr = 0;
        self.print_ready = false;
        self.print_busy = 0;
        self.set_printer(self.printer);
    }
    pub fn steps(&mut self, n: u32) {
        for _ in 0..n {
            self.step();
        }
    }
    pub fn key(&mut self, code: u8, down: bool) {
        if !(11..=95).contains(&code) || !(1..=5).contains(&(code % 10)) {
            return;
        }
        let bits = [0, 1, 2, 3, 5, 6];
        let mask = 1 << bits[(code % 10) as usize];
        let slot = &mut self.key[(code / 10) as usize];
        if down {
            *slot |= mask;
        } else {
            *slot &= !mask;
        }
    }
    pub fn idle(&self) -> bool {
        (0x627..=0x660).contains(&self.pc)
    }
    fn weight(&self) -> u32 {
        if self.flags & IDLE != 0 {
            4
        } else {
            1
        }
    }
    pub fn take_display(&mut self) -> Display {
        if self.poll == 0 {
            return self.last_display.clone();
        }
        let d = Display {
            digits: self.segments_a,
            ctrl: self.segments_b,
            lit: self.lit,
            dp: self.dp,
            ticks: self.poll,
        };
        self.lit = [0; 12];
        self.dp = [0; 12];
        self.poll = 0;
        self.last_display = d.clone();
        d
    }
    fn post(&mut self) {
        let strobe = if self.digit == 0 { 15 } else { self.digit - 1 };
        if self.flags & IDLE != 0 && (2..=13).contains(&strobe) {
            let idx = (strobe - 2) as usize;
            let a = self.r[0][strobe as usize] & 15;
            let b = self.r[1][strobe as usize] & 15;
            if idx == 11 {
                self.zero = true;
            }
            let mut zero = self.zero;
            if idx == 1 || self.r5 == strobe || b >= 8 {
                zero = false;
            }
            if idx == 0 {
                zero = true;
            }
            let suppressed =
                b == 7 || b == 3 || (b <= 4 && zero && a == 0) || (idx == 11 && b >= 8 && a == 0);
            if !suppressed && b <= 1 && a != 0 {
                zero = false;
            }
            self.zero = zero;
            let w = self.weight();
            if !suppressed && b <= 9 {
                self.segments_a[idx] = a;
                self.segments_b[idx] = if b == 5 && zero && a == 0 { 6 } else { b };
                self.lit[idx] += w;
            }
            if self.r5 == strobe {
                self.dp[idx] += w;
            }
        }
        let w = self.weight() as u64;
        self.poll += w;
        self.ticks += w;
    }
    pub fn step(&mut self) {
        // Observação passiva no ponto de despacho do interpretador da ROM TI-59.
        if self.pc == 0x837 && self.program_source() == 0 {
            self.active_ram_step = Some(self.program_counter());
        }
        if self.pc == 0x624 {
            self.active_ram_step = None;
        }
        if self.pc == 0x82f {
            self.active_library_step = Some(self.lib_addr as usize);
        }
        if self.print_busy > 0 {
            self.print_busy -= 1;
            if self.print_busy == 0 {
                self.flags &= !BUSY;
            }
        }
        let op = self.rom.get(self.pc as usize).copied().unwrap_or(0) & 0x1fff;
        if op & 0x1000 == 0 && self.flags & JUMP != 0 {
            self.flags = (self.flags & !JUMP) | COND;
        }
        self.digit = if self.digit == 0 { 15 } else { self.digit - 1 };
        self.flags &= !HOLD;
        if self.flags & EXT_VALID != 0 {
            self.flags &= !EXT_VALID;
        } else {
            self.ext = 0;
        }
        if self.flags & IO_VALID != 0 {
            self.flags &= !IO_VALID;
        } else {
            self.sout = [0; 16];
        }
        if op & 0x1000 != 0 {
            self.flags |= JUMP;
            if (self.flags ^ op) & COND == 0 {
                let offset = (op >> 1) & 1023;
                self.pc = if op & 1 != 0 {
                    self.pc.wrapping_sub(offset)
                } else {
                    self.pc.wrapping_add(offset)
                };
            } else {
                self.pc = self.pc.wrapping_add(1);
            }
            self.post();
            return;
        }
        match op & 0xf00 {
            0 => self.flag_op(op),
            0x800 => self.scan(op),
            0xa00 => self.control(op),
            _ => self.exec_alu(op),
        }
        self.post();
        if self.flags & HOLD == 0 {
            if self.preg != 0 {
                self.pc = self.preg;
                self.preg = 0;
            } else {
                self.pc = self.pc.wrapping_add(1);
            }
        }
        if self.kr & 2 != 0 {
            self.preg = (self.kr >> 4) | ((self.kr & 1) << 12);
            self.kr &= !2;
        }
    }
    fn flag_op(&mut self, op: u16) {
        let mask = 1 << ((op >> 4) & 15);
        match op & 15 {
            0 => {
                if self.fa & mask != 0 {
                    self.flags &= !COND;
                }
            }
            1 => self.fa |= mask,
            2 => self.fa &= !mask,
            3 => self.fa ^= mask,
            4 => {
                if (self.fa ^ self.fb) & mask != 0 {
                    self.fa ^= mask;
                    self.fb ^= mask;
                }
            }
            5 => self.kr |= mask,
            6 => self.fa = (self.fa & !mask) | (self.fb & mask),
            7 => self.fa = (self.fa & !0x1e) | ((self.r5 as u16 & 15) << 1),
            8 => {
                if self.fb & mask != 0 {
                    self.flags &= !COND;
                }
            }
            9 => self.fb |= mask,
            10 => self.fb &= !mask,
            11 => self.fb ^= mask,
            12 => {
                if (self.fa ^ self.fb) & mask == 0 {
                    self.flags &= !COND;
                }
            }
            13 => self.kr &= !mask,
            14 => self.fb = (self.fb & !mask) | (self.fa & mask),
            _ => self.fb = (self.fb & !0x1e) | ((self.r5 as u16 & 15) << 1),
        }
    }
    fn scan(&mut self, op: u16) {
        let mut mask =
            ((((op & 7) | ((op >> 1) & 0x78)) ^ 0x7f) as u8) & self.key[self.digit as usize];
        if mask.count_ones() > 1 {
            mask = 0;
        }
        if op & 8 == 0 {
            if mask != 0 {
                self.flags &= !COND;
                self.kr =
                    ((self.digit as u16) << 4) | (((mask.trailing_zeros() as u16) << 8) & 0x700);
            } else if self.digit != 0 {
                self.flags |= HOLD;
            }
        } else if mask != 0 {
            self.flags &= !COND;
        }
    }
    fn control(&mut self, op: u16) {
        match op & 15 {
            0 => {
                if self.digit != ((op >> 4) & 15) as u8 {
                    self.flags |= HOLD;
                }
            }
            1 => self.flags &= !IDLE,
            2 => self.fa = 0,
            3 => {}
            4 => {
                self.kr = self.kr.wrapping_add(16);
                if self.kr & 0xfff0 == 0 {
                    self.kr ^= 1;
                }
            }
            5 => {
                if self.kr & (1 << ((op >> 4) & 15)) != 0 {
                    self.flags &= !COND;
                }
            }
            6 => {
                let sub = (op >> 4) & 15;
                match sub {
                    7 | 8 => {
                        self.ram_addr = self.sout[1].wrapping_mul(16).wrapping_add(self.sout[0]);
                        if self.ram_addr < 120 {
                            self.flags |= if sub == 7 { RAM_WRITE } else { RAM_READ };
                        }
                    }
                    _ => self.r5 = ((if op & 16 != 0 { self.fb } else { self.fa }) >> 1) as u8 & 15,
                }
            }
            7 => self.r5 = ((op >> 4) & 15) as u8,
            8 => self.peripheral(op & 0xf0),
            9 => self.flags |= IDLE,
            10 => self.fb = 0,
            11 => {
                if !self.card_present && self.digit == 10 && self.key[10] & 16 != 0 {
                    self.waiting_card = true;
                }
                if self.key[self.digit as usize] & 16 != 0 || self.flags & BUSY != 0 {
                    self.flags &= !COND;
                }
            }
            12 => self.kr = (self.kr & 15) | self.ext,
            13 => std::mem::swap(&mut self.kr, &mut self.sr),
            14 => match op & 0xf0 {
                0 => {
                    self.ext = (self
                        .library
                        .get(self.lib_addr as usize)
                        .copied()
                        .unwrap_or(0) as u16)
                        << 4;
                    self.lib_addr = (self.lib_addr + 1) % 5000;
                    self.flags |= EXT_VALID;
                }
                0x10 => {
                    if !self.lib_writing {
                        self.lib_pos = 0;
                    }
                    self.lib_addr = self.lib_addr / 10 + ((self.kr >> 4) & 15) * 1000;
                    self.lib_pos = (self.lib_pos + 1) % 4;
                    self.lib_writing = true;
                }
                0x20 => {
                    if self.lib_writing {
                        self.lib_pos = 0;
                    }
                    self.ext =
                        ((self.lib_addr / [1, 10, 100, 1000][self.lib_pos as usize]) % 10) << 4;
                    self.flags |= EXT_VALID;
                    self.lib_pos = (self.lib_pos + 1) % 4;
                    self.lib_writing = false;
                }
                0x30 => {
                    self.ext = (self
                        .library
                        .get(self.lib_addr as usize)
                        .copied()
                        .unwrap_or(0)
                        & 0xf0) as u16;
                    self.flags |= EXT_VALID;
                }
                _ => {}
            },
            15 => match op & 0xf0 {
                0 => {
                    self.reg_addr = self.sout[0] & 15;
                    self.flags |= STORE;
                }
                0x10 => {
                    self.reg_addr = self.sout[0] & 15;
                    self.flags |= RECALL;
                }
                _ => {}
            },
            _ => {}
        }
    }
    fn alu(&mut self, dst: Option<usize>, x: Reg, y: Reg, m: Mask, op: u8) {
        let mut carry = 0u8;
        let mut shl = 0u8;
        for i in 0..16 {
            if i == m.start {
                carry = 0;
                shl = 0;
            }
            let mut sum = y[i];
            if i == m.cpos {
                sum |= m.cval;
            }
            let shr = sum | x[i];
            sum = sum.wrapping_add(carry);
            if op >= 2 {
                sum = sum.wrapping_neg();
            }
            sum = sum.wrapping_add(x[i]);
            let active = i >= m.start && i <= m.end;
            self.sout[i] = if active { sum & 15 } else { 0 };
            if i == 0 {
                carry = (sum >= 16) as u8;
                if carry != 0 {
                    sum &= 15;
                }
            } else {
                carry = (sum >= 10) as u8;
                if carry != 0 {
                    sum = if op < 2 {
                        sum.wrapping_sub(10)
                    } else {
                        sum.wrapping_add(10)
                    };
                }
            }
            if active {
                if i == m.cpos {
                    self.r5 = sum;
                }
                if let Some(d) = dst {
                    match op {
                        1 => self.r[d][i] = shl,
                        3 => {
                            if i > m.start {
                                self.r[d][i - 1] = shr;
                            }
                            if i == m.end {
                                self.r[d][i] = 0;
                            }
                        }
                        _ => self.r[d][i] = sum,
                    }
                    shl = sum;
                }
                if i == m.end && op & 1 == 0 && carry != 0 {
                    self.flags &= !COND;
                }
            }
        }
    }
    fn masked(mut r: Reg, m: Mask) -> Reg {
        for (i, n) in r.iter_mut().enumerate() {
            if i < m.start || i > m.end {
                *n = 0;
            }
        }
        r
    }
    fn exec_alu(&mut self, opcode: u16) {
        let m = MASKS[((opcode >> 8) & 15) as usize];
        let idx = ((opcode >> 3) & 31) as usize;
        let d = opcode & 7;
        let dst = match d {
            0 => Some(0),
            3 => Some(1),
            4 => Some(2),
            6 => Some(3),
            _ => None,
        };
        if d == 1 {
            self.flags |= IO_VALID;
        }
        let zero = [0; 16];
        let a = self.r[0];
        let b = self.r[1];
        let c = self.r[2];
        let e = self.r[3];
        let (x, y, operation) = match idx {
            0 => (a, zero, 0),
            1 => (a, zero, 2),
            2 => (zero, b, 0),
            3 => (zero, b, 2),
            4 => (c, zero, 0),
            5 => (c, zero, 2),
            6 => (zero, e, 0),
            7 => (zero, e, 2),
            8 => (a, zero, 1),
            9 => (a, zero, 3),
            10 => (zero, b, 1),
            11 => (zero, b, 3),
            12 => (c, zero, 1),
            13 => (c, zero, 3),
            14 => (zero, e, 1),
            15 => (zero, e, 3),
            16 => (a, b, 0),
            17 => (a, b, 2),
            18 => (c, b, 0),
            19 => (c, b, 2),
            20 => (c, e, 0),
            21 => (c, e, 2),
            22 => (a, e, 0),
            23 => (a, e, 2),
            _ => (zero, zero, 0),
        };
        let ci = (((self.kr >> 5) & 0x78) | ((self.kr >> 4) & 7)) as usize;
        let constant = self.constants[if ci < 64 { ci } else { 0 }];
        match idx {
            24 => self.alu(dst, a, constant, m, 0),
            25 => self.alu(dst, a, constant, m, 2),
            26 => {
                let mut source = zero;
                if self.flags & RECALL != 0 {
                    self.flags &= !RECALL;
                    source = Self::masked(self.scom[self.reg_addr as usize], m);
                } else if self.flags & RAM_READ != 0 && self.ram_addr < 120 {
                    self.flags &= !RAM_READ;
                    source = Self::masked(self.ram[self.ram_addr as usize], m);
                }
                self.alu(dst, zero, source, m, 0);
            }
            27 => self.alu(dst, zero, zero, m, 2),
            28 => self.alu(dst, c, constant, m, 0),
            29 => self.alu(dst, c, constant, m, 2),
            30 | 31 => {
                if let Some(d) = dst {
                    if m.start < 16 {
                        for i in m.start + 1..=m.end {
                            self.r[d][i] = 0;
                        }
                        self.r[d][m.cpos] = m.cval;
                        self.r[d][m.start] = self.r5;
                        let source = self.r[d];
                        self.alu(dst, zero, source, m, if idx == 31 { 2 } else { 0 });
                    }
                }
            }
            _ => self.alu(dst, x, y, m, operation),
        }
        if m.start < 16 {
            let pair = match d {
                2 => Some((0, 1)),
                5 => Some((2, 3)),
                7 => Some((0, 4)),
                _ => None,
            };
            if let Some((x, y)) = pair {
                for i in m.start..=m.end {
                    let old = self.r[x][i];
                    self.r[x][i] = self.r[y][i];
                    self.r[y][i] = old;
                }
            }
        }
        if self.flags & (RAM_WRITE | RAM_READ) != 0 {
            self.ram_mask = m;
        }
        let io = if self.flags & IO_VALID != 0 {
            self.sout
        } else {
            zero
        };
        if self.flags & STORE != 0 {
            self.flags &= !STORE;
            self.scom[self.reg_addr as usize] = io;
        }
        if self.flags & RAM_OP != 0 {
            self.flags &= !RAM_OP;
            self.ram_op = io[0] & 15;
            self.ram_addr = io[3].wrapping_mul(10).wrapping_add(io[2]);
            if self.ram_op == 2 {
                self.ram = [[0; 16]; 120];
            } else if self.ram_addr < 120 {
                match self.ram_op {
                    4 => {
                        let start = self.ram_addr as usize;
                        for r in &mut self.ram[start..(start + 10).min(120)] {
                            *r = zero;
                        }
                    }
                    1 => self.flags |= RAM_WRITE,
                    0 => self.flags |= RAM_READ,
                    _ => {}
                }
            }
        } else if self.flags & RAM_WRITE != 0 {
            self.flags &= !RAM_WRITE;
            if self.ram_addr < 120 && self.ram_mask.start < 16 {
                for i in self.ram_mask.start..=self.ram_mask.end {
                    self.ram[self.ram_addr as usize][i] = io[i];
                }
            }
        }
        if self.flags & IO_VALID == 0 {
            self.sout = zero;
        }
    }
    pub fn set_printer(&mut self, on: bool) {
        self.printer = on;
        if on {
            self.key[0] |= 4;
        } else {
            self.key[0] &= !4;
        }
        self.key[15] &= !4;
    }
    pub fn drain_paper(&mut self) -> Vec<String> {
        std::mem::take(&mut self.paper)
    }
    pub fn printer_button(&mut self, advance: bool, down: bool) {
        let mask = if advance { 1 } else { 4 };
        if down {
            self.key[12] |= mask;
        } else {
            self.key[12] &= !mask;
        }
    }
    pub fn printer_trace(&mut self, on: bool) {
        if on {
            self.key[15] |= 4;
        } else {
            self.key[15] &= !4;
        }
    }
    fn peripheral(&mut self, op: u16) {
        match op {
            0 => self.r5 = ((self.kr >> 4) & 15) as u8,
            0x10 => self.kr = (self.kr & !0xf0) | ((self.r5 as u16) << 4),
            0x20 => {
                self.ext = if self.card_present && self.card_mode == 1 && self.card_ptr < 246 {
                    let n = self.bank[self.card_ptr];
                    self.card_ptr += 1;
                    (n as u16) << 4
                } else {
                    0
                };
                self.flags |= EXT_VALID;
            }
            0x30 => {
                if self.card_present && self.card_mode == 2 && self.card_ptr < 246 {
                    self.bank[self.card_ptr] = ((self.kr >> 4) & 255) as u8;
                    self.card_ptr += 1;
                }
            }
            0x40 => {
                if self.card_mode == 2 {
                    let bank = (self.bank[2] & 15) as usize / 3;
                    if bank < 4 {
                        self.card[bank * 246..(bank + 1) * 246].copy_from_slice(&self.bank);
                        self.last_bank = Some(bank);
                    }
                } else if self.card_mode == 1 {
                    self.bank[2] = (self.bank[2] + 3) & 15;
                }
                self.card_mode = 0;
                self.card_ptr = 0;
                self.card_present = false;
                self.key[10] |= 16;
            }
            0x50 => {
                if self.card_mode == 0 {
                    let bank = (self.bank[2] & 15) as usize / 3;
                    if bank < 4 {
                        self.bank
                            .copy_from_slice(&self.card[bank * 246..(bank + 1) * 246]);
                    }
                    self.card_mode = 1;
                    self.card_ptr = 0;
                }
            }
            0xc0 => {
                if self.card_mode == 0 {
                    self.card_mode = 2;
                    self.card_ptr = 0;
                }
            }
            0x60 => {
                if self.print_ready {
                    self.print_buf[self.print_ptr % 20] =
                        PRN_CODE[((self.kr >> 4) & 63) as usize].into();
                    self.print_ptr = self.print_ptr % 20 + 1;
                }
            }
            0x70 => {
                if self.print_ready {
                    let code = ((self.kr >> 4) & 127) as u8;
                    if let Some((_, text)) = PRN_FUNC.iter().find(|(n, _)| *n == code) {
                        for ch in text.chars().rev() {
                            self.print_buf[self.print_ptr % 20] = ch.to_string();
                            self.print_ptr = self.print_ptr % 20 + 1;
                        }
                    }
                }
            }
            0x80 => {
                self.print_buf = std::array::from_fn(|_| " ".into());
                self.print_ptr = 0;
                self.print_ready = true;
            }
            0x90 => {
                if self.print_ready {
                    self.print_buf[self.print_ptr % 20] = " ".into();
                    self.print_ptr = self.print_ptr % 20 + 1;
                }
            }
            0xa0 => {
                if self.print_ready {
                    if self.print_busy > 0 {
                    } else {
                        self.paper
                            .push(self.print_buf.iter().rev().cloned().collect());
                        self.flags |= BUSY;
                        self.print_busy = 4165;
                    }
                }
            }
            0xb0 => {
                self.paper.push(String::new());
                self.flags |= BUSY;
                self.print_busy = 1370;
            }
            0xf0 => self.flags |= RAM_OP,
            _ => {}
        }
    }
    pub fn insert_card(&mut self, data: &[u8]) {
        self.card = [0; 984];
        let n = data.len().min(984);
        self.card[..n].copy_from_slice(&data[..n]);
        self.bank = [0; 246];
        self.card_ptr = 0;
        self.card_mode = 0;
        self.last_bank = None;
        self.card_present = true;
        self.waiting_card = false;
        self.key[10] &= !16;
    }
    pub fn eject_card(&mut self) -> Vec<u8> {
        self.card_present = false;
        self.waiting_card = false;
        self.key[10] |= 16;
        self.card_mode = 0;
        if let Some(b) = self.last_bank.take() {
            self.card[b * 246..(b + 1) * 246].to_vec()
        } else {
            Vec::new()
        }
    }
    /// Estado canônico compatível com o oráculo C++; sem ponteiros ou layout ABI.
    pub fn reference_state(&self) -> Vec<u16> {
        let mut out = vec![
            self.pc,
            self.kr,
            self.sr,
            self.fa,
            self.fb,
            self.ext,
            self.preg,
            self.flags,
            self.lib_addr,
            self.r5 as u16,
            self.digit as u16,
            self.reg_addr as u16,
            self.ram_addr as u16,
            self.ram_op as u16,
            self.lib_pos as u16,
        ];
        for r in self
            .r
            .iter()
            .chain(std::iter::once(&self.sout))
            .chain(self.scom.iter())
            .chain(self.ram.iter())
        {
            out.extend(r.iter().map(|n| *n as u16));
        }
        out
    }
}
const PRN_CODE: [&str; 64] = [
    " ", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "A", "B", "C", "D", "E", "-", "F", "G",
    "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", ".", "U", "V", "W", "X", "Y",
    "Z", "+", "x", "*", "√", "π", "e", "(", ")", ",", "↑", "%", "⇄", "/", "=", "'", "ˣ", "x̄", "²",
    "?", "÷", "!", "Ⅱ", "▴", "∏", "∑",
];
const PRN_FUNC: &[(u8, &str)] = &[
    (0, "   "),
    (0x11, " = "),
    (0x12, " - "),
    (0x13, " + "),
    (0x16, " / "),
    (0x17, " x "),
    (0x1a, "xsY"),
    (0x1b, "Y^x"),
    (0x21, "CLR"),
    (0x22, "INV"),
    (0x23, "DPT"),
    (0x26, "CE "),
    (0x27, "+/-"),
    (0x2d, "EE "),
    (0x31, "e^x"),
    (0x33, "x^2"),
    (0x36, "1/x"),
    (0x3c, "sX "),
    (0x3d, "X_Y"),
    (0x51, "LNX"),
    (0x53, "PRM"),
    (0x54, " % "),
    (0x56, "COS"),
    (0x57, "SIN"),
    (0x5d, "TAN"),
    (0x61, "SUM"),
    (0x66, "STO"),
    (0x67, "pi "),
    (0x68, "RCL"),
    (0x69, "S+ "),
    (0x70, "ERR"),
    (0x71, " { "),
    (0x72, " ) "),
    (0x73, "LRN"),
    (0x74, "RUN"),
    (0x76, "HLT"),
    (0x78, "STP"),
    (0x7a, "GTO"),
    (0x7c, "IF "),
];
