//! Simulação comportamental parcial. Não executa microcódigo TMC0501.
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Ti59 {
    pub x: f64,
    pub entry: String,
    values: Vec<f64>,
    operators: Vec<char>,
    pub registers: Vec<f64>,
    pub radians: bool,
    fresh: bool,
}

impl Default for Ti59 {
    fn default() -> Self {
        Self {
            x: 0.0,
            entry: String::new(),
            values: vec![],
            operators: vec![],
            registers: vec![0.0; 100],
            radians: false,
            fresh: true,
        }
    }
}

impl Ti59 {
    pub fn display(&self) -> String {
        if !self.entry.is_empty() {
            self.entry.clone()
        } else {
            format_number(self.x)
        }
    }

    fn value(&self) -> Result<f64, String> {
        if self.entry.is_empty() {
            Ok(self.x)
        } else {
            self.entry.parse().map_err(|_| "Entrada inválida".into())
        }
    }

    fn commit(&mut self) -> Result<(), String> {
        let x = self.value()?;
        if !x.is_finite() {
            return Err("Resultado fora do intervalo".into());
        }
        self.x = x;
        self.entry.clear();
        self.values.push(x);
        Ok(())
    }

    fn reduce(&mut self) -> Result<(), String> {
        let op = self.operators.pop().ok_or("Operador ausente")?;
        let b = self.values.pop().ok_or("Operando ausente")?;
        let a = self.values.pop().ok_or("Operando ausente")?;
        let n = match op {
            '+' => a + b,
            '-' => a - b,
            '*' => a * b,
            '/' if b != 0.0 => a / b,
            '^' => a.powf(b),
            _ => return Err("Divisão por zero ou expressão inválida".into()),
        };
        if !n.is_finite() {
            return Err("Resultado fora do domínio".into());
        }
        self.values.push(n);
        self.x = n;
        Ok(())
    }

    pub fn press(&mut self, key: &str) -> Result<(), String> {
        // Uma tecla inválida não pode destruir a expressão em andamento.
        let previous = self.clone();
        match self.press_inner(key) {
            Ok(()) => Ok(()),
            Err(e) => {
                *self = previous;
                Err(e)
            }
        }
    }

