//! Listagem somente de leitura dos bytes FOCAL e dos passos BCD da TI.
use crate::{nut::Nut, skin::Skin, ti_hardware::TiHardware};
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub executable: bool,
    pub number: usize,
    pub address: usize,
    pub bytes: Vec<u8>,
    pub text: String,
}
#[derive(Clone, Debug)]
pub struct Listing {
    pub entry_points: Vec<(usize, String)>,
    pub source_id: u8,
    pub lines: Vec<Line>,
    pub active: Option<usize>,
    pub source: String,
}
fn hp_pointer(cpu: &Nut) -> Option<usize> {
    let r = cpu.ram.get(12)?;
    let reg = r[0] as usize + 16 * r[1] as usize + 256 * r[2] as usize;
    let byte = r[3] as usize;
    if (0xc0..0x200).contains(&reg) && byte < 7 {
        Some(reg * 7 + byte)
    } else {
        None
    }
}
pub fn hp_hardware(hp: &crate::hp_hardware::HpHardware) -> Listing {
    hp_view(hp, None)
}
pub fn hp_view(hp: &crate::hp_hardware::HpHardware, selected: Option<u8>) -> Listing {
    let dispatch = hp.breakpoint_cursor();
    let runtime_rom = dispatch.is_some_and(|p| p.0 == 1) || hp.cpu.s[10] != 0;
    let page = if hp.program_running() || dispatch.is_some() || selected.is_none() {
        runtime_rom.then_some(
            (dispatch
                .map(|p| p.1)
                .unwrap_or_else(|| hp.cpu.rom_pointer())
                / 4096) as u8,
        )
    } else {
        selected.filter(|p| *p != 0)
    };
    let mut list = if let Some(page) = page {
        hp_rom(&hp.cpu, page)
    } else {
        self::hp(&hp.cpu)
    };
    if let Some((source, address)) = dispatch {
        if source == list.source_id {
            list.active = list.lines.iter().position(|l| l.address == address);
        }
    }
    list
}
pub fn hp_rom(cpu: &Nut, page: u8) -> Listing {
    let start = page as usize * 4096;
    let name = cpu
        .modules
        .pages()
        .into_iter()
        .find(|(p, _)| *p == page)
        .map(|(_, n)| n)
        .unwrap_or("Módulo");
    let mut list = Listing {
        entry_points: Vec::new(),
        source_id: 1,
        source: format!("ROM · {name} · página {page:X}"),
        lines: Vec::new(),
        active: None,
    };
    if !(8..=12).contains(&page) || !cpu.modules.pages().iter().any(|(p, _)| *p == page) {
        return list;
    }
    let count = cpu.rom_word(start + 1) as usize;
    if count > 64 {
        return list;
    }
    let entries = (0..count)
        .map(|i| {
            let high = cpu.rom_word(start + 2 + 2 * i);
            (
                high & 0x200 != 0,
                start + ((high as usize & 255) << 8) + cpu.rom_word(start + 3 + 2 * i) as usize,
            )
        })
        .collect::<Vec<_>>();
    let Some(mut address) = entries
        .iter()
        .filter(|(user, _)| *user)
        .map(|(_, a)| *a)
        .min()
    else {
        return list;
    };
    let last_entry = entries
        .iter()
        .filter(|(user, _)| *user)
        .map(|(_, a)| *a)
        .max()
        .unwrap_or(address);
    let end = entries
        .iter()
        .filter(|(user, a)| !*user && *a > address)
        .map(|(_, a)| *a)
        .min()
        .unwrap_or(start + 4096)
        .min(start + 4096);
    let mut number = 1;
    let pointer = cpu.rom_pointer();
    while address < end {
        if cpu.rom_word(address) & 255 == 0 {
            address += 1;
            continue;
        }
        let bytes = (address..(address + 18).min(end))
            .map(|a| (cpu.rom_word(a) & 255) as u8)
            .collect::<Vec<_>>();
        let (len, text) = decode_hp(&bytes);
        let len = len.max(1).min(end - address);
        if pointer >= address && pointer < address + len && cpu.s[10] != 0 {
            list.active = Some(list.lines.len());
        }
        let ends = text == "END" || text == ".END.";
        if text.starts_with("LBL \"") {
            list.entry_points.push((address, text.clone()));
        }
        list.lines.push(Line {
            executable: true,
            number,
            address,
            bytes: (address..address + len)
                .map(|a| (cpu.rom_word(a) & 255) as u8)
                .collect(),
            text,
        });
        if ends && address >= last_entry {
            break;
        }
        address += len;
        number = if ends { 1 } else { number + 1 };
    }
    list
}
pub fn hp(cpu: &Nut) -> Listing {
    let mut listing = Listing {
        entry_points: Vec::new(),
        source_id: 0,
        lines: Vec::new(),
        active: None,
        source: "RAM · HP-41CV".into(),
    };
    if cpu.ram.len() < 512 {
        return listing;
    }
    let c = cpu.ram[13];
    let base = c[3] as usize + 16 * c[4] as usize + 256 * c[5] as usize;
    let end = c[0] as usize + 16 * c[1] as usize + 256 * c[2] as usize;
    if !(0xc1..=512).contains(&base) || !(0xc0..base).contains(&end) {
        return listing;
    }
    let bytes = (end..base)
        .rev()
        .flat_map(|r| {
            (0..7)
                .rev()
                .map(move |b| (r * 7 + b, cpu.ram[r][b * 2] | (cpu.ram[r][b * 2 + 1] << 4)))
        })
        .collect::<Vec<_>>();
    let codes = bytes.iter().map(|(_, b)| *b).collect::<Vec<_>>();
    let target = hp_pointer(cpu).and_then(|p| {
        if cpu.s[13] != 0 || cpu.ram[14][0] & 2 != 0 {
            Some(p)
        } else {
            p.checked_sub(1)
        }
    });
    let mut i = 0;
    let mut number = 1;
    while i < bytes.len() {
        if bytes[i].1 == 0 {
            i += 1;
            continue;
        }
        let tail = &codes[i..];
        let (len, text) = decode_hp(tail);
        let len = len.min(bytes.len() - i).max(1);
        let address = bytes[i].0;
        if target.is_some_and(|p| p <= address && p >= bytes[i + len - 1].0) {
            listing.active = Some(listing.lines.len());
        }
        let ends = text == "END" || text == ".END.";
        listing.lines.push(Line {
            executable: true,
            number,
            address,
            bytes: tail[..len].to_vec(),
            text,
        });
        i += len;
        number = if ends { 1 } else { number + 1 };
    }
    if listing.active.is_none() {
        if let Some(target) = target {
            listing.active = listing.lines.iter().position(|l| l.address <= target);
        }
    }
    listing
}
fn label(n: u8) -> String {
    match n {
        102..=111 => ((b'A' + n - 102) as char).to_string(),
        112..=116 => ((b'a' + n - 112) as char).to_string(),
        _ => format!("{n:02}"),
    }
}
fn arg(n: u8) -> String {
    let value = n & 127;
    let name = match value {
        112..=127 => [
            "T", "Z", "Y", "X", "L", "M", "N", "O", "P", "Q", "├", "a", "b", "c", "d", "e",
        ][(value - 112) as usize]
            .into(),
        _ => format!("{value:02}"),
    };
    if n & 128 != 0 {
        format!("IND {name}")
    } else {
        name
    }
}
fn alpha(bytes: &[u8]) -> String {
    bytes.iter().map(|b| crate::helios::hp_char(*b)).collect()
}
pub fn decode_hp(bytes: &[u8]) -> (usize, String) {
    let Some(&op) = bytes.first() else {
        return (0, String::new());
    };
    let n = bytes.get(1).copied().unwrap_or(0);
    match op {
        0 => (1, "NULL".into()),
        1..=15 => (1, format!("LBL {:02}", op - 1)),
        0x10..=0x1c => {
            let len = bytes
                .iter()
                .take_while(|b| (0x10..=0x1c).contains(*b))
                .count();
            let text = bytes[..len]
                .iter()
                .map(|b| match b {
                    0x10..=0x19 => (b'0' + b - 0x10) as char,
                    0x1a => '.',
                    0x1b => 'E',
                    _ => '-',
                })
                .collect();
            (len, text)
        }
        0x1d | 0x1e => {
            let len = (n & 15) as usize;
            let end = (2 + len).min(bytes.len());
            (
                2 + len,
                format!(
                    "{} \"{}\"",
                    if op == 0x1d { "GTO" } else { "XEQ" },
                    alpha(bytes.get(2..end).unwrap_or(&[]))
                ),
            )
        }
        0x20..=0x2f => (1, format!("RCL {:02}", op - 0x20)),
        0x30..=0x3f => (1, format!("STO {:02}", op - 0x30)),
        0x40..=0x8f => (1, HP_SINGLE[(op - 0x40) as usize].into()),
        0x90..=0x9f => (
            2,
            format!(
                "{} {}",
                [
                    "RCL", "STO", "ST+", "ST−", "ST×", "ST÷", "ISG", "DSE", "VIEW", "ΣREG", "ASTO",
                    "ARCL", "FIX", "SCI", "ENG", "TONE"
                ][(op - 0x90) as usize],
                arg(n)
            ),
        ),
        0xa0..=0xa7 => {
            let module = (op & 7) * 4 + (n >> 6);
            let function = n & 63;
            let name = if module == 29 {
                [
                    "-PRINTER", "ACA", "ACCHR", "ACCOL", "ACSPEC", "ACX", "BLDSPEC", "LIST", "PRA",
                    "PRAXIS", "PRBUF", "PRFLAGS", "PRKEYS", "PRP", "PRREG", "PRREGX", "PRSTK",
                    "PRX", "REGPLOT", "SKPCHR", "SKPCOL", "STKPLOT",
                ]
                .get(function as usize)
                .copied()
            } else {
                None
            };
            (
                2,
                name.map(|s| s.to_owned())
                    .unwrap_or_else(|| format!("XROM {module:02},{function:02}")),
            )
        }
        0xa8..=0xad => (
            2,
            format!(
                "{} {}",
                ["SF", "CF", "FS?C", "FC?C", "FS?", "FC?"][(op - 0xa8) as usize],
                arg(n)
            ),
        ),
        0xae => (
            2,
            format!(
                "{} IND {}",
                if n & 128 != 0 { "XEQ" } else { "GTO" },
                arg(n & 127)
            ),
        ),
        0xb1..=0xbf => (2, format!("GTO {:02}", op - 0xb1)),
        0xc0..=0xcd => {
            let third = bytes.get(2).copied().unwrap_or(0);
            if third >= 0xf0 {
                let count = (third & 15) as usize;
                let end = (3 + count).min(bytes.len());
                (
                    3 + count,
                    format!("LBL \"{}\"", alpha(bytes.get(4..end).unwrap_or(&[]))),
                )
            } else {
                (3, if third & 0x20 != 0 { ".END." } else { "END" }.into())
            }
        }
        0xce => (2, format!("X<> {}", arg(n))),
        0xcf => (2, format!("LBL {}", label(n))),
        0xd0..=0xef => (
            3,
            format!(
                "{} {}",
                if op < 0xe0 { "GTO" } else { "XEQ" },
                label(bytes.get(2).copied().unwrap_or(0) & 127)
            ),
        ),
        0xf0..=0xff => {
            let count = (op & 15) as usize;
            let end = (1 + count).min(bytes.len());
            let raw = bytes.get(1..end).unwrap_or(&[]);
            let append = raw.first() == Some(&0x7f);
            (
                1 + count,
                format!(
                    "{}\"{}\"",
                    if append { "├" } else { "" },
                    alpha(if append { &raw[1..] } else { raw })
                ),
            )
        }
        _ => (1, format!("BYTE {op:02X}")),
    }
}
const HP_SINGLE: [&str; 80] = [
    "+",
    "−",
    "×",
    "÷",
    "X<Y?",
    "X>Y?",
    "X≤Y?",
    "Σ+",
    "Σ−",
    "HMS+",
    "HMS−",
    "MOD",
    "%",
    "%CH",
    "P→R",
    "R→P",
    "LN",
    "X²",
    "SQRT",
    "Y↑X",
    "CHS",
    "E↑X",
    "LOG",
    "10↑X",
    "E↑X−1",
    "SIN",
    "COS",
    "TAN",
    "ASIN",
    "ACOS",
    "ATAN",
    "DEC",
    "1/X",
    "ABS",
    "FACT",
    "X≠0?",
    "X>0?",
    "LN1+X",
    "X<0?",
    "X=0?",
    "INT",
    "FRC",
    "D→R",
    "R→D",
    "→HMS",
    "→HR",
    "RND",
    "→OCT",
    "CLΣ",
    "X<>Y",
    "PI",
    "CLST",
    "R↑",
    "RDN",
    "LASTX",
    "CLX",
    "X=Y?",
    "X≠Y?",
    "SIGN",
    "X≤0?",
    "MEAN",
    "SDEV",
    "AVIEW",
    "CLD",
    "DEG",
    "RAD",
    "GRAD",
    "ENTER↑",
    "STOP",
    "RTN",
    "BEEP",
    "CLA",
    "ASHF",
    "PSE",
    "CLRG",
    "AOFF",
    "AON",
    "OFF",
    "PROMPT",
    "ADV",
];
pub fn ti(ti: &TiHardware, skin: &Skin) -> Listing {
    ti_view(ti, skin, false)
}
pub fn ti_view(ti: &TiHardware, skin: &Skin, browse_library: bool) -> Listing {
    let source = if browse_library && !ti.program_running() && ti.breakpoint_cursor().is_none() {
        1
    } else {
        ti.cpu.program_source()
    };
    let packed = |code: u8| {
        (
            ((code / 10) << 4) | (code % 10),
            if code <= 99 { Some(code) } else { None },
        )
    };
    let (steps, active, title): (Vec<(u8, Option<u8>)>, Option<usize>, &str) = match source {
        1 => (
            ti.cpu
                .library_bytes()
                .iter()
                .map(|raw| {
                    (
                        *raw,
                        if raw >> 4 <= 9 && raw & 15 <= 9 {
                            Some((raw >> 4) * 10 + (raw & 15))
                        } else {
                            None
                        },
                    )
                })
                .collect(),
            ti.cpu.active_library_step(),
            "Biblioteca ROM",
        ),
        8 => (
            ti.cpu.constant_steps().into_iter().map(packed).collect(),
            Some(ti.cpu.program_counter()),
            "Subprograma ROM",
        ),
        _ => (
            (0..ti.partition().min(960))
                .map(|i| packed(ti.program_step(i)))
                .collect(),
            Some(
                ti.cpu
                    .active_ram_step()
                    .unwrap_or_else(|| ti.cpu.program_counter()),
            ),
            "RAM",
        ),
    };
    let bcd = |v: u8| usize::from(v >> 4) * 10 + usize::from(v & 15);
    let library = ti.cpu.library_bytes();
    let count = library.first().copied().map(bcd).unwrap_or(0).min(99);
    let header = if source == 1 { 2 * (count + 2) } else { 0 };
    let entry_points = if source == 1 {
        (1..=count)
            .filter_map(|n| {
                let address = bcd(*library.get(2 * n)?) * 100 + bcd(*library.get(2 * n + 1)?);
                (address >= header && address < library.len())
                    .then_some((address, format!("Pgm {n:02} · endereço {address:04}")))
            })
            .collect()
    } else {
        Vec::new()
    };
    let lines = steps
        .into_iter()
        .enumerate()
        .map(|(i, (raw, code))| Line {
            executable: i >= header,
            number: i,
            address: i,
            bytes: vec![raw],
            text: if i < header {
                format!("DADO {raw:02X} · diretório ROM")
            } else {
                code.map(|code| decode_ti(code, skin))
                    .unwrap_or_else(|| format!("BYTE {raw:02X}"))
            },
        })
        .collect::<Vec<_>>();
    Listing {
        entry_points,
        source_id: source,
        active: ti
            .breakpoint_cursor()
            .map(|(_, a)| a)
            .or(active)
            .filter(|n| *n < lines.len()),
        lines,
        source: if source == 1 {
            format!("{title} · {} · TI-59", ti.library.title())
        } else {
            format!("{title} · TI-59")
        },
    }
}
pub fn decode_ti(code: u8, skin: &Skin) -> String {
    if code < 10 {
        return code.to_string();
    }
    if code > 99 {
        return format!("BYTE {code:02X}");
    }
    let row = code / 10;
    let col = code % 10;
    let shifted = col == 0 || col >= 6;
    let col = if col == 0 {
        5
    } else if shifted {
        col - 5
    } else {
        col
    };
    if !(1..=9).contains(&row) || !(1..=5).contains(&col) {
        return format!("CODE {code:02}");
    }
    let key = &skin.keys[((row - 1) * 5 + col - 1) as usize];
    if shifted {
        if key.upper.is_empty() {
            format!("2nd {}", key.main)
        } else {
            key.upper.clone()
        }
    } else {
        key.main.clone()
    }
}
