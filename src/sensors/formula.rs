use crate::model::{CustomSensorDef, SensorKind};
use std::collections::HashMap;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_READ,
};
use windows::core::{PCWSTR, PWSTR};

/// Recursive-descent math expression evaluator for Custom User Sensors.
/// Supports: `+`, `-`, `*`, `/`, unary `-`, `( )`, floating-point literals,
/// sensor IDs (e.g. `gpu0_temp`, `cpu_total_util`), and functions:
/// `min(a,b,...)`, `max(a,b,...)`, `avg(a,b,...)`, `abs(x)`, `clamp(x,lo,hi)`, `round(x)`, `sqrt(x)`.
pub fn evaluate_formula(expr: &str, vars: &HashMap<String, f64>) -> Result<f64, String> {
    let tokens = tokenize(expr)?;
    if tokens.is_empty() {
        return Err("Empty expression".to_string());
    }
    let mut parser = Parser {
        tokens,
        pos: 0,
        vars,
    };
    let val = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(format!("Unexpected token at position {}", parser.pos));
    }
    if !val.is_finite() {
        return Err("Result is NaN/Inf".to_string());
    }
    Ok(val)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => { out.push(Token::Plus); i += 1; }
            '-' => { out.push(Token::Minus); i += 1; }
            '*' => { out.push(Token::Star); i += 1; }
            '/' => { out.push(Token::Slash); i += 1; }
            '(' => { out.push(Token::LParen); i += 1; }
            ')' => { out.push(Token::RParen); i += 1; }
            ',' => { out.push(Token::Comma); i += 1; }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let n: f64 = s.parse().map_err(|_| format!("Invalid number '{s}'"))?;
                out.push(Token::Num(n));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                out.push(Token::Ident(s));
            }
            _ => return Err(format!("Unexpected character '{c}'")),
        }
    }
    Ok(out)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    vars: &'a HashMap<String, f64>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.pos += 1;
                    left += self.parse_term()?;
                }
                Token::Minus => {
                    self.pos += 1;
                    left -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.pos += 1;
                    left *= self.parse_unary()?;
                }
                Token::Slash => {
                    self.pos += 1;
                    let right = self.parse_unary()?;
                    if right.abs() < 1e-12 {
                        return Err("Division by zero".to_string());
                    }
                    left /= right;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Token::Minus) => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            Some(Token::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        let tok = self
            .peek()
            .cloned()
            .ok_or_else(|| "Unexpected end of expression".to_string())?;
        match tok {
            Token::Num(n) => {
                self.pos += 1;
                Ok(n)
            }
            Token::LParen => {
                self.pos += 1;
                let v = self.parse_expr()?;
                if self.peek() != Some(&Token::RParen) {
                    return Err("Missing closing ')'".to_string());
                }
                self.pos += 1;
                Ok(v)
            }
            Token::Ident(name) => {
                self.pos += 1;
                if self.peek() == Some(&Token::LParen) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&Token::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.peek() == Some(&Token::Comma) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.peek() != Some(&Token::RParen) {
                        return Err(format!("Missing ')' in call to {name}"));
                    }
                    self.pos += 1;
                    apply_func(&name, &args)
                } else {
                    self.vars
                        .get(&name)
                        .copied()
                        .ok_or_else(|| format!("Unknown sensor '{name}'"))
                }
            }
            _ => Err(format!("Unexpected token {tok:?}")),
        }
    }
}

