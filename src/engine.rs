use hp41_core::{
    ops::{dispatch, Op},
    CalcState,
};

pub fn hp_key(state: &mut CalcState, key: &str) -> Result<(), String> {
    if key.len() == 1 && (key.as_bytes()[0].is_ascii_digit() || key == ".") {
        if key == "." && state.entry_buf.contains('.') {
            return Ok(());
        }
        if key == "." && state.entry_buf.is_empty() {
            state.entry_buf.push('0');
        }
        if state.entry_buf.len() < 20 {
            state.entry_buf.push_str(key);
        }
        return Ok(());
    }
    if key == "BACK" {
        state.entry_buf.pop();
        return Ok(());
    }
    if key == "EE" {
        if state.entry_buf.is_empty() {
            state.entry_buf.push('1');
        }
        if !state.entry_buf.contains('e') {
            state.entry_buf.push('e');
        }
        return Ok(());
    }
    if key == "+/-" && !state.entry_buf.is_empty() {
        let p = state.entry_buf.find('e').map(|n| n + 1).unwrap_or(0);
        if state.entry_buf[p..].starts_with('-') {
            state.entry_buf.remove(p);
        } else {
            state.entry_buf.insert(p, '-');
        }
        return Ok(());
    }
    let op = match key {
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "/" => Op::Div,
        "ENTER" | "=" => Op::Enter,
        "CLX" | "CE" => {
            state.entry_buf.clear();
            Op::Clx
        }
        "+/-" => Op::Chs,
        "RDN" => Op::Rdn,
        "X<>Y" => Op::XySwap,
        "LASTX" => Op::Lastx,
        "PI" => Op::Pi,
        "SQRT" => Op::Sqrt,
        "SQR" => Op::Sq,
        "1/X" => Op::Recip,
        "^" => Op::YPow,
        "LN" => Op::Ln,
        "LOG" => Op::Log,
        "EXP" => Op::Exp,
        "10^X" => Op::TenPow,
        "SIN" => Op::Sin,
        "COS" => Op::Cos,
        "TAN" => Op::Tan,
        "ASIN" => Op::Asin,
        "ACOS" => Op::Acos,
        "ATAN" => Op::Atan,
        "DEG" => Op::SetDeg,
        "RAD" => Op::SetRad,
        "SIGMA+" => Op::SigmaPlus,
        "SIGMA-" => Op::SigmaMinus,
        "CLSIGMA" => Op::ClSigmaStat,
        "CLR" => {
            state.entry_buf.clear();
            Op::Clx
        }
        _ if key.starts_with("STO ") || key.starts_with("RCL ") => {
            let n: u8 = key[4..]
                .trim()
                .parse()
                .map_err(|_| "Registrador inválido")?;
            if n >= 100 {
                return Err("Esta versão expõe os registradores 00 a 99".into());
            }
            if key.starts_with("STO") {
                Op::StoReg(n)
            } else {
                Op::RclReg(n)
            }
        }
        _ if key.starts_with("FIX ") => {
            Op::FmtFix(key[4..].trim().parse().map_err(|_| "Precisão inválida")?)
        }
        _ => return Err(format!("Comando não implementado: {key}")),
    };
    let previous = state.clone();
    if let Err(e) = dispatch(state, op) {
        *state = previous;
        return Err(e.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp41_core::HpNum;
    #[test]
    fn rpn_and_enter_lift() {
        let mut s = CalcState::new();
        for k in ["2", "ENTER", "3", "+", "4", "*"] {
            hp_key(&mut s, k).unwrap();
        }
        assert_eq!(s.stack.x, HpNum::from(20));
        hp_key(&mut s, "ENTER").unwrap();
        hp_key(&mut s, "2").unwrap();
        hp_key(&mut s, "/").unwrap();
        assert_eq!(s.stack.x, HpNum::from(10));
    }
    #[test]
    fn error_preserves_entry() {
        let mut s = CalcState::new();
        for k in ["8", "ENTER", "0"] {
            hp_key(&mut s, k).unwrap();
        }
        assert!(hp_key(&mut s, "/").is_err());
        assert_eq!(s.entry_buf, "0");
    }
}