    fn press_inner(&mut self, key: &str) -> Result<(), String> {
        if key.len() == 1 && (key.as_bytes()[0].is_ascii_digit() || key == ".") {
            if self.fresh {
                self.entry.clear();
                self.fresh = false;
            }
            if key == "." && self.entry.contains('.') {
                return Ok(());
            }
            if key == "." && self.entry.is_empty() {
                self.entry.push('0');
            }
            if self.entry.len() < 16 {
                self.entry.push_str(key);
            }
            return Ok(());
        }
        match key {
            "CE" => {
                self.entry.clear();
                self.x = 0.0;
                self.fresh = true;
            }
            "CLR" => {
                let registers = self.registers.clone();
                let radians = self.radians;
                *self = Self::default();
                self.registers = registers;
                self.radians = radians;
            }
            "BACK" => {
                self.entry.pop();
            }
            "EE" => {
                if self.fresh {
                    self.entry = format_number(self.x);
                    self.fresh = false;
                }
                if self.entry.is_empty() {
                    self.entry.push('1');
                }
                if !self.entry.contains('e') {
                    self.entry.push('e');
                }
            }
            "+/-" => {
                if self.entry.contains('e') {
                    let p = self.entry.find('e').unwrap() + 1;
                    if self.entry[p..].starts_with('-') {
                        self.entry.remove(p);
                    } else {
                        self.entry.insert(p, '-');
                    }
                } else if self.entry.is_empty() {
                    self.x = -self.x;
                } else if self.entry.starts_with('-') {
                    self.entry.remove(0);
                } else {
                    self.entry.insert(0, '-');
                }
            }
            "(" => {
                if !self.fresh {
                    return Err("Use um operador antes do parêntese".into());
                }
                self.operators.push('(');
            }
            ")" => {
                if !self.operators.contains(&'(') || self.fresh {
                    return Err("Parênteses incompletos".into());
                }
                self.commit()?;
                while self.operators.last() != Some(&'(') {
                    self.reduce()?;
                }
                self.operators.pop();
                self.x = self.values.pop().ok_or("Expressão vazia")?;
                self.fresh = false;
            }
            "+" | "-" | "*" | "/" | "^" => {
                if self.fresh && !self.operators.is_empty() && self.operators.last() != Some(&'(') {
                    return Err("Falta um número".into());
                }
                self.commit()?;
                let op = key.chars().next().unwrap();
                while let Some(&top) = self.operators.last() {
                    if top == '(' || priority(top) < priority(op) || (top == '^' && op == '^') {
                        break;
                    }
                    self.reduce()?;
                }
                self.operators.push(op);
                self.fresh = true;
            }
            "=" => {
                if self.operators.contains(&'(') {
                    return Err("Feche os parênteses".into());
                }
                if self.fresh && !self.operators.is_empty() {
                    return Err("Falta um número".into());
                }
                self.commit()?;
                while !self.operators.is_empty() {
                    self.reduce()?;
                }
                self.x = self.values.pop().ok_or("Expressão vazia")?;
                self.values.clear();
                self.fresh = true;
            }
            "DEG" => self.radians = false,
            "RAD" => self.radians = true,
            "PI" => {
                self.x = std::f64::consts::PI;
                self.entry.clear();
                self.fresh = false;
            }
            _ if key.starts_with("STO ") || key.starts_with("RCL ") => {
                let n: usize = key[4..]
                    .trim()
                    .parse()
                    .map_err(|_| "Registrador inválido")?;
                if n >= 100 {
                    return Err("Registrador deve estar entre 00 e 99".into());
                }
                if key.starts_with("STO") {
                    self.registers[n] = self.value()?;
                } else {
                    self.x = self.registers[n];
                    self.entry.clear();
                    self.fresh = false;
                }
            }
            _ => {
                let x = self.value()?;
                let angle = if self.radians { x } else { x.to_radians() };
                let n = match key {
                    "SIN" => angle.sin(),
                    "COS" => angle.cos(),
                    "TAN" => angle.tan(),
                    "ASIN" => {
                        let n = x.asin();
                        if self.radians {
                            n
                        } else {
                            n.to_degrees()
                        }
                    }
                    "ACOS" => {
                        let n = x.acos();
                        if self.radians {
                            n
                        } else {
                            n.to_degrees()
                        }
                    }
                    "ATAN" => {
                        let n = x.atan();
                        if self.radians {
                            n
                        } else {
                            n.to_degrees()
                        }
                    }
                    "SQRT" => x.sqrt(),
                    "SQR" => x * x,
                    "1/X" => 1.0 / x,
                    "LN" => x.ln(),
                    "LOG" => x.log10(),
                    "EXP" => x.exp(),
                    "10^X" => 10f64.powf(x),
                    _ => return Err(format!("Tecla não implementada: {key}")),
                };
                if !n.is_finite() {
                    return Err("Resultado fora do domínio".into());
                }
                self.x = n;
                self.entry.clear();
                self.fresh = false;
            }
        }
        Ok(())
    }
}

fn priority(op: char) -> u8 {
    match op {
        '+' | '-' => 1,
        '*' | '/' => 2,
        '^' => 3,
        _ => 0,
    }
}
pub fn format_number(x: f64) -> String {
    if x != 0.0 && !(1e-8..1e10).contains(&x.abs()) {
        format!("{x:.7e}")
    } else {
        let s = format!("{x:.9}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn calc(keys: &[&str]) -> Ti59 {
        let mut t = Ti59::default();
        for k in keys {
            t.press(k).unwrap();
        }
        t
    }
    #[test]
    fn precedence() {
        assert_eq!(calc(&["2", "+", "3", "*", "4", "="]).x, 14.0);
    }
    #[test]
    fn parentheses() {
        assert_eq!(calc(&["(", "2", "+", "3", ")", "*", "4", "="]).x, 20.0);
    }
    #[test]
    fn nested_parentheses() {
        assert_eq!(
            calc(&["2", "*", "(", "3", "+", "(", "4", "-", "1", ")", ")", "="]).x,
            12.0
        );
    }
    #[test]
    fn domain_error_preserves_expression() {
        let mut t = calc(&["8", "/", "0"]);
        assert!(t.press("=").is_err());
        t.press("CE").unwrap();
        t.press("2").unwrap();
        t.press("=").unwrap();
        assert_eq!(t.x, 4.0);
    }
    #[test]
    fn memory_and_degrees() {
        let mut t = calc(&["3", "0", "SIN", "STO 01", "CLR", "RCL 01"]);
        assert!((t.x - 0.5).abs() < 1e-12);
        assert!(t.press("STO 100").is_err());
    }
    #[test]
    fn negative_exponent() {
        assert_eq!(calc(&["2", "EE", "+/-", "3", "="]).x, 0.002);
    }
}
