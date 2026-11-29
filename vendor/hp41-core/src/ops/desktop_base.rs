//! Complementos da HP-41CV básica, sem os módulos opcionais.
use crate::{
    ops::{self, Op},
    stack::{apply_lift_effect, enter_number, LiftEffect},
    CalcState, HpError, HpNum,
};

pub fn execute(s: &mut CalcState, name: &str, arg: u16) -> Result<(), HpError> {
    if let Some(base) = name.strip_suffix("IND") {
        let number = s
            .regs
            .get(arg as usize)
            .ok_or(HpError::InvalidOp)?
            .as_numeric()?
            .to_f64()
            .ok_or(HpError::InvalidOp)?;
        if !(0.0..319.0).contains(&number) {
            return Err(HpError::InvalidOp);
        }
        return execute(s, base, number.trunc() as u16);
    }
    match name {
        "STO+" | "STO-" | "STO*" | "STO/" => {
            let old = s
                .regs
                .get(arg as usize)
                .ok_or(HpError::InvalidOp)?
                .as_numeric()?;
            let value = match name {
                "STO+" => old.checked_add(&s.stack.x)?,
                "STO-" => old.checked_sub(&s.stack.x)?,
                "STO*" => old.checked_mul(&s.stack.x)?,
                _ => old.checked_div(&s.stack.x)?,
            };
            s.regs[arg as usize] = value.into();
            return Ok(());
        }
        "ASTO" => {
            let target = s.regs.get_mut(arg as usize).ok_or(HpError::InvalidOp)?;
            let mut bytes = [0; 6];
            for (i, c) in s.alpha_reg.bytes().take(6).enumerate() {
                bytes[i] = c;
            }
            *target = crate::HpValue::Alpha(bytes);
            if let Ok(reg) = u8::try_from(arg) {
                s.text_regs.remove(&reg);
            }
            return Ok(());
        }
        "ARCL" | "VIEW" => {
            let value = s.regs.get(arg as usize).ok_or(HpError::InvalidOp)?;
            let text = match value {
                crate::HpValue::Alpha(bytes) => bytes
                    .iter()
                    .filter(|b| **b != 0)
                    .map(|b| *b as char)
                    .collect(),
                crate::HpValue::Numeric(n) => crate::format_hpnum(n, &s.display_mode),
            };
            if name == "ARCL" {
                let remain = 24usize.saturating_sub(s.alpha_reg.chars().count());
                s.alpha_reg.extend(text.chars().take(remain));
            } else if s.is_running {
                s.pending_yield = Some(crate::state::YieldState {
                    kind: crate::state::YieldKind::View,
                    text,
                    resume_ms: 1000,
                });
            } else {
                s.display_override = Some(text);
            }
            return Ok(());
        }
        "ISG" | "DSE" => {
            let saved = s.regs[0].clone();
            let input = s.regs.get(arg as usize).ok_or(HpError::InvalidOp)?.clone();
            s.regs[0] = input;
            let skip = if name == "ISG" {
                ops::program::op_isg(s, 0)
            } else {
                ops::program::op_dse(s, 0)
            };
            let value = s.regs[0].clone();
            s.regs[0] = saved;
            let skip = skip?;
            s.regs[arg as usize] = value;
            if skip && s.is_running {
                s.pc += 1;
            }
            return Ok(());
        }
        "FIX" | "SCI" | "ENG" | "TONE" => {
            let n = u8::try_from(arg).map_err(|_| HpError::InvalidOp)?;
            return ops::dispatch(
                s,
                match name {
                    "FIX" => Op::FmtFix(n),
                    "SCI" => Op::FmtSci(n),
                    "ENG" => Op::FmtEng(n),
                    _ => Op::Tone(n),
                },
            );
        }
        "SF" | "CF" => {
            let n = u8::try_from(arg).map_err(|_| HpError::InvalidOp)?;
            return if name == "SF" {
                ops::flags::op_sf(s, n)
            } else {
                ops::flags::op_cf(s, n)
            };
        }
        "FS?" | "FC?" | "FS?C" | "FC?C" => {
            if arg > 55 {
                return Err(HpError::InvalidOp);
            }
            let set = ops::flags::flag_get(s.flags, arg as u8);
            let pass = if name.starts_with("FS") { set } else { !set };
            if name.ends_with('C') {
                s.flags = ops::flags::flag_clear(s.flags, arg as u8);
            }
            if !pass && s.is_running {
                s.pc += 1;
            }
            return Ok(());
        }
        "STO" | "RCL" | "STOIND" | "RCLIND" => {
            let n = if name.ends_with("IND") {
                let value = s
                    .regs
                    .get(arg as usize)
                    .ok_or(HpError::InvalidOp)?
                    .as_numeric()?
                    .to_f64()
                    .ok_or(HpError::InvalidOp)?;
                if value < 0. || value >= 319. {
                    return Err(HpError::InvalidOp);
                }
                value.trunc() as usize
            } else {
                arg as usize
            };
            if n >= s.regs.len() {
                return Err(HpError::InvalidOp);
            }
            if name.starts_with("STO") {
                s.regs[n] = s.stack.x.clone().into();
                if let Ok(r) = u8::try_from(n) {
                    s.text_regs.remove(&r);
                }
                return Ok(());
            }
            let value = s.regs[n].as_numeric()?;
            s.stack.lift_enabled = true;
            enter_number(s, value);
            apply_lift_effect(s, LiftEffect::Enable);
            return Ok(());
        }
        "SIGMAREG" => {
            if arg as usize + 5 >= s.regs.len() {
                return Err(HpError::InvalidOp);
            }
            s.sigma_base = arg;
            return Ok(());
        }
        "X<>" => {
            let value = s
                .regs
                .get(arg as usize)
                .ok_or(HpError::InvalidOp)?
                .as_numeric()?;
            s.regs[arg as usize] = s.stack.x.clone().into();
            s.stack.x = value;
            return Ok(());
        }
        "SIGMA+" | "SIGMA-" | "CLSIGMA" | "MEAN" | "SDEV" | "LR" | "YHAT" | "CORR" => {
            return stats(s, name)
        }
        "ASHF" => {
            s.alpha_reg = s.alpha_reg.chars().skip(6).collect();
            return Ok(());
        }
        "END" => return Ok(()),
        "ADV" => {
            s.print_buffer.push(String::new());
            return Ok(());
        }
        "OFF" => {
            s.event_buffer.push("power:off".into());
            return Ok(());
        }
        _ => {}
    }
    let old = s.stack.x.clone();
    let value = match name {
        "%" => s
            .stack
            .y
            .checked_mul(&old)?
            .checked_div(&HpNum::from(100))?,
        "D-R" => old
            .checked_mul(&HpNum::from_f64(std::f64::consts::PI / 180.).ok_or(HpError::Overflow)?)?,
        "R-D" => old
            .checked_mul(&HpNum::from_f64(180. / std::f64::consts::PI).ok_or(HpError::Overflow)?)?,
        "E^X-1" => HpNum::from_f64(old.to_f64().ok_or(HpError::Overflow)?.exp_m1())
            .ok_or(HpError::Overflow)?,
        "LN1+X" => HpNum::from_f64(old.to_f64().ok_or(HpError::Overflow)?.ln_1p())
            .ok_or(HpError::Domain)?,
        "OCT" | "DEC" => {
            let x = old.to_f64().ok_or(HpError::Overflow)?;
            if x.fract() != 0. || x.abs() > 9999999999. {
                return Err(HpError::Domain);
            }
            let negative = x < 0.;
            let mut n = x.abs() as u64;
            let converted = if name == "OCT" {
                format!("{n:o}")
                    .parse::<u64>()
                    .map_err(|_| HpError::Overflow)?
            } else {
                let mut value = 0;
                let mut power = 1;
                while n > 0 {
                    let digit = n % 10;
                    if digit > 7 {
                        return Err(HpError::Domain);
                    }
                    value += digit * power;
                    power *= 8;
                    n /= 10;
                }
                value
            };
            HpNum::from_f64(if negative {
                -(converted as f64)
            } else {
                converted as f64
            })
            .ok_or(HpError::Overflow)?
        }
        _ => return Err(HpError::InvalidOp),
    };
    s.stack.lastx = old;
    s.stack.x = value;
    apply_lift_effect(s, LiftEffect::Enable);
    Ok(())
}

