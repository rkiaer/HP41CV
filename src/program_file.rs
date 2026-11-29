//! Arquivos de programas com memória nativa, versão e verificação de integridade.
//! Nunca converte instruções para o interpretador comportamental.
use crate::{hp_hardware::HpHardware, nut::Nut, ti_hardware::TiHardware};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
};
pub const MAX_FILE_BYTES: usize = 256 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgramFile {
    format: String,
    version: u32,
    checksum: String,
    payload: Payload,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "model", content = "program")]
enum Payload {
    #[serde(rename = "HP-41CV")]
    Hp { native: Box<Nut> },
    #[serde(rename = "TI-59")]
    Ti {
        program_registers: usize,
        steps: Vec<u8>,
    },
}
pub struct Preview {
    pub description: String,
    pub lost_registers: Vec<usize>,
}
fn hash(bytes: &[u8]) -> String {
    format!(
        "{:016x}",
        bytes
            .iter()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64)
                .wrapping_mul(0x100000001b3))
    )
}
fn hp_base(cpu: &Nut) -> Result<usize, String> {
    if cpu.ram.len() != 1024 {
        return Err("Imagem de RAM HP inválida".into());
    }
    let r = cpu.ram[13];
    let base = (r[5] as usize) * 256 + (r[4] as usize) * 16 + r[3] as usize;
    let end = (r[2] as usize) * 256 + (r[1] as usize) * 16 + r[0] as usize;
    if !(0xc1..=0x200).contains(&base) || !(0xc0..base).contains(&end) {
        return Err("Ponteiros de programas HP inválidos".into());
    }
    Ok(base)
}
impl ProgramFile {
    fn new(payload: Payload) -> Result<Self, String> {
        let checksum = hash(&serde_json::to_vec(&payload).map_err(|e| e.to_string())?);
        Ok(Self {
            format: "calculadoras-classicas-program".into(),
            version: 1,
            checksum,
            payload,
        })
    }
    pub fn capture_hp(hp: &HpHardware) -> Result<Self, String> {
        if !hp.program_file_ready() {
            return Err(
                "Ligue a HP e termine a operação ou pare o programa antes de salvar".into(),
            );
        }
        let mut native = hp.cpu.clone();
        let base = hp_base(&native)?;
        // Os dados e a pilha não pertencem ao arquivo de programas.
        native.ram[base..0x200].fill([0; 14]);
        native.ram[..5].fill([0; 14]);
        Self::new(Payload::Hp {
            native: Box::new(native),
        })
    }
    pub fn capture_ti(ti: &TiHardware) -> Result<Self, String> {
        if !ti.program_file_ready() {
            return Err(
                "Ligue a TI e termine a operação ou pare o programa antes de salvar".into(),
            );
        }
        let steps = (0..ti.partition())
            .map(|i| ti.program_step(i))
            .collect::<Vec<_>>();
        let regs = ti.partition() / 8;
        if regs > 120 || regs % 10 != 0 || steps.iter().any(|n| *n > 99) {
            return Err("Memória de programas TI inválida".into());
        }
        Self::new(Payload::Ti {
            program_registers: regs,
            steps,
        })
    }
    pub fn model(&self) -> &'static str {
        match self.payload {
            Payload::Hp { .. } => "HP-41CV",
            Payload::Ti { .. } => "TI-59",
        }
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err("Arquivo de programas excede 256 KiB".into());
        }
        let file: Self = serde_json::from_slice(bytes)
            .map_err(|_| "Arquivo de programas inválido ou incompleto".to_owned())?;
        if file.format != "calculadoras-classicas-program" || file.version != 1 {
            return Err("Formato ou versão de arquivo não suportado".into());
        }
        if hash(&serde_json::to_vec(&file.payload).map_err(|e| e.to_string())?) != file.checksum {
            return Err("Arquivo alterado ou corrompido: integridade não confere".into());
        }
        match &file.payload {
            Payload::Hp { native } => {
                let mut copy = (**native).clone();
                if !copy.attach_rom() || !copy.program_file_ready() {
                    return Err("Estado de programação HP inválido".into());
                }
                hp_base(&copy)?;
            }
            Payload::Ti {
                program_registers,
                steps,
            } => {
                if *program_registers > 120
                    || program_registers % 10 != 0
                    || steps.len() != program_registers * 8
                    || steps.iter().any(|n| *n > 99)
                {
                    return Err("Passos ou partição TI inválidos".into());
                }
            }
        }
        Ok(file)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::from_bytes(&bytes)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = self.to_bytes()?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = path
            .file_name()
            .ok_or("Nome de arquivo inválido")?
            .to_string_lossy();
        let mut staged = None;
        for n in 0..100 {
            let temp = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), n));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
            {
                Ok(file) => {
                    staged = Some((temp, file));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        let (temp, mut file) = staged.ok_or("Não consegui criar o arquivo temporário")?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temp, path)
        })()
        .map_err(|e| e.to_string());
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }
    pub fn preview_hp(&self, hp: &HpHardware) -> Result<Preview, String> {
        let Payload::Hp { native } = &self.payload else {
            return Err("Este arquivo pertence à TI-59".into());
        };
        if !hp.program_file_ready() {
            return Err("Pare o programa e espere o teclado terminar antes de carregar".into());
        }
        let base = hp_base(native)?;
        let count = 0x200 - base;
        let oldbase = hp_base(&hp.cpu)?;
        let lost = (count..0x200 - oldbase)
            .filter(|i| hp.cpu.ram[oldbase + i].iter().any(|n| *n != 0))
            .collect();
        Ok(Preview{description:format!("HP-41CV · SIZE {count:03}. Substitui todos os programas e atribuições USER. Restaura flags e posição de edição. Preserva a pilha e os registradores que cabem no novo SIZE."),lost_registers:lost})
    }
    pub fn apply_hp(&self, hp: &mut HpHardware) -> Result<(), String> {
        self.preview_hp(hp)?;
        hp.breakpoints.clear();
        let Payload::Hp { native } = &self.payload else {
            unreachable!()
        };
        let mut cpu = (**native).clone();
        cpu.modules = hp.cpu.modules;
        if !cpu.attach_rom() {
            return Err("Imagem HP inválida".into());
        }
        let base = hp_base(&cpu)?;
        let oldbase = hp_base(&hp.cpu)?;
        cpu.ram[..5].copy_from_slice(&hp.cpu.ram[..5]);
        let count = (0x200 - base).min(0x200 - oldbase);
        cpu.ram[base..base + count].copy_from_slice(&hp.cpu.ram[oldbase..oldbase + count]);
        // Periférico e papel pertencem à sessão atual, não ao programa no disco.
        let printer = hp.cpu.printer.clone();
        cpu.set_printer(printer.connected);
        cpu.printer = printer;
        // O ciclo ON do firmware sincroniza os caches e o visor com a RAM restaurada.
        cpu.tap(0x18);
        cpu.tap(0x18);
        let bytes = serde_json::to_vec(&cpu).map_err(|e| e.to_string())?;
        let mut replacement =
            HpHardware::restore(&bytes).ok_or("Não consegui restaurar o programa HP")?;
        replacement.cpu.set_printer(cpu.printer.connected);
        replacement.cpu.printer = cpu.printer;
        *hp = replacement;
        Ok(())
    }
    pub fn preview_ti(&self, ti: &TiHardware) -> Result<Preview, String> {
        let Payload::Ti {
            program_registers,
            steps,
        } = &self.payload
        else {
            return Err("Este arquivo pertence à HP-41CV".into());
        };
        if !ti.program_file_ready() {
            return Err("Pare o programa e espere o teclado terminar antes de carregar".into());
        }
        let old_count = 120 - ti.partition() / 8;
        let new_count = 120 - program_registers;
        let lost = (new_count..old_count)
            .filter(|i| {
                ti.data_register_raw(*i)
                    .is_some_and(|r| r.iter().any(|n| *n != 0))
            })
            .collect();
        Ok(Preview{description:format!("TI-59 · {} passos · {new_count} registradores de dados. Substitui toda a área de programas e restaura a partição. A execução ficará parada no passo 000.",steps.len()),lost_registers:lost})
    }
    pub fn apply_ti(&self, ti: &mut TiHardware) -> Result<(), String> {
        self.preview_ti(ti)?;
        ti.breakpoints.clear();
        let Payload::Ti {
            program_registers,
            steps,
        } = &self.payload
        else {
            unreachable!()
        };
        if ti.cpu.fb & 0x400 != 0 {
            ti.tap(31);
        }
        let old_regs = ti.partition() / 8;
        let n = program_registers / 10;
        // Ao devolver espaço de programa aos dados, os novos registradores começam zerados.
        if *program_registers < old_regs {
            ti.cpu.ram[*program_registers..old_regs].fill([0; 16]);
        }
        for (i, code) in steps.iter().enumerate() {
            ti.cpu.ram[i / 8][i % 8 * 2] = code % 10;
            ti.cpu.ram[i / 8][i % 8 * 2 + 1] = code / 10;
        }
        ti.cpu.scom[9][0] = n as u8;
        ti.cpu.scom[13][8] = (n % 10) as u8;
        ti.cpu.scom[13][9] = (n / 10) as u8;
        ti.cpu.fb |= 0x800; // invalida o cache de passos SCOM[10]
        ti.tap(81);
        Ok(())
    }
}
