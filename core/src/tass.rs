//! 64tass source parser (line based).

use crate::acme::named;
use crate::ast::*;
use crate::expr::*;
use crate::ops;
use crate::parse::*;

struct Line {
    no: usize,
    code: String,
    com: Option<Comment>,
}

pub struct T<'p, 'a> {
    pr: &'p mut Project<'a>,
    lines: Vec<Line>,
    pos: usize,
    file: usize,
    stop: bool,
}

/// End of a block: directive, its argument and the closing comment.
struct End {
    name: String,
    arg: String,
    com: Option<Comment>,
    line: usize,
}

pub fn parse(pr: &mut Project, file: usize, text: &str) -> Vec<Stmt> {
    let mut lines = vec![];
    for (n, l) in text.lines().enumerate() {
        let l = l.trim_end();
        let mut q: Option<char> = None;
        let mut cut = None;
        for (i, c) in l.char_indices() {
            match q {
                Some(k) => {
                    if c == k {
                        q = None
                    }
                }
                None => match c {
                    '"' | '\'' => q = Some(c),
                    ';' => {
                        cut = Some(i);
                        break;
                    }
                    _ => {}
                },
            }
        }
        let (code, com) = match cut {
            Some(i) => (
                l[..i].trim_end().to_string(),
                Some(Comment {
                    col: column(&l[..i]),
                    text: l[i + 1..].to_string(),
                }),
            ),
            None => (l.to_string(), None),
        };
        // macro names are needed for calls without '#'
        let mut w = code.split_whitespace();
        if let (Some(a), Some(b)) = (w.next(), w.next()) {
            if [".macro", ".segment"].contains(&b.to_ascii_lowercase().as_str()) {
                pr.tass_macros.insert(a.trim_end_matches(':').to_string());
            }
        }
        lines.push(Line {
            no: n + 1,
            code,
            com,
        });
    }
    let mut t = T {
        pr,
        lines,
        pos: 0,
        file,
        stop: false,
    };
    let mut out = vec![];
    while !t.stop && t.pos < t.lines.len() {
        if let Some(e) = t.block(&mut out, &[]) {
            out.push(t.stmt(
                e.line,
                "",
                vec![],
                raw(
                    &format!(".{}", e.name),
                    "Blockende ohne Anfang",
                    "End of block without a start",
                ),
            ));
        }
    }
    out
}

const ENDS: &[&str] = &[
    "endm",
    "endmacro",
    "endsegment",
    "fi",
    "endif",
    "else",
    "elsif",
    "elif",
    "next",
    "endfor",
    "endrept",
    "endwhile",
    "bend",
    "endblock",
    "pend",
    "endproc",
    "endn",
    "endnamespace",
    "here",
    "endlogical",
    "endv",
    "endvirtual",
    "endweak",
    "endp",
    "endpage",
    "endc",
    "endcomment",
    "endf",
    "endfunction",
    "ends",
    "endstruct",
    "endu",
    "endunion",
    "endencode",
    "send",
    "endsection",
    "case",
    "default",
    "endswitch",
    "endwith",
    "endalignblk",
];

type K = Result<Kind, String>;

impl<'p, 'a> T<'p, 'a> {
    fn stmt(&self, line: usize, indent: &str, labels: Vec<Label>, kind: Kind) -> Stmt {
        Stmt {
            file: self.file,
            line,
            first: true,
            indent: indent.into(),
            gap: " ".into(),
            labels,
            kind,
            comment: None,
            order: 0,
        }
    }
    fn ex(&mut self, s: &str) -> Result<Expr, String> {
        parse_all(s.trim(), Dialect::Tass, self.pr.enc)
    }
    fn list(&mut self, s: &str) -> Result<Vec<Expr>, String> {
        let mut v = vec![];
        for p in split_top(s, ',') {
            v.push(self.ex(&p)?);
        }
        Ok(v)
    }
    fn warn(&mut self, line: usize, de: &str, en: &str) {
        let f = self.file;
        self.pr.msg(Level::Warn, f, line, de, en);
    }

