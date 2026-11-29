//! Módulos originais embutidos, sem reimplementação de suas rotinas.
use serde::{Deserialize, Serialize};
fn is_false(value: &bool) -> bool {
    !*value
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HpModules {
    pub math_stat: bool,
    pub surveying: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub financial: bool,
}
impl HpModules {
    pub fn is_empty(&self) -> bool {
        !self.math_stat && !self.surveying && !self.financial
    }
    pub fn pages(self) -> Vec<(u8, &'static str)> {
        let mut out = Vec::new();
        if self.math_stat {
            out.extend([(8, "Math/Stat · Math"), (9, "Math/Stat · Stat")]);
        }
        if self.surveying {
            out.push((10, "Surveying"));
        }
        if self.financial {
            out.push((12, "Financeiro · Financial Decisions"));
        }
        out
    }
}
pub fn hp_pages(bytes: &[u8]) -> Result<Vec<Vec<u16>>, String> {
    if bytes.len() < 729
        || &bytes[..5] != b"MOD1\0"
        || bytes.len() != 729 + bytes[696] as usize * 5188
    {
        return Err("Imagem MOD1 inválida".into());
    }
    let mut pages = Vec::new();
    for p in bytes[729..].chunks_exact(5188) {
        if p[31] != 1 || p[32] != 0 || p[33] != 0 {
            return Err("Este módulo exige bancos ou RAM adicionais".into());
        }
        let mut words = Vec::with_capacity(4096);
        for part in p[36..5156].chunks_exact(5) {
            let packed = u64::from_le_bytes([part[0], part[1], part[2], part[3], part[4], 0, 0, 0]);
            words.extend((0..4).map(|j| ((packed >> (j * 10)) & 1023) as u16));
        }
        pages.push(words);
    }
    Ok(pages)
}
pub fn hp_images(selection: HpModules) -> Vec<(u8, Vec<u16>)> {
    let mut out = Vec::new();
    if selection.math_stat {
        for (i, p) in hp_pages(include_bytes!("../assets/roms/hp41cv/mathstat.mod"))
            .expect("Math/Stat MOD1")
            .into_iter()
            .enumerate()
        {
            out.push((8 + i as u8, p));
        }
    }
    if selection.surveying {
        out.push((
            10,
            hp_pages(include_bytes!("../assets/roms/hp41cv/survey.mod"))
                .expect("Surveying MOD1")
                .remove(0),
        ));
    }
    if selection.financial {
        out.push((
            12,
            hp_pages(include_bytes!("../assets/roms/hp41cv/finance.mod"))
                .expect("Financial MOD1")
                .remove(0),
        ));
    }
    out
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiLibrary {
    #[default]
    Master,
    Statistics,
    Investment,
}
impl TiLibrary {
    pub const ALL: [Self; 3] = [Self::Master, Self::Statistics, Self::Investment];
    pub fn title(self) -> &'static str {
        match self {
            Self::Master => "Master Library",
            Self::Statistics => "Estatística · Applied Statistics",
            Self::Investment => "Investimentos · Investment",
        }
    }
    pub fn image(self) -> &'static str {
        match self {
            Self::Master => include_str!("../assets/roms/ti59/TMC0541.txt"),
            Self::Statistics => include_str!("../assets/roms/ti59/TMC0542.txt"),
            Self::Investment => include_str!("../assets/roms/ti59/TMC0543.txt"),
        }
    }
}
