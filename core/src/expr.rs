//! Expression and operand parser for all dialects.

use crate::ast::*;
use crate::enc;

pub struct P<'a> {
    pub s: &'a [char],
    pub i: usize,
    pub d: Dialect,
    pub enc: Enc,
}

type R<T> = Result<T, String>;

pub fn is_id_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}
pub fn is_id(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Parse a whole string as one expression.
pub fn parse_all(s: &str, d: Dialect, enc: Enc) -> R<Expr> {
    let v: Vec<char> = s.chars().collect();
    let mut p = P::new(&v, d, enc);
    let e = p.expr()?;
    p.ws();
    if p.i < v.len() {
        return Err(format!("'{}'", p.rest()));
    }
    Ok(e)
}

impl<'a> P<'a> {
    pub fn new(s: &'a [char], d: Dialect, enc: Enc) -> P<'a> {
        P { s, i: 0, d, enc }
    }
    pub fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    pub fn peek(&self) -> char {
        self.at(0)
    }
    pub fn at(&self, o: usize) -> char {
        self.s.get(self.i + o).copied().unwrap_or('\0')
    }
    pub fn rest(&self) -> String {
        self.s[self.i.min(self.s.len())..].iter().collect()
    }
    pub fn starts(&self, t: &str) -> bool {
        t.chars().enumerate().all(|(k, c)| self.at(k) == c)
    }
    pub fn eat(&mut self, c: char) -> bool {
        self.ws();
        if self.peek() == c {
            self.i += 1;
            true
        } else {
            false
        }
    }
    pub fn end(&mut self) -> bool {
        self.ws();
        self.i >= self.s.len()
    }
    pub fn ident(&mut self) -> String {
        let st = self.i;
        if is_id_start(self.peek()) {
            while is_id(self.peek()) {
                self.i += 1;
            }
        }
        self.s[st..self.i].iter().collect()
    }

    pub fn expr(&mut self) -> R<Expr> {
        self.tern()
    }

    fn tern(&mut self) -> R<Expr> {
        let c = self.binary(0)?;
        self.ws();
        if self.d != Dialect::Acme && self.peek() == '?' {
            self.i += 1;
            let a = self.tern()?;
            if !self.eat(':') {
                return Err("':'".into());
            }
            let b = self.tern()?;
            return Ok(Expr::Tern(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }

    fn prec(&self, op: BinOp) -> u8 {
        use BinOp::*;
        let acme = self.d == Dialect::Acme;
        // Kick Assembler: like Java, == binds tighter than &
        if self.d == Dialect::Kick {
            match op {
                Lt | Le | Gt | Ge => return 8,
                Eq | Ne => return 7,
                _ => {}
            }
        }
        match op {
            Pow => 13,
            Mul | Div | IDiv | Mod => 11,
            Add | Sub => 10,
            Shl | Shr | Lshr | Concat => 9,
            Lt | Le | Gt | Ge => {
                if acme {
                    7
                } else {
                    3
                }
            }
            Ne => {
                if acme {
                    6
                } else {
                    3
                }
            }
            Eq => {
                if acme {
                    5
                } else {
                    3
                }
            }
            And => {
                if acme {
                    4
                } else {
                    6
                }
            }
            Xor => {
                if acme {
                    3
                } else {
                    5
                }
            }
            Or => {
                if acme {
                    2
                } else {
                    4
                }
            }
            LAnd => 2,
            LOr => 1,
        }
    }

    /// Operator at the current position with its length.
    fn op(&mut self) -> Option<(BinOp, usize)> {
        use BinOp::*;
        self.ws();
        let c = self.peek();
        let n = self.at(1);
        let r = match c {
            '*' if n == '*' && self.d == Dialect::Tass => (Pow, 2),
            '*' => (Mul, 1),
            '/' => (Div, 1),
            '%' => (Mod, 1),
            // x++ inside a calculation is not supported
            '+' | '-' if n == c && self.d == Dialect::Kick => return None,
            '+' => (Add, 1),
            '-' => (Sub, 1),
            '<' if n == '<' => (Shl, 2),
            '>' if n == '>' && self.at(2) == '>' => (Lshr, 3),
            '>' if n == '>' => (Shr, 2),
            '<' if n == '=' => (Le, 2),
            '>' if n == '=' => (Ge, 2),
            '<' if n == '>' => (Ne, 2),
            '>' if n == '<' && self.d == Dialect::Acme => (Ne, 2),
            '<' if n == '?' && self.d == Dialect::Tass => return None,
            '>' if n == '?' && self.d == Dialect::Tass => return None,
            '<' => (Lt, 1),
            '>' => (Gt, 1),
            '=' if n == '=' => (Eq, 2),
            '=' if self.d != Dialect::Kick => (Eq, 1),
            '!' if n == '=' => (Ne, 2),
            '&' if n == '&' && self.d != Dialect::Acme => (LAnd, 2),
            '|' if n == '|' && self.d != Dialect::Acme => (LOr, 2),
            '&' => (And, 1),
            '|' => (Or, 1),
            '^' if self.d == Dialect::Acme => (Pow, 1),
            '^' if n == '^' => return None,
            '^' => (Xor, 1),
            '.' if n == '.' && self.d == Dialect::Tass => (Concat, 2),
            _ if self.d == Dialect::Acme && c.is_ascii_alphabetic() => {
                let mut k = 0;
                while is_id(self.at(k)) {
                    k += 1;
                }
                let w: String = self.s[self.i..self.i + k]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                let o = match w.as_str() {
                    "xor" | "eor" => Xor,
                    "mod" => Mod,
                    "div" => IDiv,
                    "and" => And,
                    "or" => Or,
                    "asl" | "lsl" => Shl,
                    "asr" => Shr,
                    "lsr" => Lshr,
                    _ => return None,
                };
                (o, k)
            }
            _ => return None,
        };
        Some(r)
    }

    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            self.ws();
            if self.d == Dialect::Tass && (self.starts("<?") || self.starts(">?")) && min <= 7 {
                let f = if self.peek() == '<' { "min" } else { "max" };
                self.i += 2;
                let r = self.binary(8)?;
                l = Expr::Call(f.into(), vec![l, r]);
                continue;
            }
            let Some((op, len)) = self.op() else { break };
            let p = self.prec(op);
            if p < min {
                break;
            }
            self.i += len;
            let r = if op == BinOp::Pow {
                self.binary(p)?
            } else {
                self.binary(p + 1)?
            };
            l = Expr::bin(op, l, r);
        }
        Ok(l)
    }

    fn operand_follows(&self, k: usize) -> bool {
        let mut k = k;
        let direct = !self.at(k).is_whitespace();
        while self.at(k).is_whitespace() {
            k += 1;
        }
        let c = self.at(k);
        if c.is_alphanumeric() || matches!(c, '$' | '(' | '[' | '_' | '@' | '"' | '\'' | '\\') {
            if self.d == Dialect::Acme && !direct {
                // "- AND 3": word operator
                let mut j = k;
                while is_id(self.at(j)) {
                    j += 1;
                }
                let w: String = self.s
                    [(self.i + k).min(self.s.len())..(self.i + j).min(self.s.len())]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                if matches!(
                    w.as_str(),
                    "xor" | "eor" | "mod" | "div" | "and" | "or" | "asl" | "lsl" | "asr" | "lsr"
                ) {
                    return false;
                }
            }
            return true;
        }
        match c {
            '.' => self.at(k + 1).is_alphanumeric() || self.at(k + 1) == '_',
            '%' | '<' | '>' | '*' | '!' | '~' | '-' | '+' | '&' => direct,
            _ => false,
        }
    }

    fn unary(&mut self) -> R<Expr> {
        self.ws();
        let c = self.peek();
        let d = self.d;
        // anonymous labels
        if (c == '+' || c == '-') && d != Dialect::Kick {
            let mut k = 0;
            while self.at(k) == c {
                k += 1;
            }
            if !self.operand_follows(k) {
                self.i += k;
                let name = if d == Dialect::Acme {
                    c.to_string().repeat(k)
                } else {
                    String::new()
                };
                let count = if d == Dialect::Acme { 1 } else { k };
                return Ok(Expr::Anon {
                    name,
                    plus: c == '+',
                    count,
                    id: None,
                });
            }
        }
        if c == '!' && d == Dialect::Kick {
            let mut k = 1;
            if is_id_start(self.at(1)) {
                while is_id(self.at(k)) {
                    k += 1;
                }
            }
            let name: String = self.s[self.i + 1..self.i + k].iter().collect();
            let sg = self.at(k);
            if sg == '+' || sg == '-' {
                let mut n = 0;
                while self.at(k + n) == sg {
                    n += 1;
                }
                if name.is_empty()
                    || !self.operand_follows(k + n)
                    || self.at(k + n).is_whitespace()
                    || n > 1
                {
                    self.i += k + n;
                    return Ok(Expr::Anon {
                        name,
                        plus: sg == '+',
                        count: n,
                        id: None,
                    });
                }
            }
        }
        match c {
            '-' => {
                self.i += 1;
                Ok(Expr::un(UnOp::Neg, self.binary(12)?))
            }
            '+' => {
                self.i += 1;
                self.binary(12)
            }
            '!' => {
                self.i += 1;
                let op = if d == Dialect::Acme {
                    UnOp::Not
                } else {
                    UnOp::LNot
                };
                Ok(Expr::un(op, self.binary(12)?))
            }
            '~' => {
                self.i += 1;
                Ok(Expr::un(UnOp::Not, self.binary(12)?))
            }
            '<' | '>' if d == Dialect::Tass && self.at(1) == if c == '<' { '>' } else { '<' } => {
                self.i += 2;
                let e = self.binary(4)?;
                if c == '<' {
                    Ok(Expr::bin(
                        BinOp::And,
                        Expr::Paren(Box::new(e)),
                        Expr::hex(0xffff),
                    ))
                } else {
                    let p = Box::new(Expr::Paren(Box::new(e)));
                    let sw = Expr::bin(
                        BinOp::Mul,
                        Expr::Paren(Box::new(Expr::Un(UnOp::Lo, p.clone()))),
                        Expr::int(256),
                    );
                    Ok(Expr::bin(
                        BinOp::Add,
                        sw,
                        Expr::Paren(Box::new(Expr::Un(UnOp::Hi, p))),
                    ))
                }
            }
            '<' | '>' | '`' => {
                let op = match c {
                    '<' => UnOp::Lo,
                    '>' => UnOp::Hi,
                    _ => UnOp::Bank,
                };
                self.i += 1;
                let min = match d {
                    Dialect::Acme => 9,
                    _ => 4,
                };
                let e = self.binary(min)?;
                Ok(Expr::un(op, e))
            }
            '^' => {
                self.i += 1;
                if d == Dialect::Tass {
                    let e = self.binary(4)?;
                    Ok(Expr::Call("decstr".into(), vec![e]))
                } else {
                    Ok(Expr::un(UnOp::Bank, self.binary(9)?))
                }
            }
            _ => {
                if d == Dialect::Acme
                    && (self.starts("not") || self.starts("NOT"))
                    && !is_id(self.at(3))
                {
                    self.i += 3;
                    return Ok(Expr::un(UnOp::Not, self.binary(12)?));
                }
                let mut e = self.primary()?;
                loop {
                    if self.peek() == '[' && d != Dialect::Kick {
                        self.i += 1;
                        let ix = self.expr()?;
                        if !self.eat(']') {
                            return Err("']'".into());
                        }
                        e = Expr::Index(Box::new(e), Box::new(ix));
                    } else if self.peek() == '.' && is_id_start(self.at(1)) && d != Dialect::Acme {
                        self.i += 1;
                        let n = self.ident();
                        if self.peek() == '(' {
                            let a = self.args()?;
                            e = Expr::Method(Box::new(e), n, a);
                        } else {
                            return Err(format!(".{}", n));
                        }
                    } else {
                        break;
                    }
                }
                Ok(e)
            }
        }
    }

    pub fn args(&mut self) -> R<Vec<Expr>> {
        self.ws();
        self.i += 1; // (
        let mut v = vec![];
        if self.eat(')') {
            return Ok(v);
        }
        loop {
            v.push(self.expr()?);
            if self.eat(',') || (self.d == Dialect::Kick && self.eat(';')) {
                continue;
            }
            if self.eat(')') {
                return Ok(v);
            }
            return Err(format!("')' … {}", self.rest()));
        }
    }

    fn number(&mut self) -> R<Expr> {
        let c = self.peek();
        let radix = |p: &mut Self, r: u32, k: NumKind| -> R<Expr> {
            let mut t = String::new();
            while p.peek().is_digit(r)
                || (k == NumKind::Bin
                    && p.d == Dialect::Acme
                    && (p.peek() == '.' || p.peek() == '#'))
            {
                t.push(match p.peek() {
                    '.' => '0',
                    '#' => '1',
                    c => c,
                });
                p.i += 1;
            }
            let v = i64::from_str_radix(&t, r).map_err(|_| format!("{}", t))?;
            Ok(if r == 8 {
                Expr::int(v)
            } else {
                Expr::Num {
                    v: v as f64,
                    digits: t,
                    kind: k,
                }
            })
        };
        match c {
            '$' => {
                self.i += 1;
                radix(self, 16, NumKind::Hex)
            }
            '%' => {
                self.i += 1;
                radix(self, 2, NumKind::Bin)
            }
            '&' if self.d == Dialect::Acme => {
                self.i += 1;
                radix(self, 8, NumKind::Dec)
            }
            '0' if self.at(1) == 'x' && self.at(2).is_ascii_hexdigit() => {
                self.i += 2;
                radix(self, 16, NumKind::Hex)
            }
            '0' if self.at(1) == 'b' && matches!(self.at(2), '0' | '1') => {
                self.i += 2;
                radix(self, 2, NumKind::Bin)
            }
            _ => {
                let st = self.i;
                while self.peek().is_ascii_digit() {
                    self.i += 1;
                }
                let mut fl = false;
                if self.peek() == '.' && self.at(1).is_ascii_digit() {
                    fl = true;
                    self.i += 1;
                    while self.peek().is_ascii_digit() {
                        self.i += 1;
                    }
                } else if self.peek() == '.' && self.d == Dialect::Acme && !is_id_start(self.at(1))
                {
                    fl = true;
                    self.i += 1;
                }
                if matches!(self.peek(), 'e' | 'E')
                    && self.d != Dialect::Acme
                    && (self.at(1).is_ascii_digit()
                        || (matches!(self.at(1), '+' | '-') && self.at(2).is_ascii_digit()))
                {
                    fl = true;
                    self.i += 2;
                    while self.peek().is_ascii_digit() {
                        self.i += 1;
                    }
                }
                let t: String = self.s[st..self.i].iter().collect();
                if is_id_start(self.peek()) {
                    return Err(self.rest());
                }
                let v: f64 = t.parse().map_err(|_| t.clone())?;
                let t = if t.ends_with('.') {
                    format!("{}0", t)
                } else {
                    t
                };
                Ok(Expr::Num {
                    v,
                    digits: t,
                    kind: if fl { NumKind::Float } else { NumKind::Dec },
                })
            }
        }
    }

    /// Quoted string or character at the current position.
    pub fn string(&mut self) -> R<(String, char)> {
        let q = self.peek();
        self.i += 1;
        let mut t = String::new();
        loop {
            if self.i >= self.s.len() {
                return Err("\" …".into());
            }
            let c = self.peek();
            if c == q {
                if self.d == Dialect::Tass && self.at(1) == q {
                    t.push(q);
                    self.i += 2;
                    continue;
                }
                self.i += 1;
                return Ok((t, q));
            }
            if c == '\\' && self.d == Dialect::Acme {
                self.i += 1;
                t.push(match self.peek() {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0' => '\0',
                    x => x,
                });
                self.i += 1;
                continue;
            }
            t.push(c);
            self.i += 1;
        }
    }

    fn chr(&self, c: char) -> Expr {
        Expr::Chr {
            c,
            code: enc::code(self.enc, c),
        }
    }

    fn primary(&mut self) -> R<Expr> {
        self.ws();
        let c = self.peek();
        let d = self.d;
        match c {
            '\0' => Err("…".into()),
            '*' => {
                self.i += 1;
                Ok(Expr::Pc)
            }
            '$' | '%' | '0'..='9' => self.number(),
            '&' if d == Dialect::Acme => self.number(),
            '.' if self.at(1).is_ascii_digit() => {
                let st = self.i;
                self.i += 1;
                while self.peek().is_ascii_digit() {
                    self.i += 1;
                }
                let t = format!("0{}", self.s[st..self.i].iter().collect::<String>());
                Ok(Expr::Num {
                    v: t.parse().unwrap_or(0.0),
                    digits: t,
                    kind: NumKind::Float,
                })
            }
            '(' => {
                self.i += 1;
                let e = self.expr()?;
                if d == Dialect::Tass && self.eat(',') {
                    let mut v = vec![e];
                    while !self.eat(')') {
                        v.push(self.expr()?);
                        if !self.eat(',') {
                            if self.eat(')') {
                                break;
                            }
                            return Err("')'".into());
                        }
                    }
                    return Ok(Expr::List(v));
                }
                if !self.eat(')') {
                    return Err(format!("')' … {}", self.rest()));
                }
                Ok(Expr::Paren(Box::new(e)))
            }
            '[' => {
                self.i += 1;
                let mut v = vec![];
                if !self.eat(']') {
                    loop {
                        v.push(self.expr()?);
                        if self.eat(',') {
                            continue;
                        }
                        if self.eat(']') {
                            break;
                        }
                        return Err("']'".into());
                    }
                }
                if d == Dialect::Kick && v.len() == 1 {
                    return Ok(Expr::Paren(Box::new(v.pop().unwrap())));
                }
                Ok(Expr::List(v))
            }
            '"' | '\'' => {
                let (t, q) = self.string()?;
                let n = t.chars().count();
                if n == 1 && (q == '\'' || d != Dialect::Kick) {
                    return Ok(self.chr(t.chars().next().unwrap()));
                }
                Ok(Expr::Str(t))
            }
            '@' if d == Dialect::Kick && self.at(1) == '"' => {
                self.i += 2;
                let mut t = String::new();
                loop {
                    let c = self.peek();
                    self.i += 1;
                    match c {
                        '\0' => return Err("\"".into()),
                        '"' => break,
                        '\\' => {
                            let e = self.peek();
                            self.i += 1;
                            match e {
                                'n' => t.push('\n'),
                                'r' => t.push('\r'),
                                't' => t.push('\t'),
                                'b' => t.push('\u{8}'),
                                'f' => t.push('\u{c}'),
                                '$' => {
                                    let h: String = [self.at(0), self.at(1)].iter().collect();
                                    self.i += 2;
                                    // raw byte: kept as a private-use character
                                    let b = u32::from_str_radix(&h, 16).map_err(|_| h.clone())?;
                                    t.push(char::from_u32(0xE000 + b).unwrap());
                                }
                                x => t.push(x),
                            }
                        }
                        c => t.push(c),
                    }
                }
                Ok(Expr::Str(t))
            }
            '@' if is_id_start(self.at(1)) && d != Dialect::Tass => {
                self.i += 1;
                let n = self.ident();
                if self.peek() == '(' && d == Dialect::Kick {
                    let a = self.args()?;
                    return Ok(Expr::Call(n, a));
                }
                Ok(Expr::sym(&format!("@{}", n)))
            }
            '.' if d == Dialect::Acme && is_id_start(self.at(1)) => {
                self.i += 1;
                let n = self.ident();
                Ok(Expr::sym(&format!(".{}", n)))
            }
            '\\' if d == Dialect::Tass => {
                self.i += 1;
                let br = self.peek() == '{';
                if br {
                    self.i += 1;
                }
                let st = self.i;
                while is_id(self.peek()) {
                    self.i += 1;
                }
                let n: String = self.s[st..self.i].iter().collect();
                if br && !self.eat('}') || n.is_empty() {
                    return Err(format!("\\{}", n));
                }
                Ok(Expr::sym(&format!("\\{}", n)))
            }
            _ if is_id_start(c) => {
                // text prefixes of 64tass: x"00ff", n"..", ...
                if d == Dialect::Tass && matches!(self.at(1), '"' | '\'') {
                    self.i += 1;
                    let (t, _) = self.string()?;
                    return match c {
                        'x' => {
                            let h: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
                            let mut v = vec![];
                            for p in h.chunks(2) {
                                let s: String = p.iter().collect();
                                v.push(Expr::hex(
                                    i64::from_str_radix(&s, 16).map_err(|_| s.clone())?,
                                ));
                            }
                            Ok(Expr::List(v))
                        }
                        'n' => Ok(Expr::Call("nullstr".into(), vec![Expr::Str(t)])),
                        _ => Err(format!("{}\"…\"", c)),
                    };
                }
                let mut n = self.ident();
                if d != Dialect::Acme {
                    while self.peek() == '.' && is_id_start(self.at(1)) {
                        let save = self.i;
                        self.i += 1;
                        let m = self.ident();
                        if self.peek() == '(' {
                            let a = self.args()?;
                            return Ok(Expr::Method(
                                Box::new(Expr::Sym { name: n, id: None }),
                                m,
                                a,
                            ));
                        }
                        let _ = save;
                        n.push('.');
                        n.push_str(&m);
                    }
                }
                if self.peek() == '(' {
                    let a = self.args()?;
                    return Ok(Expr::Call(n, a));
                }
                Ok(Expr::Sym { name: n, id: None })
            }
            _ => Err(format!("'{}'", self.rest())),
        }
    }

    /// Does the parenthesis at the current position close at the end of the
    /// operand (or directly before `,y`)? Then it is an indirect mode.
    fn paren_span(&self) -> Option<usize> {
        let mut depth = 0;
        let mut k = self.i;
        while k < self.s.len() {
            match self.s[k] {
                '\'' if self.s.get(k + 2) == Some(&'\'') => k += 2,
                '"' => {
                    k += 1;
                    while k < self.s.len() && self.s[k] != '"' {
                        k += 1;
                    }
                }
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
            k += 1;
        }
        None
    }

    fn index_reg(&mut self) -> Option<char> {
        let save = self.i;
        if self.eat(',') {
            self.ws();
            let c = self.peek().to_ascii_lowercase();
            if (c == 'x' || c == 'y') && !is_id(self.at(1)) {
                self.i += 1;
                return Some(c);
            }
        }
        self.i = save;
        None
    }

    /// Operand of an instruction. Stops at the end or at `:` (pseudo commands).
    pub fn operand(&mut self) -> R<(Mode, Force)> {
        self.ws();
        let mut force = Force::No;
        if self.end() {
            return Ok((Mode::None, force));
        }
        if self.d == Dialect::Tass && self.peek() == '@' {
            match self.at(1).to_ascii_lowercase() {
                'b' => force = Force::Zp,
                'w' => force = Force::Abs,
                _ => return Err(self.rest()),
            }
            self.i += 2;
            self.ws();
        }
        if self.peek() == '#' {
            self.i += 1;
            return Ok((Mode::Imm(self.expr()?), force));
        }
        if self.peek() == '(' {
            if let Some(close) = self.paren_span() {
                let mut k = close + 1;
                while k < self.s.len() && self.s[k].is_whitespace() {
                    k += 1;
                }
                let next = self.s.get(k).copied().unwrap_or('\0');
                if next == '\0' || next == ',' || next == ':' && self.d == Dialect::Kick {
                    self.i += 1;
                    let e = self.expr()?;
                    if let Some(r) = self.index_reg() {
                        if r != 'x' || !self.eat(')') {
                            return Err(self.rest());
                        }
                        return Ok((Mode::IndX(e), force));
                    }
                    if !self.eat(')') {
                        return Err(self.rest());
                    }
                    return match self.index_reg() {
                        Some('y') => Ok((Mode::IndY(e), force)),
                        Some(_) => Err("(…),x".into()),
                        None => Ok((Mode::Ind(e), force)),
                    };
                }
            }
        }
        let e = self.expr()?;
        match self.index_reg() {
            Some('x') => Ok((Mode::AddrX(e), force)),
            Some(_) => Ok((Mode::AddrY(e), force)),
            None => {
                if self.eat(',') {
                    let t = self.expr()?;
                    return Ok((Mode::Two(e, t), force));
                }
                if let Expr::Sym { name, .. } = &e {
                    if name.eq_ignore_ascii_case("a") && self.d == Dialect::Tass {
                        return Ok((Mode::None, force));
                    }
                }
                Ok((Mode::Addr(e), force))
            }
        }
    }
}
