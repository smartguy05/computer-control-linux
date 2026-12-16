//! Exact arithmetic so the model never guesses numbers.
//! Grammar: `+ - * / % ^`, parentheses, unary minus, `pi`, `e`, and functions
//! `sqrt abs ln log sin cos tan round floor ceil` (radians).

use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};

pub struct Calculator;

#[async_trait]
impl Tool for Calculator {
    fn name(&self) -> &'static str {
        "calculator"
    }
    fn usage(&self) -> &'static str {
        r#"evaluate arithmetic exactly. args: {"expression":"(7+8)*9/2"}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let expr = args["expression"]
            .as_str()
            .ok_or_else(|| CoreError::tool("calculator", "missing expression"))?;
        let value = eval(expr).map_err(|e| CoreError::tool("calculator", e))?;
        Ok(ToolOutput {
            message: format!("{expr} = {}", format_number(value)),
            ..Default::default()
        })
    }
}

/// Print integers without a trailing `.0` and trim float noise.
pub fn format_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.10}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Evaluate an expression.
pub fn eval(expr: &str) -> std::result::Result<f64, String> {
    let tokens = lex(expr)?;
    let mut p = Parser {
        tokens: &tokens,
        pos: 0,
    };
    let v = p.expr()?;
    if p.pos != tokens.len() {
        return Err(format!("unexpected `{:?}`", tokens[p.pos]));
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err("result is not a finite number".into())
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
}

fn lex(s: &str) -> std::result::Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            let text: String = chars[start..i].iter().filter(|c| **c != '_').collect();
            out.push(Tok::Num(
                text.parse().map_err(|_| format!("bad number `{text}`"))?,
            ));
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
            out.push(Tok::Ident(
                chars[start..i].iter().collect::<String>().to_lowercase(),
            ));
        } else if "+-*/%^()×÷".contains(c) {
            out.push(Tok::Op(match c {
                '×' => '*',
                '÷' => '/',
                c => c,
            }));
            i += 1;
        } else {
            return Err(format!("unexpected character `{c}`"));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }
    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> std::result::Result<f64, String> {
        let mut v = self.term()?;
        loop {
            if self.eat('+') {
                v += self.term()?;
            } else if self.eat('-') {
                v -= self.term()?;
            } else {
                return Ok(v);
            }
        }
    }
    fn term(&mut self) -> std::result::Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?;
            } else if self.eat('/') {
                let d = self.unary()?;
                if d == 0.0 {
                    return Err("division by zero".into());
                }
                v /= d;
            } else if self.eat('%') {
                v %= self.unary()?;
            } else {
                return Ok(v);
            }
        }
    }
    fn unary(&mut self) -> std::result::Result<f64, String> {
        if self.eat('-') {
            return Ok(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }
    fn power(&mut self) -> std::result::Result<f64, String> {
        let base = self.atom()?;
        if self.eat('^') {
            // Right-associative, and binds tighter than unary minus on the left.
            return Ok(base.powf(self.unary()?));
        }
        Ok(base)
    }
    fn atom(&mut self) -> std::result::Result<f64, String> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.pos += 1;
                let v = self.expr()?;
                if !self.eat(')') {
                    return Err("missing `)`".into());
                }
                Ok(v)
            }
            Some(Tok::Ident(name)) => {
                self.pos += 1;
                match name.as_str() {
                    "pi" => return Ok(std::f64::consts::PI),
                    "e" => return Ok(std::f64::consts::E),
                    _ => {}
                }
                let arg = self.atom()?;
                Ok(match name.as_str() {
                    "sqrt" => arg.sqrt(),
                    "abs" => arg.abs(),
                    "ln" => arg.ln(),
                    "log" => arg.log10(),
                    "sin" => arg.sin(),
                    "cos" => arg.cos(),
                    "tan" => arg.tan(),
                    "round" => arg.round(),
                    "floor" => arg.floor(),
                    "ceil" => arg.ceil(),
                    other => return Err(format!("unknown function `{other}`")),
                })
            }
            other => Err(format!("expected a number, found {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates() {
        assert_eq!(eval("(7+8)*9").unwrap(), 135.0);
        assert_eq!(eval("2^3^2").unwrap(), 512.0);
        assert_eq!(eval("-2^2").unwrap(), -4.0);
        assert_eq!(eval("10 % 4 + 1_000").unwrap(), 1002.0);
        assert!((eval("sqrt(16) + sin(pi/2)").unwrap() - 5.0).abs() < 1e-12);
        assert_eq!(eval("6 × 7 ÷ 2").unwrap(), 21.0);
        assert!(eval("1/0").is_err());
        assert!(eval("2 +").is_err());
        assert!(eval("foo(2)").is_err());
        assert!(eval("(1").is_err());
    }

    #[test]
    fn formats() {
        assert_eq!(format_number(135.0), "135");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(2.5), "2.5");
    }
}