fn stats(s: &mut CalcState, name: &str) -> Result<(), HpError> {
    let b = s.sigma_base as usize;
    if b + 5 >= s.regs.len() {
        return Err(HpError::InvalidOp);
    }
    let count = s.regs[b + 5]
        .as_numeric()?
        .to_f64()
        .ok_or(HpError::Domain)?;
    if (["MEAN", "LR", "YHAT", "CORR"].contains(&name) && count <= 0.)
        || (name == "SDEV" && count < 2.)
    {
        return Err(HpError::Domain);
    }
    let mapping = [b + 1, b, b + 5, b + 3, b + 2, b + 4];
    let backup = s.regs.clone();
    let old_stack = s.stack.clone();
    if s.regs.len() < 7 {
        s.regs.resize(7, Default::default());
    }
    for (i, n) in mapping.iter().enumerate() {
        s.regs[i + 1] = backup[*n].clone();
    }
    let op = match name {
        "SIGMA+" => Op::SigmaPlus,
        "SIGMA-" => Op::SigmaMinus,
        "CLSIGMA" => Op::ClSigmaStat,
        "MEAN" => Op::Mean,
        "SDEV" => Op::Sdev,
        "LR" => Op::LR,
        "YHAT" => Op::Yhat,
        _ => Op::Corr,
    };
    let result = ops::dispatch(s, op);
    let values: Vec<_> = (1..=6).map(|i| s.regs[i].clone()).collect();
    s.regs = backup;
    if result.is_ok() {
        for (i, n) in mapping.iter().enumerate() {
            s.regs[*n] = values[i].clone();
        }
    }
    if name == "SIGMA+" || name == "SIGMA-" {
        s.stack.y = old_stack.y;
        s.stack.z = old_stack.z;
        s.stack.t = old_stack.t;
        s.stack.lastx = old_stack.x;
    }
    result
}
