//! HP 82143A / NPIC. Protocolo baseado em Nonpareil helios.c (Eric Smith,
//! GPL-3.0-only). A ROM da impressora formata e envia os bytes; o papel só os exibe.
#[derive(Clone, Debug)]
pub struct Glyph {
    pub column: usize,
    pub ch: char,
    pub wide: bool,
}
#[derive(Clone, Debug, Default)]
pub struct PaperLine {
    pub glyphs: Vec<Glyph>,
    pub columns: Vec<u8>,
}
impl PaperLine {
    pub fn text(&self) -> String {
        let mut out = String::new();
        let mut pos = 0;
        for g in &self.glyphs {
            let col = g.column / 7;
            while pos < col {
                out.push(' ');
                pos += 1;
            }
            out.push(g.ch);
            pos += if g.wide { 2 } else { 1 };
        }
        out
    }
}
#[derive(Clone)]
pub struct Helios {
    pub connected: bool,
    pub status: u16,
    buffer: Vec<u8>,
    mode: u8,
    pub paper: Vec<PaperLine>,
}
impl Default for Helios {
    fn default() -> Self {
        Self {
            connected: false,
            status: 0x300,
            buffer: Vec::new(),
            mode: 0,
            paper: Vec::new(),
        }
    }
}
impl Helios {
    pub fn set_mode(&mut self, mode: u8) {
        self.status = (self.status & !0xc000)
            | match mode {
                1 => 0x4000,
                2 => 0x8000,
                _ => 0,
            };
    }
    pub fn button(&mut self, advance: bool, down: bool) {
        let mask = if advance { 1 << 12 } else { 1 << 13 };
        if down {
            self.status |= mask;
        } else {
            self.status &= !mask;
        }
    }
    pub fn op(&mut self, opcode: u16, c: &mut [u8; 14]) -> u8 {
        if !self.connected {
            return 0;
        }
        if opcode & 63 == 3 {
            return match opcode >> 6 {
                1 | 2 => 1,
                _ => 0,
            };
        }
        match opcode {
            7 => self.write((c[1] << 4) | c[0]),
            0x3a => {
                *c = [0; 14];
                for i in 0..4 {
                    c[i + 10] = ((self.status >> (i * 4)) & 15) as u8;
                }
            }
            _ => {}
        }
        0
    }
    pub fn write(&mut self, byte: u8) {
        let mut eol = byte == 0xe0 || byte == 0xe8;
        let mut right = byte & 8 != 0;
        if eol {
            self.status |= 8;
        } else {
            self.status &= !8;
        }
        if byte <= 0xdf {
            if self.buffer.is_empty() {
                self.mode = ((self.status >> 7) & 1) as u8
                    | ((((self.status >> 6) & 1) as u8) << 1)
                    | ((((self.status >> 5) & 1) as u8) << 2);
                self.status &= !0x100;
            }
            self.buffer.push(byte);
            if byte >= 0xd0 {
                self.status = (self.status & !0xe0)
                    | (((byte & 1) as u16) << 7)
                    | (((byte & 2) as u16) << 5)
                    | (((byte & 4) as u16) << 3);
            }
            if self.buffer.len() >= 43 {
                eol = true;
                right = self.status & 16 != 0;
            }
        }
        if eol {
            self.eol(right);
        } else if byte >= 0xfe {
            if byte & 1 != 0 {
                self.status |= 4;
            } else {
                self.status &= !4;
            }
        }
    }
    fn eol(&mut self, right: bool) {
        let mut line = PaperLine {
            glyphs: Vec::new(),
            columns: vec![0; 168],
        };
        let mut col = 0usize;
        let mut index = 0;
        let mut mode = self.mode;
        while index < self.buffer.len() {
            let b = self.buffer[index];
            let wide = mode & 4 != 0;
            if b < 0x80 {
                if mode & 2 != 0 {
                    let width = if wide { 2 } else { 1 };
                    if col + width > 168 {
                        break;
                    }
                    for _ in 0..width {
                        line.columns[col] = b;
                        col += 1;
                    }
                } else {
                    let width = if wide { 14 } else { 7 };
                    if col + width > 168 {
                        break;
                    }
                    let mut ch = hp_char(b);
                    if mode & 1 != 0 {
                        ch = ch.to_ascii_lowercase();
                    }
                    line.glyphs.push(Glyph {
                        column: col,
                        ch,
                        wide,
                    });
                    col += width;
                }
                index += 1;
            } else if b == 0xa0 || b == 0xb8 {
                index += 1;
            } else if (0xa1..=0xb7).contains(&b) {
                let width = if wide { 14 } else { 7 };
                if col + width > 168 {
                    break;
                }
                col += width;
                self.buffer[index] -= 1;
            } else if (0xb9..=0xbf).contains(&b) {
                let width = if wide { 2 } else { 1 };
                if col + width > 168 {
                    break;
                }
                col += width;
                self.buffer[index] -= 1;
            } else {
                mode = b & 7;
                index += 1;
            }
        }
        if right && col < 168 {
            let offset = 168 - col;
            line.columns.copy_within(0..col, offset);
            line.columns[..offset].fill(0);
            for g in &mut line.glyphs {
                g.column += offset;
            }
        }
        self.paper.push(line);
        self.buffer.drain(..index);
        self.mode = mode;
        if self.buffer.is_empty() {
            self.status |= 0x100;
        }
    }
}
pub fn hp_char(byte: u8) -> char {
    match byte {
        0x20..=0x7e => byte as char,
        0 => '◆',
        1 => '×',
        2 => 'x',
        3 => '←',
        4 => 'α',
        5 => 'β',
        6 => 'Γ',
        7 => '↓',
        8 => 'Δ',
        9 => 'σ',
        10 => '◆',
        11 => 'λ',
        12 => 'μ',
        13 => '∠',
        14 => 'τ',
        15 => 'Φ',
        16 => 'θ',
        17 => 'Ω',
        18 => 'δ',
        0x1d => '≠',
        0x1e => '£',
        0x7f => '▯',
        _ => '·',
    }
}
