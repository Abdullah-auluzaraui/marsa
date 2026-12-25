//! The calculator inside search: `2*(3+4)`, `sqrt(2)`, `15% of 80`.

pub fn eval(src: &str) -> Option<f64> {
    let s = thousands(&crate::i18n::plain(src));
    if not_a_sum(&s) {
        return None;
    }
    let s = s.trim().trim_end_matches('=').replace(',', ".").replace('×', "*").replace('÷', "/").replace(" of ", "*").replace(" z ", "*").replace(" من ", "*");
    if !s.chars().any(|c| c.is_ascii_digit()) && !s.contains("pi") {
        return None;
    }
    // A bare number is not a calculation.
    if s.parse::<f64>().is_ok() {
        return None;
    }
    let mut p = P { c: s.chars().filter(|c| !c.is_whitespace()).collect(), i: 0, depth: 0 };
    let v = p.sum()?;
    (p.i == p.c.len() && v.is_finite()).then_some(v)
}

/// "1,500" is one and a half thousand, except in Polish.
fn thousands(s: &str) -> String {
    if crate::i18n::polish() {
        return s.into();
    }
    let c: Vec<char> = s.chars().collect();
    let run = |it: &mut dyn Iterator<Item = &char>| it.take_while(|c| c.is_ascii_digit()).count();
    let groups = |i: usize| c[i] == ',' && run(&mut c[i + 1..].iter()) == 3 && (1..=3).contains(&run(&mut c[..i].iter().rev())) && !(c[i - 1] == '0' && run(&mut c[..i].iter().rev()) == 1);
    (0..c.len()).filter(|&i| !groups(i)).map(|i| c[i]).collect()
}
/// Dates and phone numbers look like subtraction.
fn not_a_sum(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split(['-', '/']).collect();
    let digits = parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let year = |p: &str| p.len() == 4 && (p.starts_with("19") || p.starts_with("20"));
    digits && parts.len() > 1 && (parts.iter().any(|p| p.len() > 1 && p.starts_with('0')) || parts.len() == 3 && (year(parts[0]) || year(parts[2])))
}

pub fn show(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{v:.10}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

struct P {
    c: Vec<char>,
    i: usize,
    depth: u32,
}

impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        let ok = self.peek() == Some(c);
        self.i += ok as usize;
        ok
    }
    fn sum(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.part_of(v)?
            } else if self.eat('-') {
                v -= self.part_of(v)?
            } else {
                self.depth -= 1;
                return Some(v);
            }
        }
    }
    /// In "200 + 15%" the percent is of the 200.
    fn part_of(&mut self, whole: f64) -> Option<f64> {
        let s = self.i;
        let v = self.product()?;
        let percent = self.c[s..self.i].split_last().is_some_and(|(l, n)| *l == '%' && n.iter().all(|c| c.is_ascii_digit() || *c == '.'));
        Some(if percent { whole * v } else { v })
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?
            } else if self.eat('/') {
                v /= self.unary()?
            } else if self.peek() == Some('(') {
                v *= self.unary()?
            } else {
                return Some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<f64> {
        let mut neg = false;
        while let Some(c @ ('-' | '+')) = self.peek() {
            neg ^= c == '-';
            self.i += 1;
        }
        let v = self.power()?;
        Some(if neg { -v } else { v })
    }
    fn power(&mut self) -> Option<f64> {
        let mut b = self.atom()?;
        while self.eat('%') {
            b /= 100.0;
        }
        if self.eat('^') {
            self.depth += 1;
            if self.depth > 64 {
                return None;
            }
            b = b.powf(self.unary()?);
            self.depth -= 1;
        }
        Some(b)
    }
    fn atom(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.sum()?;
            return self.eat(')').then_some(v);
        }
        let s = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.i += 1;
        }
        if self.i > s {
            return self.c[s..self.i].iter().collect::<String>().parse().ok();
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let name: String = self.c[s..self.i].iter().collect();
        match name.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            _ => {}
        }
        if !self.eat('(') {
            return None;
        }
        let v = self.sum()?;
        if !self.eat(')') {
            return None;
        }
        Some(match name.as_str() {
            "sqrt" => v.sqrt(),
            "sin" => v.sin(),
            "cos" => v.cos(),
            "tan" => v.tan(),
            "ln" => v.ln(),
            "log" => v.log10(),
            "abs" => v.abs(),
            "round" => v.round(),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let ok = |s: &str, v: &str| assert_eq!(eval(s).map(show).as_deref(), Some(v), "{s}");
        ok("2*(3+4)", "14");
        ok("2+3*4-1", "13");
        ok("-2^2", "-4");
        ok("15% of 80", "12");
        ok("1,5 * 2", "3");
        ok("0.1+0.2", "0.3");
        ok("sqrt(2)*10", "14.1421356237");
        ok("2(3)", "6");
        for bad in ["42", "disc", "3+", "1/0", "c++", "2026-", "x64"] {
            assert_eq!(eval(bad), None, "{bad}");
        }
        assert_eq!(eval(&"(".repeat(100_000)), None);
        assert_eq!(eval(&"2^".repeat(100_000)), None);
        ok("2^3^2", "512");
        ok("١٢ × ٣", "36");
        ok("18% من 240", "43.2");
        ok("200 + 15%", "230");
        ok("1,500 / 4", "375");
        ok("0,125*2", "0.25");
        ok("10-2-3", "5");
        for bad in ["2026-12-25", "25/12/2026", "055-123-4567", "7-zip", "٢٤٠"] {
            assert_eq!(eval(bad), None, "{bad}");
        }
    }
}