fn apply_func(name: &str, args: &[f64]) -> Result<f64, String> {
    if args.is_empty() {
        return Err(format!("Function '{name}' requires at least 1 argument"));
    }
    match name.to_lowercase().as_str() {
        "min" => Ok(args.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" => Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "avg" | "mean" => Ok(args.iter().sum::<f64>() / args.len() as f64),
        "abs" => Ok(args[0].abs()),
        "round" => Ok(args[0].round()),
        "sqrt" => Ok(args[0].max(0.0).sqrt()),
        "clamp" => {
            if args.len() != 3 {
                return Err("clamp(x, lo, hi) takes 3 arguments".to_string());
            }
            Ok(args[0].clamp(args[1], args[2]))
        }
        _ => Err(format!("Unknown function '{name}'")),
    }
}

/// Optional compatibility importer: reads any existing HWiNFO64 Custom User Sensors
/// defined in `HKCU\Software\HWiNFO64\Sensors\Custom` (as documented in Manual §10.3).
pub fn import_hwinfo_registry_custom_sensors() -> Vec<CustomSensorDef> {
    let mut out = Vec::new();
    let root_path: Vec<u16> = "Software\\HWiNFO64\\Sensors\\Custom\0"
        .encode_utf16()
        .collect();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(root_path.as_ptr()), 0, KEY_READ, &mut root).is_err() {
            return out;
        }
        let mut dev_idx = 0u32;
        loop {
            let mut dev_buf = [0u16; 256];
            let mut dev_len = dev_buf.len() as u32;
            if RegEnumKeyExW(
                root,
                dev_idx,
                PWSTR(dev_buf.as_mut_ptr()),
                &mut dev_len,
                None,
                PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            dev_idx += 1;
            let dev_name = String::from_utf16_lossy(&dev_buf[..dev_len as usize]);
            let sub_path: Vec<u16> = format!("Software\\HWiNFO64\\Sensors\\Custom\\{dev_name}\0")
                .encode_utf16()
                .collect();
            let mut dev_key = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub_path.as_ptr()), 0, KEY_READ, &mut dev_key).is_ok() {
                let mut r_idx = 0u32;
                loop {
                    let mut r_buf = [0u16; 256];
                    let mut r_len = r_buf.len() as u32;
                    if RegEnumKeyExW(
                        dev_key,
                        r_idx,
                        PWSTR(r_buf.as_mut_ptr()),
                        &mut r_len,
                        None,
                        PWSTR::null(),
                        None,
                        None,
                    )
                    .is_err()
                    {
                        break;
                    }
                    r_idx += 1;
                    let r_name = String::from_utf16_lossy(&r_buf[..r_len as usize]);
                    let item_path: Vec<u16> = format!(
                        "Software\\HWiNFO64\\Sensors\\Custom\\{dev_name}\\{r_name}\0"
                    )
                    .encode_utf16()
                    .collect();
                    let mut item_key = HKEY::default();
                    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(item_path.as_ptr()), 0, KEY_READ, &mut item_key).is_ok() {
                        let name = read_sz(item_key, "Name").unwrap_or_else(|| r_name.clone());
                        let value = read_sz(item_key, "Value").unwrap_or_default();
                        let unit = read_sz(item_key, "Unit").unwrap_or_default();
                        if !value.is_empty() {
                            let kind = if r_name.starts_with("Temp") {
                                SensorKind::Temperature
                            } else if r_name.starts_with("Volt") {
                                SensorKind::Voltage
                            } else if r_name.starts_with("Fan") {
                                SensorKind::Fan
                            } else if r_name.starts_with("Power") {
                                SensorKind::Power
                            } else if r_name.starts_with("Clock") {
                                SensorKind::Clock
                            } else if r_name.starts_with("Usage") {
                                SensorKind::Usage
                            } else {
                                SensorKind::Other
                            };
                            out.push(CustomSensorDef {
                                id: format!("reg_{}_{}", dev_name.to_lowercase(), r_name.to_lowercase()),
                                name,
                                group_name: format!("Custom ({dev_name})"),
                                unit,
                                kind,
                                expression: value,
                                enabled: true,
                                last_error: None,
                            });
                        }
                        let _ = RegCloseKey(item_key);
                    }
                }
                let _ = RegCloseKey(dev_key);
            }
        }
        let _ = RegCloseKey(root);
    }
    out
}

unsafe fn read_sz(hkey: HKEY, val: &str) -> Option<String> {
    let w: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
    let mut size = 0u32;
    if unsafe { RegQueryValueExW(hkey, PCWSTR(w.as_ptr()), None, None, None, Some(&mut size)) }.is_err()
        || size < 2
    {
        return None;
    }
    let mut buf = vec![0u16; (size as usize + 1) / 2];
    if unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
    }
    .is_ok()
    {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]).trim().to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formula_eval() {
        let mut vars = HashMap::new();
        vars.insert("gpu0_temp".to_string(), 62.5);
        vars.insert("cpu_total_util".to_string(), 24.0);
        vars.insert("gpu0_util".to_string(), 71.0);

        assert!((evaluate_formula("85.0 - gpu0_temp", &vars).unwrap() - 22.5).abs() < 1e-9);
        assert!((evaluate_formula("max(cpu_total_util, gpu0_util)", &vars).unwrap() - 71.0).abs() < 1e-9);
        assert!((evaluate_formula("avg(10, 20, 30) * 2 + 1", &vars).unwrap() - 41.0).abs() < 1e-9);
        assert!((evaluate_formula("clamp(gpu0_temp, 0, 50)", &vars).unwrap() - 50.0).abs() < 1e-9);
    }
}