    fn block(&mut self, out: &mut Vec<Stmt>, terms: &[&str]) -> Option<End> {
        while self.pos < self.lines.len() && !self.stop {
            let no = self.lines[self.pos].no;
            let code = self.lines[self.pos].code.clone();
            let com = self.lines[self.pos].com.clone();
            self.pos += 1;
            let v = chars(&code);
            let mut p = P::new(&v, Dialect::Tass, self.pr.enc);
            p.ws();
            let indent: String = v[..p.i].iter().collect();
            if p.i >= v.len() {
                let mut st = self.stmt(no, &indent, vec![], Kind::Empty);
                if let Some(c) = &com {
                    st.indent = " ".repeat(c.col);
                }
                st.comment = com;
                out.push(st);
                continue;
            }
            let mut labels = vec![];
            let mut gap = String::from(" ");
            let c = p.peek();
            if (c == '+' || c == '-') && (p.at(1) == '\0' || p.at(1).is_whitespace()) {
                labels.push(Label::Anon {
                    name: String::new(),
                    plus: c == '+',
                    minus: c == '-',
                    id: None,
                });
                p.i += 1;
                gap = crate::acme::take_gap(&mut p);
            } else if is_id_start(c) {
                let save = p.i;
                let n = p.ident();
                let mut k = 0;
                while p.at(k).is_whitespace() {
                    k += 1;
                }
                let a = p.at(k);
                let assign = a == '=' && p.at(k + 1) != '='
                    || matches!(a, ':' | '+' | '-' | '*' | '/' | '|' | '&' | '^')
                        && p.at(k + 1) == '='
                    || p.starts(":?=")
                    || self.starts_after(&p, k, "::=")
                    || self.starts_after(&p, k, "..=");
                let direct_colon = p.peek() == ':' && p.at(1) != '=';
                if assign {
                    p.i += k;
                    let kind = self
                        .assign(&n, &p.rest())
                        .unwrap_or_else(|e| syntax(&code, &e));
                    let mut st = self.stmt(no, &indent, vec![], kind);
                    st.gap = " ".repeat(k.max(1));
                    st.comment = com;
                    out.push(st);
                    continue;
                }
                let mn = !direct_colon && ops::canon(Dialect::Tass, &n, self.pr.c02).is_some();
                let mac = !direct_colon
                    && self.pr.tass_macros.contains(&n)
                    && !p
                        .rest()
                        .trim_start()
                        .to_ascii_lowercase()
                        .starts_with(".macro")
                    && !p
                        .rest()
                        .trim_start()
                        .to_ascii_lowercase()
                        .starts_with(".segment");
                if mn || mac {
                    p.i = save;
                } else {
                    if direct_colon {
                        p.i += 1;
                    }
                    labels.push(named(&n));
                    gap = crate::acme::wider(crate::acme::take_gap(&mut p), direct_colon as usize);
                }
            }
            p.ws();
            let rest = p.rest();
            // block ends
            if let Some(d) = rest.strip_prefix('.') {
                let w: String = d
                    .chars()
                    .take_while(|c| is_id(*c))
                    .collect::<String>()
                    .to_ascii_lowercase();
                if ENDS.contains(&w.as_str()) {
                    if !labels.is_empty() {
                        out.push(self.stmt(no, &indent, labels, Kind::Empty));
                    }
                    let arg = d[w.len()..].trim().to_string();
                    if terms.contains(&w.as_str()) || terms.is_empty() {
                        return Some(End {
                            name: w,
                            arg,
                            com,
                            line: no,
                        });
                    }
                    out.push(self.stmt(
                        no,
                        &indent,
                        vec![],
                        raw(
                            &rest,
                            "Blockende passt nicht zum Anfang",
                            "End of block does not match its start",
                        ),
                    ));
                    continue;
                }
            }
            let mut st = self.stmt(no, &indent, labels, Kind::Empty);
            st.gap = gap;
            st.comment = com;
            if rest.is_empty() {
                out.push(st);
                continue;
            }
            let mut extra = vec![];
            match self.op(&rest, no, &mut st.labels, &mut extra) {
                Ok(k) => st.kind = k,
                Err(e) => st.kind = syntax(&rest, &e),
            }
            if !(matches!(st.kind, Kind::Empty) && st.labels.is_empty() && !extra.is_empty()) {
                out.push(st);
            }
            out.append(&mut extra);
        }
        None
    }

    fn starts_after(&self, p: &P, k: usize, t: &str) -> bool {
        t.chars().enumerate().all(|(i, c)| p.at(k + i) == c)
    }

    fn assign(&mut self, n: &str, s: &str) -> K {
        let me = || Expr::sym(n);
        for (t, o) in [
            ("..=", BinOp::Concat),
            ("+=", BinOp::Add),
            ("-=", BinOp::Sub),
            ("*=", BinOp::Mul),
            ("/=", BinOp::Div),
            ("|=", BinOp::Or),
            ("&=", BinOp::And),
            ("^=", BinOp::Xor),
        ] {
            if let Some(r) = s.strip_prefix(t) {
                let e = self.ex(r)?;
                return Ok(Kind::Assign {
                    name: n.into(),
                    id: None,
                    expr: Expr::bin(o, me(), Expr::Paren(Box::new(e))),
                    kind: AssignKind::Var,
                });
            }
        }
        let (r, kind) = if let Some(r) = s.strip_prefix("::=") {
            (r, AssignKind::Var)
        } else if let Some(r) = s.strip_prefix(":?=") {
            (r, AssignKind::Var)
        } else if let Some(r) = s.strip_prefix(":=") {
            (r, AssignKind::Var)
        } else {
            (s.strip_prefix('=').ok_or("=")?, AssignKind::Const)
        };
        Ok(Kind::Assign {
            name: n.into(),
            id: None,
            expr: self.ex(r)?,
            kind,
        })
    }

