//! Inspeção somente de leitura da RAM real, sem executar RCL nem modificar a pilha.
use crate::{hp_hardware::HpHardware, ti_hardware::TiHardware};
use eframe::egui::{self, Color32, RichText};
#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Base {
    #[default]
    Decimal,
    Hexadecimal,
}
pub fn raw_register(nibbles: &[u8], base: Base) -> String {
    let value = nibbles
        .iter()
        .rev()
        .fold(0u64, |v, n| (v << 4) | u64::from(*n & 15));
    match base {
        Base::Decimal => value.to_string(),
        Base::Hexadecimal => format!("0x{value:0width$X}", width = nibbles.len()),
    }
}
fn hp_value(r: &[u8; 14], base: Base) -> String {
    if base == Base::Decimal {
        hp_number(r)
    } else {
        raw_register(r, base)
    }
}
fn ti_value(r: &[u8; 16], base: Base) -> String {
    if base == Base::Decimal {
        ti_number(r)
    } else {
        raw_register(r, base)
    }
}
pub struct Snapshot {
    pub sections: Vec<(String, Vec<(String, String)>)>,
    pub memory: Vec<(String, String)>,
    pub info: String,
}
pub fn hp_number(r: &[u8; 14]) -> String {
    if r.iter().all(|n| *n == 0) {
        return "0".into();
    }
    if r[13] > 9 || r[..13].iter().any(|n| *n > 9) || !matches!(r[13], 0 | 9) {
        return format!(
            "HEX {}",
            r.iter().rev().map(|n| format!("{n:X}")).collect::<String>()
        );
    }
    let mut exp = r[2] as i32 * 100 + r[1] as i32 * 10 + r[0] as i32;
    if exp >= 500 {
        exp -= 1000;
    }
    decimal(
        &r[3..13].iter().rev().copied().collect::<Vec<_>>(),
        exp,
        r[13] == 9,
    )
}
pub fn ti_number(r: &[u8; 16]) -> String {
    if r.iter().all(|n| *n == 0) {
        return "0".into();
    }
    if r[1..].iter().any(|n| *n > 9) {
        return format!(
            "HEX {}",
            r.iter().rev().map(|n| format!("{n:X}")).collect::<String>()
        );
    }
    let exp = (r[2] as i32 * 10 + r[1] as i32) * if r[0] & 4 != 0 { -1 } else { 1 };
    decimal(
        &r[3..].iter().rev().copied().collect::<Vec<_>>(),
        exp,
        r[0] & 2 != 0,
    )
}
fn decimal(digits: &[u8], exp: i32, negative: bool) -> String {
    if digits.iter().all(|n| *n == 0) {
        return "0".into();
    }
    let mut s = digits
        .iter()
        .map(|n| (b'0' + n) as char)
        .collect::<String>();
    if (-4..=12).contains(&exp) {
        let point = exp + 1;
        if point <= 0 {
            s = format!("0.{}{}", "0".repeat((-point) as usize), s);
        } else if point as usize >= s.len() {
            s.push_str(&"0".repeat(point as usize - s.len()));
        } else {
            s.insert(point as usize, '.');
        }
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
    } else {
        while s.ends_with('0') {
            s.pop();
        }
        if s.len() > 1 {
            s.insert(1, '.');
        }
        s.push_str(&format!(" E{exp:+}"));
    }
    if negative {
        s.insert(0, '-');
    }
    s
}
pub fn hp_snapshot(hp: &HpHardware) -> Snapshot {
    hp_snapshot_base(hp, Base::Decimal)
}
pub fn hp_snapshot_base(hp: &HpHardware, base_mode: Base) -> Snapshot {
    let cpu = &hp.cpu;
    let ram = &cpu.ram;
    let r = ram[13];
    let base = ((r[5] as usize) << 8) | ((r[4] as usize) << 4) | r[3] as usize;
    let base = base.clamp(0xc0, 0x200);
    let count = 0x200 - base;
    let stack = [("T", 0), ("Z", 1), ("Y", 2), ("X", 3), ("LSTx", 4)]
        .into_iter()
        .map(|(name, i)| (name.into(), hp_value(&ram[i], base_mode)))
        .collect();
    let flags = (0..56)
        .filter(|n| ram[14][13 - n / 4] & (1 << (3 - n % 4)) != 0)
        .map(|n| format!("{n:02}"))
        .collect::<Vec<_>>()
        .join(" ");
    let state = vec![
        ("Visor".into(), cpu.text()),
        ("Flags ativos".into(), flags),
        (
            "Modo".into(),
            if hp.breakpoint_cursor().is_some() {
                "Suspenso antes do passo"
            } else if cpu.ann & 2 != 0 {
                "PRGM"
            } else {
                "RUN"
            }
            .into(),
        ),
    ];
    Snapshot {
        sections: vec![
            ("Pilha".into(), stack),
            (
                "Registradores internos (inteiros)".into(),
                ["A", "B", "C", "M", "N"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| (n.into(), raw_register(&cpu.r[i], base_mode)))
                    .collect(),
            ),
            ("Estado".into(), state),
        ],
        memory: (0..count)
            .map(|i| (format!("R{i:02}"), hp_value(&ram[base + i], base_mode)))
            .collect(),
        info: format!("SIZE {count:03} · R00 no endereço {base:03X}"),
    }
}
pub fn ti_snapshot(ti: &TiHardware) -> Snapshot {
    ti_snapshot_base(ti, Base::Decimal)
}
pub fn ti_snapshot_base(ti: &TiHardware, base: Base) -> Snapshot {
    let cpu = &ti.cpu;
    let count = ti.data_register_count();
    let program = ti.partition().min(960);
    let available = count.saturating_sub(program / 8);
    let work = [("A", 0), ("B", 1), ("C", 2), ("D", 3), ("E", 4)]
        .into_iter()
        .map(|(n, i)| (n.into(), raw_register(&cpu.r[i], base)))
        .collect();
    let state = vec![
        ("Visor".into(), ti.text.trim().into()),
        (
            "fA / fB".into(),
            if base == Base::Decimal {
                format!("{} / {}", cpu.fa, cpu.fb)
            } else {
                format!("0x{:04X} / 0x{:04X}", cpu.fa, cpu.fb)
            },
        ),
    ];
    Snapshot {
        sections: vec![
            ("Registradores internos (inteiros)".into(), work),
            ("Estado".into(), state),
        ],
        memory: (0..count)
            .map(|i| {
                (
                    format!("R{i:02}"),
                    if i >= available {
                        "programa".into()
                    } else {
                        ti_value(ti.data_register_raw(i).unwrap(), base)
                    },
                )
            })
            .collect(),
        info: format!("{program} passos · {available} registradores de dados · RAM compartilhada"),
    }
}
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(12.);
    ui.label(RichText::new(title).strong().size(15.));
    ui.separator();
}
pub fn show(ui: &mut egui::Ui, snapshot: &Snapshot) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(RichText::new(&snapshot.info).small().weak());
            for (title, rows) in &snapshot.sections {
                section(ui, title);
                egui::Grid::new(title)
                    .striped(true)
                    .spacing([18., 4.])
                    .show(ui, |ui| {
                        for (name, value) in rows {
                            let text = RichText::new(value).monospace();
                            ui.monospace(name);
                            ui.label(if name == "X" {
                                text.color(Color32::from_rgb(226, 169, 59))
                            } else {
                                text
                            });
                            ui.end_row();
                        }
                    });
            }
            section(ui, "Registradores de memória");
            egui::Grid::new("memory")
                .striped(true)
                .spacing([18., 4.])
                .show(ui, |ui| {
                    for (name, value) in &snapshot.memory {
                        ui.monospace(name);
                        ui.monospace(value);
                        ui.end_row();
                    }
                });
        });
}