    fn take_name(&self, labels: &mut Vec<Label>) -> Option<String> {
        if let Some(Label::Named { name, .. }) = labels.last() {
            let n = name.clone();
            labels.pop();
            return Some(n);
        }
        None
    }

    fn body(&mut self, terms: &[&str], line: usize) -> (Body, Option<End>) {
        let mut b = Body::default();
        let e = self.block(&mut b.stmts, terms);
        match &e {
            Some(e) => {
                b.end_line = e.line;
                b.end_comment = e.com.clone();
            }
            None => {
                b.end_line = self.lines.len();
                self.warn(
                    line,
                    "Dieser Block wird nicht beendet.",
                    "This block is never closed.",
                );
            }
        }
        (b, e)
    }

    /// Everything up to the end directive, as text.
    fn skip(&mut self, terms: &[&str]) -> String {
        let mut t = String::new();
        while self.pos < self.lines.len() {
            let l = self.lines[self.pos].code.trim().to_string();
            self.pos += 1;
            if l.strip_prefix('.')
                .is_some_and(|x| terms.contains(&x.to_ascii_lowercase().as_str()))
            {
                break;
            }
            t.push_str(" | ");
            t.push_str(&l);
        }
        t
    }

    fn op(&mut self, s: &str, line: usize, labels: &mut Vec<Label>, extra: &mut Vec<Stmt>) -> K {
        let v = chars(s);
        let mut p = P::new(&v, Dialect::Tass, self.pr.enc);
        let c = p.peek();
        if c == '*' {
            p.i += 1;
            if p.eat('=') {
                return Ok(Kind::Org {
                    expr: self.ex(&p.rest())?,
                    name: None,
                    virt: false,
                });
            }
            if p.eat('+') && p.eat('=') {
                return Ok(Kind::Reserve {
                    count: self.ex(&p.rest())?,
                });
            }
            return Err("*".into());
        }
        if c == '.' {
            let mut k = 1;
            while k < v.len() && is_id(v[k]) {
                k += 1;
            }
            let name: String = v[1..k].iter().collect();
            if self.pr.tass_macros.contains(&name) {
                return self.call(&name, &v[k..].iter().collect::<String>());
            }
            let arg: String = v[k..].iter().collect::<String>().trim().to_string();
            return self.directive(s, &name.to_ascii_lowercase(), &arg, line, labels, extra);
        }
        let hash = c == '#';
        if hash {
            p.i += 1;
        }
        let mut n = p.ident();
        if n.is_empty() {
            return Err(s.into());
        }
        if !hash {
            if let Some(mn) = ops::canon(Dialect::Tass, &n, self.pr.c02) {
                let (mode, force) = p.operand()?;
                if !p.end() {
                    return Err(p.rest());
                }
                return Ok(Kind::Instr {
                    mn,
                    mode,
                    force,
                    arg_label: None,
                });
            }
        }
        while p.peek() == '.' {
            p.i += 1;
            n = format!("{}.{}", n, p.ident());
        }
        self.call(&n, &p.rest())
    }

    fn call(&mut self, n: &str, a: &str) -> K {
        let mut args = vec![];
        for x in split_top(a.trim(), ',') {
            let v = chars(x.trim());
            let mut p = P::new(&v, Dialect::Tass, self.pr.enc);
            match p.expr() {
                Ok(e) if p.end() => args.push(Arg::Val(e)),
                _ => {
                    let mut p = P::new(&v, Dialect::Tass, self.pr.enc);
                    let (m, _) = p.operand()?;
                    if !p.end() {
                        return Err(p.rest());
                    }
                    args.push(Arg::Op(m));
                }
            }
        }
        Ok(Kind::Call {
            name: n.into(),
            id: None,
            args,
        })
    }

    fn params(&mut self, s: &str) -> Result<Vec<Param>, String> {
        let mut v = vec![];
        for x in split_top(s, ',') {
            let x = x.trim();
            if x.is_empty() {
                v.push(Param {
                    name: String::new(),
                    default: None,
                    byref: false,
                    id: None,
                });
                continue;
            }
            match x.split_once('=') {
                Some((n, d)) => {
                    let d = self.ex(d)?;
                    v.push(Param {
                        name: n.trim().into(),
                        default: Some(d),
                        byref: false,
                        id: None,
                    });
                }
                None => v.push(Param {
                    name: x.into(),
                    default: None,
                    byref: false,
                    id: None,
                }),
            }
        }
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn directive(
        &mut self,
        s: &str,
        name: &str,
        arg: &str,
        line: usize,
        labels: &mut Vec<Label>,
        extra: &mut Vec<Stmt>,
    ) -> K {
        let data = |t: &mut Self, size: usize| -> K {
            if arg.starts_with('?') && arg.chars().all(|c| matches!(c, '?' | ',' | ' ')) {
                let n = arg.matches('?').count() * size;
                return Ok(Kind::Reserve {
                    count: Expr::int(n as i64),
                });
            }
            Ok(Kind::Data {
                size,
                be: false,
                items: t.list(arg)?,
            })
        };
        let text = |t: &mut Self, null: bool, plen: bool, shift: bool| -> K {
            let e = t.pr.enc;
            Ok(Kind::Text {
                items: t.list(arg)?,
                enc: e,
                null,
                plen,
                shift,
                xor: None,
            })
        };
        let loop_end: &[&str] = &["next", "endfor", "endrept", "endwhile"];
        match name {
            "byte" | "char" => data(self, 1),
            "word" | "sint" | "addr" => data(self, 2),
            "long" | "lint" => data(self, 3),
            "dword" | "dint" => data(self, 4),
            "rta" => {
                let l = self.list(arg)?;
                Ok(Kind::Data {
                    size: 2,
                    be: false,
                    items: l
                        .into_iter()
                        .map(|e| Expr::bin(BinOp::Sub, e, Expr::int(1)))
                        .collect(),
                })
            }
            "text" => text(self, false, false, false),
            "null" => text(self, true, false, false),
            "ptext" => text(self, false, true, false),
            "shift" => text(self, false, false, true),
            "fill" => {
                let mut l = self.list(arg)?;
                if l.is_empty() || l.len() > 2 {
                    return Err(arg.into());
                }
                if l.len() == 2 {
                    let value = l.pop().unwrap();
                    return Ok(Kind::Fill {
                        count: l.pop().unwrap(),
                        value,
                        size: 1,
                        var: None,
                        lohi: false,
                    });
                }
                Ok(Kind::Reserve {
                    count: l.pop().unwrap(),
                })
            }
            "align" => {
                let mut l = self.list(arg)?.into_iter();
                Ok(Kind::Align {
                    interval: l.next().unwrap_or(Expr::hex(256)),
                    rest: None,
                    fill: l.next(),
                })
            }
            "binary" => {
                let parts = split_top(arg, ',');
                let file = unquote(parts.first().ok_or("\"")?).ok_or_else(|| arg.to_string())?;
                let mut l = vec![];
                for x in &parts[1..] {
                    l.push(self.ex(x)?);
                }
                let mut l = l.into_iter();
                Ok(Kind::Binary {
                    file,
                    skip: l.next(),
                    len: l.next(),
                })
            }
            "include" | "binclude" => {
                let file = unquote(arg).ok_or_else(|| arg.to_string())?;
                let idx = self.pr.include(self.file, line, &file);
                let k = Kind::Include {
                    file,
                    idx,
                    once: false,
                };
                if name == "include" {
                    return Ok(k);
                }
                let n = self.take_name(labels);
                let st = self.stmt(line, "", vec![], k);
                Ok(Kind::Scope {
                    name: n,
                    id: None,
                    kind: ScopeKind::Block,
                    body: Body {
                        stmts: vec![st],
                        end_line: line,
                        ..Default::default()
                    },
                })
            }
            "if" => {
                let mut branches = vec![];
                let mut other = None;
                let mut cond = Some(self.ex(arg)?);
                loop {
                    let (b, e) = self.body(&["fi", "endif", "else", "elsif", "elif"], line);
                    match cond.take() {
                        Some(c) => branches.push((Cond::Expr(c), b)),
                        None => other = Some(b),
                    }
                    match e {
                        Some(e) if e.name.starts_with("el") => {
                            if e.name != "else" {
                                cond = Some(self.ex(&e.arg)?);
                            }
                        }
                        _ => break,
                    }
                }
                Ok(Kind::If { branches, other })
            }
            "ifne" | "ifeq" | "ifpl" | "ifmi" => {
                let e = self.ex(arg)?;
                let op = match name {
                    "ifne" => BinOp::Ne,
                    "ifeq" => BinOp::Eq,
                    "ifpl" => BinOp::Ge,
                    _ => BinOp::Lt,
                };
                let c = Expr::bin(op, Expr::Paren(Box::new(e)), Expr::int(0));
                let (b, e) = self.body(&["fi", "endif", "else"], line);
                let mut other = None;
                if e.is_some_and(|e| e.name == "else") {
                    other = Some(self.body(&["fi", "endif"], line).0);
                }
                Ok(Kind::If {
                    branches: vec![(Cond::Expr(c), b)],
                    other,
                })
            }
            "switch" => {
                let val = Expr::Paren(Box::new(self.ex(arg)?));
                let mut dummy = vec![];
                let mut end = self.block(&mut dummy, &["case", "default", "endswitch"]);
                let mut branches = vec![];
                let mut other = None;
                while let Some(e) = end {
                    if e.name == "endswitch" {
                        break;
                    }
                    let (b, n) = self.body(&["case", "default", "endswitch"], line);
                    if e.name == "default" {
                        other = Some(b);
                    } else {
                        let mut c: Option<Expr> = None;
                        for x in self.list(&e.arg)? {
                            let q = Expr::bin(BinOp::Eq, val.clone(), Expr::Paren(Box::new(x)));
                            c = Some(match c {
                                None => q,
                                Some(o) => Expr::bin(BinOp::LOr, o, q),
                            });
                        }
                        branches.push((Cond::Expr(c.ok_or(".case")?), b));
                    }
                    end = n;
                }
                Ok(Kind::If { branches, other })
            }
            "for" | "bfor" => {
                if let Some((n, l)) = arg.split_once(" in ") {
                    let l = self.ex(l)?;
                    let kind = match &l {
                        Expr::Call(f, a) if f == "range" && !a.is_empty() => {
                            let one = |e: &Expr| Expr::bin(BinOp::Sub, e.clone(), Expr::int(1));
                            match a.len() {
                                1 => LoopKind::Range {
                                    start: Expr::int(0),
                                    end: minus_one(&a[0]).unwrap_or_else(|| one(&a[0])),
                                },
                                2 => LoopKind::Range {
                                    start: a[0].clone(),
                                    end: minus_one(&a[1]).unwrap_or_else(|| one(&a[1])),
                                },
                                _ => {
                                    let n = n.trim();
                                    let up = !matches!(a[2], Expr::Un(UnOp::Neg, _));
                                    LoopKind::C {
                                        init: a[0].clone(),
                                        cond: Expr::bin(
                                            if up { BinOp::Lt } else { BinOp::Gt },
                                            Expr::sym(n),
                                            a[1].clone(),
                                        ),
                                        step: (
                                            n.into(),
                                            Expr::bin(
                                                BinOp::Add,
                                                Expr::sym(n),
                                                Expr::Paren(Box::new(a[2].clone())),
                                            ),
                                        ),
                                    }
                                }
                            }
                        }
                        _ => LoopKind::In(l),
                    };
                    let (body, _) = self.body(loop_end, line);
                    return Ok(Kind::For {
                        var: n.trim().into(),
                        id: None,
                        kind,
                        body,
                    });
                }
                let parts = split_top(arg, ',');
                if parts.len() < 3 {
                    return Err(arg.into());
                }
                let get = |t: &mut Self, x: &str| -> Result<(String, Expr), String> {
                    let n: String = x.trim().chars().take_while(|c| is_id(*c)).collect();
                    match t.assign(&n, x.trim()[n.len()..].trim())? {
                        Kind::Assign { name, expr, .. } => Ok((name, expr)),
                        _ => Err(x.into()),
                    }
                };
                let (n, init) = get(self, &parts[0])?;
                let cond = self.ex(&parts[1])?;
                let step = get(self, &parts[2])?;
                let (body, _) = self.body(loop_end, line);
                Ok(Kind::For {
                    var: n,
                    id: None,
                    kind: LoopKind::C { init, cond, step },
                    body,
                })
            }
            "rept" | "brept" => {
                let count = self.ex(arg)?;
                let (body, _) = self.body(loop_end, line);
                Ok(Kind::Rept { count, body })
            }
            "while" | "bwhile" => {
                let cond = self.ex(arg)?;
                let (body, _) = self.body(loop_end, line);
                Ok(Kind::While {
                    cond,
                    body,
                    neg: false,
                    post: false,
                })
            }
            "macro" | "segment" => {
                let n = self.take_name(labels).ok_or(".macro")?;
                let mut params = self.params(arg)?;
                let (mut body, _) = self.body(&["endm", "endmacro", "endsegment"], line);
                // \1 .. \9 get names
                let mut max = params.len();
                each_expr(&mut body.stmts, &mut |e| {
                    if let Expr::Sym { name, .. } = e {
                        if let Some(i) = name
                            .strip_prefix('\\')
                            .and_then(|x| x.parse::<usize>().ok())
                        {
                            max = max.max(i);
                        }
                    }
                });
                while params.len() < max {
                    params.push(Param {
                        name: String::new(),
                        default: None,
                        byref: false,
                        id: None,
                    });
                }
                for (i, p) in params.iter_mut().enumerate() {
                    if p.name.is_empty() {
                        p.name = format!("p{}", i + 1);
                    }
                }
                let names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                each_expr(&mut body.stmts, &mut |e| {
                    if let Expr::Sym { name, .. } = e {
                        if let Some(i) = name
                            .strip_prefix('\\')
                            .and_then(|x| x.parse::<usize>().ok())
                        {
                            if i >= 1 && i <= names.len() {
                                *name = format!("\\{}", names[i - 1]);
                            }
                        }
                    }
                });
                Ok(Kind::Macro {
                    name: n,
                    id: None,
                    params,
                    body,
                    pseudo: false,
                    open: name == "segment",
                })
            }
            "function" | "sfunction" => {
                let n = self.take_name(labels).ok_or(".function")?;
                if name == "sfunction" {
                    let mut parts = split_top(arg, ',');
                    let ret = parts.pop().ok_or(arg)?;
                    let params = self.params(&parts.join(","))?;
                    return Ok(Kind::Func {
                        name: n,
                        id: None,
                        params,
                        ret: self.ex(&ret)?,
                        sid: 0,
                        body: vec![],
                    });
                }
                let params = self.params(arg)?;
                let mut b = vec![];
                let e = self.block(&mut b, &["endf", "endfunction"]);
                match e {
                    Some(e)
                        if !e.arg.is_empty() && b.iter().all(|s| matches!(s.kind, Kind::Empty)) =>
                    {
                        Ok(Kind::Func {
                            name: n,
                            id: None,
                            params,
                            ret: self.ex(&e.arg)?,
                            sid: 0,
                            body: vec![],
                        })
                    }
                    _ => Ok(raw(
                        &format!("{} {}", n, s),
                        "Funktionen mit mehreren Anweisungen werden nicht übersetzt",
                        "Functions with several statements are not translated",
                    )),
                }
            }
            "block" | "proc" | "namespace" => {
                let n = self.take_name(labels);
                let (terms, kind): (&[&str], ScopeKind) = match name {
                    "block" => (&["bend", "endblock"], ScopeKind::Block),
                    "proc" => (&["pend", "endproc"], ScopeKind::Proc),
                    _ => (&["endn", "endnamespace"], ScopeKind::Namespace),
                };
                let (body, _) = self.body(terms, line);
                Ok(Kind::Scope {
                    name: n,
                    id: None,
                    kind,
                    body,
                })
            }
            "logical" => {
                let addr = self.ex(arg)?;
                let (body, _) = self.body(&["here", "endlogical"], line);
                Ok(Kind::PseudoPc { addr, body })
            }
            "virtual" => {
                let (mut body, _) = self.body(&["endv", "endvirtual"], line);
                if !arg.is_empty() {
                    let e = self.ex(arg)?;
                    let st = self.stmt(
                        line,
                        "",
                        vec![],
                        Kind::Org {
                            expr: e,
                            name: None,
                            virt: true,
                        },
                    );
                    body.stmts.insert(0, st);
                }
                Ok(Kind::Virtual { body })
            }
            "weak" => Ok(Kind::Weak {
                body: self.body(&["endweak"], line).0,
            }),
            "section" => {
                let (body, _) = self.body(&["send", "endsection"], line);
                Ok(Kind::Section {
                    name: arg.trim().to_string(),
                    body,
                })
            }
            "dsection" => Ok(Kind::DSection(arg.trim().to_string())),
            "page" => {
                let (body, _) = self.body(&["endp", "endpage"], line);
                extra.extend(body.stmts);
                Ok(Kind::Drop(s.into()))
            }
            "comment" => {
                while self.pos < self.lines.len() {
                    let l = &self.lines[self.pos];
                    let no = l.no;
                    let t = format!(
                        "{}{}",
                        l.code,
                        l.com
                            .as_ref()
                            .map(|c| format!(";{}", c.text))
                            .unwrap_or_default()
                    );
                    self.pos += 1;
                    if t.trim().to_ascii_lowercase().starts_with(".endc") {
                        break;
                    }
                    let mut st = self.stmt(no, "", vec![], Kind::Empty);
                    st.comment = Some(Comment {
                        col: 0,
                        text: format!(" {}", t),
                    });
                    extra.push(st);
                }
                Ok(Kind::Empty)
            }
            "enc" => {
                let n = unquote(arg)
                    .unwrap_or_else(|| arg.to_string())
                    .to_ascii_lowercase();
                self.pr.enc = match n.as_str() {
                    "none" => self.pr.default_enc(),
                    "screen" => Enc::TassScreen,
                    n => self.pr.tass_encs.get(n).copied().unwrap_or(Enc::Unknown),
                };
                self.pr.tass_enc = n;
                Ok(Kind::Encoding)
            }
            "encode" => {
                let save = self.pr.enc;
                let (body, _) = self.body(&["endencode"], line);
                self.pr.enc = save;
                extra.extend(body.stmts);
                Ok(Kind::Empty)
            }
            "cdef" => {
                let p: Vec<String> = split_top(arg, ',')
                    .iter()
                    .map(|x| x.replace(' ', "").replace('\'', "\""))
                    .collect();
                if p.first().is_some_and(|x| {
                    x == "\"~\"" || x == "\"~\"".replace('~', " ~").as_str() || x.ends_with("~\"")
                }) && p.last().is_some_and(|x| x == "32" || x == "$20")
                {
                    self.pr.enc = Enc::Raw;
                    let n = self.pr.tass_enc.clone();
                    self.pr.tass_encs.insert(n, Enc::Raw);
                    return Ok(Kind::Encoding);
                }
                Ok(raw(
                    s,
                    "Eigene Zeichentabelle: bitte von Hand übertragen",
                    "Custom character table: please convert by hand",
                ))
            }
            "var" => {
                let n = self.take_name(labels).ok_or(".var")?;
                Ok(Kind::Assign {
                    name: n,
                    id: None,
                    expr: self.ex(arg)?,
                    kind: AssignKind::Var,
                })
            }
            "error" | "warn" => {
                let level = if name == "warn" {
                    MsgLevel::Warn
                } else {
                    MsgLevel::Error
                };
                Ok(Kind::Msg {
                    level,
                    cond: None,
                    items: self.list(arg)?,
                })
            }
            "cerror" | "cwarn" => {
                let level = if name == "cwarn" {
                    MsgLevel::Warn
                } else {
                    MsgLevel::Error
                };
                let mut l = self.list(arg)?;
                if l.is_empty() {
                    return Err(arg.into());
                }
                let c = l.remove(0);
                Ok(Kind::Msg {
                    level,
                    cond: Some(c),
                    items: l,
                })
            }
            "cpu" => {
                let c = unquote(arg)
                    .unwrap_or_else(|| arg.to_string())
                    .to_ascii_lowercase();
                self.pr.c02 = c.contains("c02") || c.contains("ce02") || c == "65816";
                Ok(Kind::Cpu(c))
            }
            "end" => {
                self.stop = true;
                Ok(Kind::Drop(s.into()))
            }
            "proff" | "pron" | "hidemac" | "showmac" | "option" | "endlogicals" => {
                Ok(Kind::Drop(s.into()))
            }
            "databank" | "dpage" if arg.trim_matches(|c| c == '$' || c == '0').is_empty() => {
                Ok(Kind::Drop(s.into()))
            }
            "struct" | "union" => {
                let n = self.take_name(labels).unwrap_or_default();
                let t = self.skip(&["ends", "endstruct", "endu", "endunion"]);
                Ok(raw(
                    &format!("{} {}{}", n, s, t),
                    "Strukturen werden nicht übersetzt",
                    "Structures are not translated",
                ))
            }
            _ => Ok(raw(
                s,
                "Dieser 64tass-Befehl wird nicht unterstützt",
                "This 64tass directive is not supported",
            )),
        }
    }
}

/// Put the content of all `.section x` blocks at `.dsection x`.
pub fn sections(pr: &mut Project) {
    use std::collections::HashMap;
    let mut store: HashMap<String, Vec<Stmt>> = HashMap::new();
    let mut places: Vec<String> = vec![];
    fn names(v: &[Stmt], p: &mut Vec<String>) {
        p.extend(v.iter().filter_map(|s| {
            if let Kind::DSection(n) = &s.kind {
                Some(n.clone())
            } else {
                None
            }
        }));
    }
    pr.files.iter().for_each(|f| names(&f.stmts, &mut places));
    let mut lost = vec![];
    fn take(
        v: &mut Vec<Stmt>,
        top: bool,
        places: &[String],
        store: &mut HashMap<String, Vec<Stmt>>,
        lost: &mut Vec<(usize, usize, String)>,
    ) {
        let mut out = vec![];
        for mut s in std::mem::take(v) {
            if let Kind::Section { name, body } = &mut s.kind {
                let (name, mut inner) = (name.clone(), std::mem::take(&mut body.stmts));
                take(&mut inner, top, places, store, lost);
                if top && places.contains(&name) {
                    store.entry(name.clone()).or_default().extend(inner);
                    s.kind = Kind::Drop(format!(".section {}", name));
                    out.push(s);
                } else {
                    lost.push((s.file, s.line, name.clone()));
                    s.kind = Kind::Drop(format!(".section {}", name));
                    out.push(s);
                    out.extend(inner);
                }
                continue;
            }
            for b in s.bodies_mut() {
                take(&mut b.stmts, false, places, store, lost);
            }
            out.push(s);
        }
        *v = out;
    }
    for f in &mut pr.files {
        take(&mut f.stmts, true, &places, &mut store, &mut lost);
    }
    for f in &mut pr.files {
        let mut out = vec![];
        for mut s in std::mem::take(&mut f.stmts) {
            if let Kind::DSection(n) = &s.kind {
                let n = n.clone();
                s.kind = Kind::Drop(format!(".dsection {}", n));
                out.push(s);
                out.extend(store.remove(&n).unwrap_or_default());
            } else {
                out.push(s);
            }
        }
        f.stmts = out;
    }
    for (f, l, n) in lost {
        pr.msg(
            Level::Warn,
            f,
            l,
            &format!("Sektion „{}“ steht in einem Block oder hat kein .dsection: der Inhalt bleibt an dieser Stelle.", n),
            &format!("Section \"{}\" is inside a block or has no .dsection: the content stays here.", n),
        );
    }
}

/// `n` → `n-1` for plain numbers.
pub fn minus_one(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Num {
            v,
            kind: NumKind::Hex,
            ..
        } => Some(Expr::hex(*v as i64 - 1)),
        Expr::Num {
            v,
            kind: NumKind::Dec,
            ..
        } => Some(Expr::int(*v as i64 - 1)),
        _ => None,
    }
}

/// Visit all expressions of a statement list, blocks included.
pub fn each_expr(v: &mut [Stmt], f: &mut dyn FnMut(&mut Expr)) {
    for s in v {
        for e in stmt_exprs(&mut s.kind) {
            e.walk_mut(f);
        }
        for b in s.bodies_mut() {
            each_expr(&mut b.stmts, f);
        }
    }
}

/// Expressions that belong to the statement itself.
pub fn stmt_exprs(k: &mut Kind) -> Vec<&mut Expr> {
    let mut v: Vec<&mut Expr> = vec![];
    match k {
        Kind::Instr { mode, .. } => v.extend(mode.exprs_mut()),
        Kind::Assign { expr, .. } | Kind::Org { expr, .. } => v.push(expr),
        Kind::Data { items, .. } => v.extend(items.iter_mut()),
        Kind::Text { items, xor, .. } => {
            v.extend(items.iter_mut());
            v.extend(xor.iter_mut());
        }
        Kind::Reserve { count } => v.push(count),
        Kind::Fill { count, value, .. } => {
            v.push(count);
            v.push(value);
        }
        Kind::Align {
            interval,
            rest,
            fill,
        } => {
            v.push(interval);
            v.extend(rest.iter_mut());
            v.extend(fill.iter_mut());
        }
        Kind::Binary { skip, len, .. } => {
            v.extend(skip.iter_mut());
            v.extend(len.iter_mut());
        }
        Kind::If { branches, .. } => {
            for (c, _) in branches {
                if let Cond::Expr(e) = c {
                    v.push(e);
                }
            }
        }
        Kind::For { kind, .. } => match kind {
            LoopKind::Range { start, end } => {
                v.push(start);
                v.push(end);
            }
            LoopKind::C { init, cond, step } => {
                v.push(init);
                v.push(cond);
                v.push(&mut step.1);
            }
            LoopKind::In(e) => v.push(e),
        },
        Kind::While { cond, .. } => v.push(cond),
        Kind::Rept { count, .. } => v.push(count),
        Kind::Macro { params, .. } => {
            v.extend(params.iter_mut().filter_map(|p| p.default.as_mut()))
        }
        Kind::Call { args, .. } => {
            for a in args {
                match a {
                    Arg::Val(e) | Arg::Ref(e) => v.push(e),
                    Arg::Op(m) => v.extend(m.exprs_mut()),
                }
            }
        }
        Kind::Return(e) => v.push(e),
        Kind::Func { ret, params, .. } => {
            v.push(ret);
            v.extend(params.iter_mut().filter_map(|p| p.default.as_mut()));
        }
        Kind::PseudoPc { addr, .. } => v.push(addr),
        Kind::Msg { cond, items, .. } => {
            v.extend(cond.iter_mut());
            v.extend(items.iter_mut());
        }
        _ => {}
    }
    v
}
