//! Prints the syntax tree in the target dialect.

use crate::ast::*;
use crate::enc;
use crate::ops;
use crate::parse::column;
use crate::sem::*;
use crate::tass::{each_expr, minus_one};
use std::collections::HashMap;

/// What the surrounding code needs from an expression.
#[derive(Clone, Copy, PartialEq)]
enum W {
    /// a number whose fraction is cut off anyway
    Trunc,
    /// an exact number
    Num,
    Bool,
}

pub struct Out {
    pub text: Vec<String>,
    /// source line (1 based) for every output line, 0 = none
    pub map: Vec<usize>,
}

pub struct Emit<'s, 'a> {
    pub s: &'s mut Sem<'a>,
    pub german: bool,
    pub names: Vec<String>,
    pub outs: Vec<Option<Out>>,
    file: usize,
    enc: Option<Enc>,
    order_subst: Vec<HashMap<Id, Mode>>,
    line: usize,
    indent: String,
    trim: bool,
    problem: Option<(String, String)>,
    serious: bool,
    note: Option<String>,
    pub raw_enc_used: bool,
    unroll: usize,
    cur_body: Vec<usize>,
    /// position of the call whose macro body is being inserted
    inline_order: Option<usize>,
    /// macros that are used before their definition; ACME needs them first
    hoisted: std::collections::HashSet<Id>,
    /// printing a line that came from another file (64tass sections)
    foreign: bool,
    funcs: HashMap<Id, (Vec<Id>, Expr)>,
    macros: HashMap<Id, (Vec<Param>, Body)>,
    /// last known program counter, to guess the digits of an address
    org: i64,
    src_enc: Enc,
}

type Lines = Vec<String>;

const ATOM: u8 = 100;
const UNARY: u8 = 90;
const POW: u8 = 80;
const MUL: u8 = 70;
const ADD: u8 = 60;
const SHIFT: u8 = 50;
const CMP: u8 = 40;
const BIT: u8 = 35;
const LOHI: u8 = 30;
const LOGIC: u8 = 20;
const TERN: u8 = 10;

impl<'s, 'a> Emit<'s, 'a> {
    pub fn new(s: &'s mut Sem<'a>, names: Vec<String>, german: bool) -> Self {
        let n = s.files.len();
        Emit {
            s,
            german,
            names,
            outs: (0..n).map(|_| None).collect(),
            file: 0,
            enc: None,
            order_subst: vec![],
            line: 0,
            indent: String::new(),
            trim: false,
            problem: None,
            serious: false,
            note: None,
            raw_enc_used: false,
            unroll: 0,
            cur_body: vec![],
            inline_order: None,
            hoisted: Default::default(),
            foreign: false,
            funcs: HashMap::new(),
            macros: HashMap::new(),
            org: 0,
            src_enc: Enc::Raw,
        }
    }

    fn dst(&self) -> Dialect {
        self.s.dst
    }
    fn src(&self) -> Dialect {
        self.s.src
    }
    fn acme(&self) -> bool {
        self.s.dst == Dialect::Acme
    }
    fn tass(&self) -> bool {
        self.s.dst == Dialect::Tass
    }
    fn kick(&self) -> bool {
        self.s.dst == Dialect::Kick
    }
    fn cm(&self) -> &'static str {
        if self.kick() {
            "//"
        } else {
            ";"
        }
    }

    pub fn run(&mut self) {
        self.enc = Some(match self.dst() {
            Dialect::Acme => Enc::Raw,
            Dialect::Tass => Enc::TassNone,
            Dialect::Kick => Enc::KickScrMixed,
        });
        let mut early = vec![];
        for f in &self.s.files {
            self.collect(&f.stmts, &mut early);
        }
        for m in &early {
            if let Kind::Macro {
                id: Some(i),
                params,
                body,
                ..
            } = &m.kind
            {
                self.macros.insert(*i, (params.clone(), body.clone()));
            }
            if let Kind::Func {
                id: Some(i),
                params,
                ret,
                ..
            } = &m.kind
            {
                self.funcs.insert(
                    *i,
                    (params.iter().filter_map(|p| p.id).collect(), ret.clone()),
                );
            }
        }
        if !self.s.files.is_empty() {
            if self.acme() {
                self.outs[0] = Some(Out {
                    text: vec![],
                    map: vec![],
                });
                let mut any = false;
                for m in &early {
                    if let Kind::Macro { id: Some(i), .. } = &m.kind {
                        let s = &self.s.syms[*i];
                        if s.refs.iter().any(|r| r.0 < s.order) && !self.s.pseudo.contains(i) {
                            let id = *i;
                            let t = if self.german {
                                "; ACME braucht Makros vor dem ersten Aufruf"
                            } else {
                                "; ACME needs macros before their first call"
                            };
                            if !any {
                                self.line = 0;
                                self.push(t.into());
                            }
                            any = true;
                            self.stmt(m, &[]);
                            self.hoisted.insert(id);
                        }
                    }
                }
                if any {
                    self.line = 0;
                    self.push(String::new());
                }
                let top = self.outs[0].take();
                self.file(0);
                if let (Some(mut t), Some(o)) = (top, self.outs[0].take()) {
                    t.text.extend(o.text);
                    t.map.extend(o.map);
                    self.outs[0] = Some(t);
                }
                return;
            }
            self.file(0);
        }
    }

    /// All macros and functions, blocks included.
    fn collect(&self, v: &[Stmt], out: &mut Vec<Stmt>) {
        for s in v {
            if matches!(s.kind, Kind::Macro { .. } | Kind::Func { .. }) {
                out.push(s.clone());
            }
            let mut c = s.clone();
            for b in c.bodies_mut() {
                self.collect(&b.stmts, out);
            }
        }
    }

    fn file(&mut self, i: usize) {
        if self.outs[i].is_some() {
            return;
        }
        self.outs[i] = Some(Out {
            text: vec![],
            map: vec![],
        });
        let save = (self.file, self.line, self.indent.clone());
        self.file = i;
        let st = std::mem::take(&mut self.s.files[i].stmts);
        self.stmts(&st);
        self.s.files[i].stmts = st;
        (self.file, self.line, self.indent) = save;
    }

    fn push(&mut self, t: String) {
        let l = self.line;
        let l = if self.foreign { 0 } else { l };
        let o = self.outs[self.file].as_mut().unwrap();
        o.text.push(t.trim_end().to_string());
        o.map.push(l);
    }

    fn msg(&mut self, level: Level, de: &str, en: &str) {
        let (file, line) = (self.file, self.line);
        self.s.messages.push(Message {
            level,
            file,
            line,
            de: de.into(),
            en: en.into(),
        });
    }
    /// The result cannot be assembled like this.
    fn broken(&mut self, de: &str, en: &str) {
        self.trouble(de, en);
        self.serious = true;
    }
    fn trouble(&mut self, de: &str, en: &str) {
        if self.problem.is_none() {
            self.problem = Some((de.into(), en.into()));
        }
    }

    // ---- expressions ----------------------------------------------------

    fn num(&self, v: f64, digits: &str, kind: NumKind) -> String {
        match kind {
            NumKind::Hex => {
                if self.trim && v < 256.0 && digits.len() > 2 {
                    return format!("${:02x}", v as i64);
                }
                format!("${}", digits)
            }
            NumKind::Bin => format!("%{}", digits),
            _ => digits.to_string(),
        }
    }

    fn is_bool(&self, e: &Expr) -> bool {
        self.bool_at(e, 0)
    }

    fn bool_at(&self, e: &Expr, d: usize) -> bool {
        if d > 40 {
            return false;
        }
        match e {
            Expr::Paren(a) => self.bool_at(a, d + 1),
            Expr::Bin(op, a, b) => {
                op.is_cmp()
                    || matches!(op, BinOp::LAnd | BinOp::LOr)
                    || op.is_bit() && self.bool_at(a, d + 1) && self.bool_at(b, d + 1)
            }
            Expr::Un(UnOp::LNot, _) => true,
            Expr::Call(f, _) => f == "true" || f == "false" || f == "defined",
            Expr::Sym { id: Some(i), .. } => {
                let s = &self.s.syms[*i];
                s.kind == SK::Const
                    && s.expr
                        .as_ref()
                        .is_some_and(|x| !matches!(x, Expr::Sym { .. }) && self.bool_at(x, d + 1))
            }
            _ => false,
        }
    }

    pub fn is_str(&self, e: &Expr) -> bool {
        self.str_at(e, 0)
    }

    fn str_at(&self, e: &Expr, d: usize) -> bool {
        if d > 40 {
            return false;
        }
        match e {
            Expr::Str(_) => true,
            Expr::Paren(a) => self.str_at(a, d + 1),
            Expr::Bin(BinOp::Add | BinOp::Concat, a, b) => {
                self.str_at(a, d + 1) || self.str_at(b, d + 1)
            }
            Expr::Call(f, _) => matches!(
                f.as_str(),
                "decstr"
                    | "nullstr"
                    | "toIntString"
                    | "toHexString"
                    | "toBinaryString"
                    | "toOctalString"
                    | "format"
                    | "str"
                    | "repr"
            ),
            Expr::Sym { id: Some(i), .. } => {
                let s = &self.s.syms[*i];
                matches!(s.kind, SK::Const | SK::Var)
                    && s.expr
                        .as_ref()
                        .is_some_and(|x| !matches!(x, Expr::Sym { .. }) && self.str_at(x, d + 1))
            }
            _ => false,
        }
    }

    fn e(&mut self, e: &Expr) -> String {
        self.x(e, W::Num).0
    }
    fn t(&mut self, e: &Expr) -> String {
        self.x(e, W::Trunc).0
    }

    /// Print with brackets when the binding is weaker than `min`.
    fn p(&mut self, e: &Expr, w: W, min: u8) -> String {
        let (s, p) = self.x(e, w);
        if p < min {
            format!("({})", s)
        } else {
            s
        }
    }

    fn x(&mut self, e: &Expr, w: W) -> (String, u8) {
        // Kick knows real booleans, the others use 0 and 1
        if self.kick() {
            let b = self.is_bool(e);
            if b && w != W::Bool {
                let s = self.p(e, W::Bool, CMP);
                return (format!("{} ? 1 : 0", s), TERN);
            }
            if !b && w == W::Bool {
                if let Expr::Bin(op @ (BinOp::And | BinOp::Or), l, r) = e.strip() {
                    if self.is_bool(l) || self.is_bool(r) {
                        let l = self.p(l, W::Bool, CMP);
                        let r = self.p(r, W::Bool, CMP);
                        return (
                            format!(
                                "{} {} {}",
                                l,
                                if *op == BinOp::And { "&&" } else { "||" },
                                r
                            ),
                            LOGIC,
                        );
                    }
                }
                let s = self.p(e, W::Num, SHIFT);
                return (format!("{} != 0", s), CMP);
            }
        }
        match e {
            Expr::Num { v, digits, kind } => (self.num(*v, digits, *kind), ATOM),
            Expr::Str(t) => (self.quote(t), ATOM),
            Expr::Chr { c, code } => (self.chr(*c, *code), ATOM),
            Expr::Pc => ("*".into(), ATOM),
            Expr::Sym { name, id } => self.sym(name, *id),
            Expr::Anon {
                name,
                plus,
                count,
                id,
            } => {
                let sg = if *plus { "+" } else { "-" };
                if id.is_none() {
                    self.trouble("Ziel des Sprungs fehlt", "Target of the jump is missing");
                }
                if self.kick() {
                    (
                        format!("!{}{}", name.trim_matches(['+', '-']), sg.repeat(*count)),
                        ATOM,
                    )
                } else {
                    (sg.repeat(*count), UNARY)
                }
            }
            Expr::Paren(a) => {
                let (s, p) = self.x(a, w);
                if p == ATOM || s.starts_with('(') && closes_at_end(&s) {
                    return (s, p);
                }
                (format!("({})", s), ATOM)
            }
            Expr::Un(op, a) => self.un(*op, a, w),
            Expr::Bin(op, a, b) => self.bin(*op, a, b, w),
            Expr::Tern(c, a, b) => {
                if self.acme() {
                    let c1 = self.p(c, W::Bool, ATOM);
                    let c1 = if self.is_bool(c) {
                        c1
                    } else {
                        format!("({} != 0)", c1)
                    };
                    let a = self.p(a, W::Num, ATOM);
                    let b = self.p(b, W::Num, ATOM);
                    return (format!("{} * {} + (1 - {}) * {}", c1, a, c1, b), ADD);
                }
                let c = self.p(c, W::Bool, CMP);
                let a = self.p(a, w, TERN + 1);
                let b = self.p(b, w, TERN + 1);
                (format!("{} ? {} : {}", c, a, b), TERN)
            }
            Expr::Index(a, b) => {
                let a = self.p(a, W::Num, ATOM);
                let i = self.e(b);
                if self.kick() {
                    (format!("{}.get({})", a, i), ATOM)
                } else {
                    (format!("{}[{}]", a, i), ATOM)
                }
            }
            Expr::List(v) => {
                let l: Vec<String> = v.iter().map(|x| self.e(x)).collect();
                if self.kick() {
                    if l.is_empty() {
                        return ("List()".into(), ATOM);
                    }
                    return (format!("List().add({})", l.join(", ")), ATOM);
                }
                (format!("[{}]", l.join(", ")), ATOM)
            }
            Expr::Call(f, a) => self.call(f, a, w),
            Expr::Method(o, m, a) => {
                if let Expr::Call(f, _) = &**o {
                    if f == "List" && m == "add" {
                        return self.x(&Expr::List(a.clone()), w);
                    }
                }
                let os = self.p(o, W::Num, ATOM);
                match (m.as_str(), a.len()) {
                    ("get", 1) | ("charAt", 1) if !self.kick() => {
                        let i = self.e(&a[0]);
                        (format!("{}[{}]", os, i), ATOM)
                    }
                    ("size", 0) if !self.kick() => (format!("len({})", os), ATOM),
                    _ => {
                        self.broken(
                            &format!("„.{}()“ gibt es im Ziel nicht", m),
                            &format!("\".{}()\" does not exist in the target", m),
                        );
                        let l: Vec<String> = a.iter().map(|x| self.e(x)).collect();
                        (format!("{}.{}({})", os, m, l.join(", ")), ATOM)
                    }
                }
            }
        }
    }

    fn sym(&mut self, name: &str, id: Option<Id>) -> (String, u8) {
        let Some(i) = id else {
            // unknown: print it as it is, made legal for the target
            let n = name.trim_start_matches(['.', '@', '\\']).to_string();
            return (if self.acme() { n.replace('.', "_") } else { n }, ATOM);
        };
        if let Some(m) = self
            .order_subst
            .iter()
            .rev()
            .find_map(|s| s.get(&i))
            .cloned()
        {
            let e = match m {
                Mode::Addr(e) | Mode::Imm(e) => e,
                _ => {
                    self.trouble(
                        "Argument mit Adressierungsart mitten in einer Rechnung",
                        "Argument with an addressing mode inside a calculation",
                    );
                    return ("?".into(), ATOM);
                }
            };
            return self.x(&e, W::Num);
        }
        let s = &self.s.syms[i];
        if s.kind == SK::Param && self.tass() && s.out.starts_with('\\') {
            let simple = self.s.atomic.get(&i).copied().unwrap_or(true);
            return (s.out.clone(), if simple { ATOM } else { 1 });
        }
        let out = s.out.clone();
        if let Some(v) = &s.via {
            if !self.s.inside(self.here(), self.s.cont(s.body)) {
                let v = match v {
                    Via::Sym(l) => self.s.syms[*l].out.clone(),
                    Via::New(n) => n.clone(),
                };
                return (format!("{}.{}", v, out), ATOM);
            }
        }
        // path into a named scope
        if !self.acme() && self.src() != Dialect::Acme && !s.export {
            let c = self.s.cont(s.body);
            let here = self.here();
            if c != 0 && !self.s.inside(here, c) {
                let mut path = vec![out];
                let mut b = c;
                while !self.s.inside(here, b) {
                    match self.s.bodies[b].label {
                        Some(l) => path.push(self.s.syms[l].out.clone()),
                        None => {
                            if self.s.is_cont(b) {
                                self.trouble(
                                    "Name in einem Block ohne eigenen Namen",
                                    "Name inside a block without a name",
                                );
                            }
                        }
                    }
                    b = self.s.cont(self.s.bodies[b].parent);
                }
                path.reverse();
                return (path.join("."), ATOM);
            }
        }
        (out, ATOM)
    }

    /// Body that is being printed.
    fn here(&self) -> usize {
        self.cur_body.last().copied().unwrap_or(0)
    }

    fn un(&mut self, op: UnOp, a: &Expr, w: W) -> (String, u8) {
        let _ = w;
        match op {
            UnOp::Neg => (format!("-{}", self.p(a, W::Num, UNARY + 1)), UNARY),
            UnOp::Not => (
                format!(
                    "{}{}",
                    if self.acme() { "!" } else { "~" },
                    self.p(a, W::Num, UNARY + 1)
                ),
                UNARY,
            ),
            UnOp::LNot => {
                if self.acme() {
                    (format!("{} = 0", self.p(a, W::Num, SHIFT)), CMP)
                } else {
                    (format!("!{}", self.p(a, W::Bool, UNARY + 1)), UNARY)
                }
            }
            UnOp::Lo | UnOp::Hi => {
                if let Expr::List(v) = a.strip() {
                    let l: Vec<Expr> = v
                        .iter()
                        .map(|x| Expr::Un(op, Box::new(x.clone())))
                        .collect();
                    return self.x(&Expr::List(l), W::Num);
                }
                let min = if self.kick() { UNARY + 1 } else { ADD };
                let c = if op == UnOp::Lo { "<" } else { ">" };
                (format!("{}{}", c, self.p(a, W::Trunc, min)), LOHI)
            }
            UnOp::Bank => (
                format!("({} >> 16) & $ff", self.p(a, W::Trunc, SHIFT + 1)),
                BIT,
            ),
        }
    }

    fn known(&self, e: &Expr) -> Option<f64> {
        self.s.eval(e)
    }

    fn bin(&mut self, op: BinOp, a: &Expr, b: &Expr, w: W) -> (String, u8) {
        use BinOp::*;
        let kick = self.kick();
        let acme = self.acme();
        let from_kick = self.src() == Dialect::Kick;
        // strings
        if matches!(op, Add | Concat) && (self.is_str(a) || self.is_str(b) || op == Concat) {
            let (x, y) = (self.p(a, W::Num, ADD), self.p(b, W::Num, ADD + 1));
            if self.tass() {
                return (format!("{} .. {}", x, y), SHIFT);
            }
            if kick && op == Concat && !self.is_str(a) {
                self.trouble(
                    "Listen verketten: in KickAss bitte mit .addAll() schreiben",
                    "Joining lists: please use .addAll() in KickAss",
                );
            }
            if acme && !(self.is_str(a) && self.is_str(b)) && op == Add {
                self.trouble(
                    "Text und Zahl verketten geht in ACME nicht",
                    "ACME cannot join text and numbers",
                );
            }
            return (format!("{} + {}", x, y), ADD);
        }
        // the assemblers round negative results in different directions
        if matches!(op, Div | IDiv | Mod)
            && !(self.s.is_float(a) || self.s.is_float(b))
            && !from_kick
        {
            let e = Expr::bin(op, a.clone(), b.clone());
            let neg = self.s.range(a).is_some_and(|r| r.0 < 0.0)
                || self.s.range(b).is_some_and(|r| r.0 < 0.0);
            if neg {
                match self.known(&e) {
                    Some(v) => {
                        return (format!("{}", v as i64), if v < 0.0 { UNARY } else { ATOM })
                    }
                    None => self.trouble(
                        "Division mit negativen Zahlen: die Assembler runden verschieden",
                        "Division of negative numbers: the assemblers round differently",
                    ),
                }
            }
        }
        match op {
            Div | IDiv => {
                let fl = self.s.is_float(a) || self.s.is_float(b);
                let exact = match (self.known(a), self.known(b)) {
                    (Some(x), Some(y)) if y != 0.0 => x % y == 0.0,
                    _ => false,
                };
                if op == IDiv && acme {
                    let (x, y) = (self.p(a, W::Num, MUL), self.p(b, W::Num, MUL + 1));
                    return (format!("{} DIV {}", x, y), MUL);
                }
                if !from_kick && kick && (!fl || op == IDiv) && w != W::Trunc && !exact {
                    let (x, y) = (self.p(a, W::Num, MUL), self.p(b, W::Num, MUL + 1));
                    return (format!("floor({} / {})", x, y), ATOM);
                }
                if from_kick && !kick && !fl && w != W::Trunc && !exact {
                    let y = match b.strip() {
                        Expr::Num {
                            v,
                            kind: NumKind::Dec | NumKind::Hex | NumKind::Bin,
                            ..
                        } => Some(format!("{}.0", v)),
                        _ => None,
                    };
                    if let Some(y) = y {
                        return (format!("{} / {}", self.p(a, W::Num, MUL), y), MUL);
                    }
                    let y = self.p(b, W::Num, MUL + 1);
                    return (format!("float({}) / {}", self.e(a), y), MUL);
                }
                let (x, y) = (self.p(a, W::Num, MUL), self.p(b, W::Num, MUL + 1));
                (format!("{} / {}", x, y), MUL)
            }
            Mod => {
                if kick {
                    return (format!("mod({}, {})", self.e(a), self.e(b)), ATOM);
                }
                let (x, y) = (self.whole(a, MUL), self.whole(b, MUL + 1));
                (format!("{} % {}", x, y), MUL)
            }
            Pow => {
                if kick {
                    return (format!("pow({}, {})", self.e(a), self.e(b)), ATOM);
                }
                let (x, y) = (self.p(a, W::Num, ATOM), self.p(b, W::Num, UNARY));
                (format!("{}{}{}", x, if acme { "^" } else { "**" }, y), POW)
            }
            Add | Sub => {
                let x = self.p(a, W::Num, ADD);
                let y = self.p(b, W::Num, ADD + 1);
                let sp = if x.len() + y.len() < 24
                    && matches!(a.strip(), Expr::Sym { .. } | Expr::Num { .. } | Expr::Pc)
                    && matches!(b.strip(), Expr::Num { .. } | Expr::Sym { .. })
                {
                    ""
                } else {
                    " "
                };
                (
                    format!(
                        "{}{}{}{}{}",
                        x,
                        sp,
                        if op == Add { "+" } else { "-" },
                        sp,
                        y
                    ),
                    ADD,
                )
            }
            Mul => {
                let (x, y) = (self.p(a, W::Num, MUL), self.p(b, W::Num, MUL + 1));
                (format!("{}*{}", x, y), MUL)
            }
            Shl | Shr | Lshr => {
                let (x, y) = (self.whole(a, ADD), self.whole(b, ADD));
                let o = match op {
                    Shl => "<<",
                    Lshr if self.tass() => ">>",
                    Lshr => ">>>",
                    _ => ">>",
                };
                if op == Lshr && self.tass() {
                    self.trouble(
                        "„>>>“ (vorzeichenlos schieben) bitte prüfen",
                        "Please check \">>>\" (unsigned shift)",
                    );
                }
                (format!("{} {} {}", x, o, y), SHIFT)
            }
            _ if op.is_cmp() => {
                let (x, y) = (self.p(a, W::Num, SHIFT), self.p(b, W::Num, SHIFT));
                let o = match op {
                    Lt => "<",
                    Le => "<=",
                    Gt => ">",
                    Ge => ">=",
                    Eq if acme => "=",
                    Eq => "==",
                    _ => "!=",
                };
                (format!("{} {} {}", x, o, y), CMP)
            }
            And | Or | Xor => {
                let both = self.is_bool(a) && self.is_bool(b);
                if kick && both && op != Xor {
                    let (x, y) = (self.p(a, W::Bool, CMP), self.p(b, W::Bool, CMP));
                    return (
                        format!("{} {} {}", x, if op == And { "&&" } else { "||" }, y),
                        LOGIC,
                    );
                }
                let o = match op {
                    And => "&",
                    Or => "|",
                    _ if acme => "XOR",
                    _ => "^",
                };
                let same = |e: &Expr| matches!(e, Expr::Bin(q, _, _) if *q == op);
                let x = if same(a) {
                    self.whole(a, BIT)
                } else {
                    self.whole(a, SHIFT)
                };
                let y = self.whole(b, SHIFT);
                (format!("{} {} {}", x, o, y), BIT)
            }
            LAnd | LOr => {
                if acme {
                    let one = |s: &mut Self, e: &Expr| {
                        if s.is_bool(e) {
                            s.p(e, W::Bool, ATOM)
                        } else {
                            format!("({} != 0)", s.p(e, W::Num, SHIFT))
                        }
                    };
                    let (x, y) = (one(self, a), one(self, b));
                    return (
                        format!("{} {} {}", x, if op == LAnd { "&" } else { "|" }, y),
                        BIT,
                    );
                }
                let (x, y) = (self.p(a, W::Bool, CMP), self.p(b, W::Bool, CMP));
                (
                    format!("{} {} {}", x, if op == LAnd { "&&" } else { "||" }, y),
                    LOGIC,
                )
            }
            _ => unreachable!(),
        }
    }

    /// Operand of an integer operation: fractions are cut first.
    fn whole(&mut self, e: &Expr, min: u8) -> String {
        if !self.kick() && self.s.is_float(e) {
            let s = self.e(e);
            return if s.starts_with("int(") && closes_at_end(&s[3..]) {
                s
            } else {
                format!("int({})", s)
            };
        }
        self.p(e, W::Num, min)
    }

    fn call(&mut self, f: &str, a: &[Expr], w: W) -> (String, u8) {
        let (kick, acme, tass) = (self.kick(), self.acme(), self.tass());
        // user functions
        if let Some(i) = self.s.func(f) {
            let mut a = a.to_vec();
            if let (false, Some(x)) = (tass, self.s.funcs.get(&i)) {
                for p in x.0.iter().skip(a.len()) {
                    a.extend(self.s.syms[*p].expr.clone());
                }
            }
            let a = &a[..];
            if self.s.funcs.get(&i).is_some_and(|x| !x.2.is_empty()) {
                let whole = Expr::Call(f.into(), a.to_vec());
                if let Some(v) = self.s.range(&whole).filter(|r| r.0 == r.1).map(|r| r.0) {
                    if self.note.is_none() {
                        self.note = Some(format!("{}()", f));
                    }
                    return (
                        if v.fract() == 0.0 {
                            format!("{}", v as i64)
                        } else {
                            format!("{}", v)
                        },
                        if v < 0.0 { UNARY } else { ATOM },
                    );
                }
                self.broken(&format!("Funktion „{}()“ mit mehreren Anweisungen: Ergebnis kann hier nicht berechnet werden", f), &format!("Function \"{}()\" with several statements: the result cannot be calculated here", f));
            } else if !acme {
                let l: Vec<String> = a.iter().map(|x| self.e(x)).collect();
                return (
                    format!("{}({})", self.s.syms[i].out.clone(), l.join(", ")),
                    ATOM,
                );
            }
            if let Some((ids, ret)) = self.funcs.get(&i).cloned() {
                let mut m = HashMap::new();
                for (k, id) in ids.iter().enumerate() {
                    if let Some(x) = a.get(k) {
                        // arguments are evaluated outside of the function
                        m.insert(*id, Mode::Addr(self.freeze(x)));
                    }
                }
                self.order_subst.push(m);
                let s = self.x(&ret, w);
                self.order_subst.pop();
                return (format!("({})", s.0), ATOM);
            }
        }
        let canon = match f {
            "arcsin" => "asin",
            "arccos" => "acos",
            "arctan" => "atan",
            "int" => "trunc",
            "toRadians" => "rad",
            "toDegrees" => "deg",
            "signum" => "sign",
            "size" if self.src() == Dialect::Tass => "len",
            "toIntString" | "str" => "decstr",
            f => f,
        };
        let deg = 180.0 / std::f64::consts::PI;
        match (canon, a) {
            ("pi", _) => (
                if kick {
                    "PI".into()
                } else if tass {
                    "pi".into()
                } else {
                    "3.141592653589793".into()
                },
                ATOM,
            ),
            ("true", _) | ("false", _) => (
                if acme {
                    if f == "true" {
                        "1".into()
                    } else {
                        "0".into()
                    }
                } else {
                    f.into()
                },
                ATOM,
            ),
            ("defined", [Expr::Str(n)]) => {
                if tass {
                    return (n.clone(), ATOM);
                }
                let known = self.s.syms.iter().any(|s| s.name == *n);
                (if known { "1".into() } else { "0".into() }, ATOM)
            }
            ("mod", [x, y]) => {
                let e = Expr::bin(BinOp::Mod, x.clone(), y.clone());
                self.bin_expr(&e, w)
            }
            ("pow", [x, y]) if !kick => {
                let e = Expr::bin(BinOp::Pow, x.clone(), y.clone());
                self.bin_expr(&e, w)
            }
            ("sin" | "cos" | "tan", [x]) => (format!("{}({})", canon, self.arg_float(x)), ATOM),
            ("asin" | "acos" | "atan", [x]) => {
                let n = if acme {
                    format!("arc{}", &canon[1..])
                } else {
                    canon.to_string()
                };
                (format!("{}({})", n, self.arg_float(x)), ATOM)
            }
            ("rad", [x]) => match self.dst() {
                Dialect::Kick => (format!("toRadians({})", self.e(x)), ATOM),
                Dialect::Tass => (format!("rad({})", self.e(x)), ATOM),
                _ => (format!("{} * {}", self.p(x, W::Num, MUL), 1.0 / deg), MUL),
            },
            ("deg", [x]) => match self.dst() {
                Dialect::Kick => (format!("toDegrees({})", self.e(x)), ATOM),
                Dialect::Tass => (format!("deg({})", self.e(x)), ATOM),
                _ => (format!("{} * {}", self.p(x, W::Num, MUL), deg), MUL),
            },
            ("trunc" | "floor", [x]) => {
                if let Expr::Bin(BinOp::Div, p, q) = x.strip() {
                    // floor(a/b) of whole numbers is the normal division there
                    if !kick
                        && self.src() == Dialect::Kick
                        && !self.s.is_float(p)
                        && !self.s.is_float(q)
                    {
                        let (p, q) = (self.p(p, W::Num, MUL), self.p(q, W::Num, MUL + 1));
                        return (format!("{} / {}", p, q), MUL);
                    }
                    if kick && self.src() != Dialect::Kick && !self.s.is_float(x) {
                        return self.x(x, W::Num);
                    }
                }
                if !self.s.is_float(x) && self.src() != Dialect::Kick {
                    return self.x(x, w);
                }
                let s = self.e(x);
                if kick {
                    let neg = self.s.range(x).is_none_or(|r| r.0 < 0.0);
                    if canon == "trunc" && neg {
                        if w == W::Trunc {
                            return self.x(x, w);
                        }
                        return (format!("({0} < 0 ? ceil({0}) : floor({0}))", s), ATOM);
                    }
                    return (format!("floor({})", s), ATOM);
                }
                if tass {
                    return (
                        format!(
                            "{}({})",
                            if canon == "trunc" { "trunc" } else { "floor" },
                            s
                        ),
                        ATOM,
                    );
                }
                let neg = canon == "floor" && self.s.range(x).is_none_or(|r| r.0 < 0.0);
                (
                    if neg {
                        format!("(int({} + 65536) - 65536)", s)
                    } else {
                        format!("int({})", s)
                    },
                    ATOM,
                )
            }
            ("round", [x]) => {
                let s = self.e(x);
                if acme {
                    let neg = self.s.range(x).is_none_or(|r| r.0 < 0.0);
                    return (
                        if neg {
                            format!("(int({} + 65536.5) - 65536)", s)
                        } else {
                            format!("int({} + 0.5)", s)
                        },
                        ATOM,
                    );
                }
                if tass {
                    return (format!("floor({} + 0.5)", s), ATOM);
                }
                (format!("round({})", s), ATOM)
            }
            ("ceil", [x]) => {
                let s = self.p(x, W::Num, ADD);
                (
                    if acme {
                        format!("(65536 - int(65536 - ({})))", s)
                    } else {
                        format!("ceil({})", s)
                    },
                    ATOM,
                )
            }
            ("float", [x]) => {
                if kick {
                    return self.x(x, W::Num);
                }
                (format!("float({})", self.e(x)), ATOM)
            }
            ("abs", [x]) => {
                if acme {
                    let s = self.p(x, W::Num, ATOM);
                    return (format!("{} * (({} >= 0) * 2 - 1)", s, s), MUL);
                }
                (format!("abs({})", self.e(x)), ATOM)
            }
            ("min" | "max", [x, y]) => {
                if kick {
                    return (format!("{}({}, {})", canon, self.e(x), self.e(y)), ATOM);
                }
                let (x, y) = (self.p(x, W::Num, ATOM), self.p(y, W::Num, ATOM));
                if tass {
                    return (
                        format!("({} {} {})", x, if canon == "min" { "<?" } else { ">?" }, y),
                        ATOM,
                    );
                }
                let c = if canon == "min" { "<" } else { ">" };
                (
                    format!("(({x} {c} {y}) * {x} + (1 - ({x} {c} {y})) * {y})"),
                    ATOM,
                )
            }
            ("sqrt", [x]) => {
                if acme {
                    return (format!("float({})^0.5", self.e(x)), POW);
                }
                (format!("sqrt({})", self.e(x)), ATOM)
            }
            ("log" | "log10" | "exp", [x]) if !acme => (format!("{}({})", canon, self.e(x)), ATOM),
            ("sign", [x]) if !acme => (
                format!("{}({})", if kick { "signum" } else { "sign" }, self.e(x)),
                ATOM,
            ),
            ("random", []) if !acme => ("random()".into(), ATOM),
            ("len", [x]) => {
                let s = self.p(x, W::Num, ATOM);
                (
                    if kick {
                        format!("{}.size()", s)
                    } else {
                        format!("len({})", s)
                    },
                    ATOM,
                )
            }
            ("addr" | "address", [x]) => self.x(x, w),
            ("List", []) => self.x(&Expr::List(vec![]), w),
            ("nullstr", [x]) => self.x(x, w),
            ("decstr", [x, ..]) if kick => (format!("toIntString({})", self.e(x)), ATOM),
            ("decstr", [x, ..]) if tass => (format!("format(\"%d\", {})", self.whole(x, 0)), ATOM),
            ("format", [Expr::Str(t), x]) if t.starts_with('%') && t.ends_with('d') => {
                self.call("decstr", std::slice::from_ref(x), w)
            }
            ("toHexString", [x]) if tass => (format!("format(\"%x\", {})", self.e(x)), ATOM),
            _ => {
                self.broken(
                    &format!("Funktion „{}()“ gibt es im Ziel nicht", f),
                    &format!("Function \"{}()\" does not exist in the target", f),
                );
                let l: Vec<String> = a.iter().map(|x| self.e(x)).collect();
                (format!("{}({})", f, l.join(", ")), ATOM)
            }
        }
    }

    fn bin_expr(&mut self, e: &Expr, w: W) -> (String, u8) {
        if let Expr::Bin(op, a, b) = e {
            return self.bin(*op, a, b, w);
        }
        unreachable!()
    }

    /// Replace parameters that are being substituted right now.
    fn freeze(&self, e: &Expr) -> Expr {
        let mut e = e.clone();
        let sub = &self.order_subst;
        e.walk_mut(&mut |x| {
            if let Expr::Sym { id: Some(i), .. } = x {
                if let Some(Mode::Addr(v)) = sub.iter().rev().find_map(|s| s.get(i)) {
                    *x = Expr::Paren(Box::new(v.clone()));
                }
            }
        });
        e
    }

    /// ACME calculates `i*360/256` with whole numbers; angles need fractions.
    fn arg_float(&mut self, x: &Expr) -> String {
        self.e(x)
    }

    fn quote(&self, t: &str) -> String {
        match self.dst() {
            Dialect::Acme => format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")),
            Dialect::Tass => format!("\"{}\"", t.replace('"', "\"\"")),
            Dialect::Kick => {
                if t.contains('"') {
                    format!("@\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
                } else {
                    format!("\"{}\"", t)
                }
            }
        }
    }

    fn chr(&mut self, c: char, code: Option<u8>) -> String {
        let Some(v) = code else {
            self.trouble(
                &format!("Wert des Zeichens „{}“ ist nicht sicher bekannt", c),
                &format!("Value of the character \"{}\" is not known for sure", c),
            );
            return format!("'{}'", c);
        };
        let same = match self.enc {
            Some(e) => enc::code(e, c) == Some(v),
            None => (0x20..0x40).contains(&(c as u32)),
        };
        if same && c != '\'' && c != '\\' && (c as u32) >= 0x20 && (c as u32) < 0x7f {
            return format!("'{}'", c);
        }
        if !c.is_control() {
            self.note = Some(match self.note.take() {
                Some(n) => format!("{}, '{}'", n, c),
                None => format!("'{}'", c),
            });
        }
        format!("${:02x}", v)
    }

    // ---- operands -------------------------------------------------------

    /// An address must not look like an indirect mode.
    fn addr(&self, mut s: String) -> String {
        if s.starts_with('(') {
            if self.kick() {
                return hard_brackets(&s);
            }
            while s.starts_with('(') && closes_at_end(&s) {
                s = s[1..s.len() - 1].to_string();
            }
        }
        s
    }

    fn subst_mode(&self, m: &Mode) -> Option<Mode> {
        if let Mode::Addr(e) = m {
            if let Expr::Sym { id: Some(i), .. } = e.strip() {
                return self
                    .order_subst
                    .iter()
                    .rev()
                    .find_map(|s| s.get(i))
                    .cloned();
            }
        }
        None
    }

    fn mode(&mut self, m: &Mode) -> String {
        if let Some(m) = self.subst_mode(m) {
            let save = self.order_subst.pop();
            let s = self.mode(&m);
            self.order_subst.extend(save);
            return s;
        }
        self.trim = self.acme() && self.src() != Dialect::Acme;
        let r = match m {
            Mode::None => String::new(),
            Mode::Imm(e) => {
                let over = self.src() == Dialect::Kick
                    && !self.kick()
                    && self.known(e).is_some_and(|v| !(-128.0..256.0).contains(&v));
                self.trim = false;
                let mut label = false;
                e.walk(&mut |x| {
                    label |= matches!(x, Expr::Sym { id: Some(i), .. } if self.s.syms[*i].kind == SK::Label);
                });
                // Kick cuts every value to 8 bits
                let over = over
                    || label
                        && self.src() == Dialect::Kick
                        && !self.kick()
                        && !matches!(
                            e.strip(),
                            Expr::Un(UnOp::Lo | UnOp::Hi | UnOp::Bank, _)
                                | Expr::Bin(BinOp::And | BinOp::Mod | BinOp::Sub, ..)
                        );
                if over {
                    format!("#<{}", self.p(e, W::Trunc, UNARY + 1))
                } else if self.is_str(e) {
                    self.e(e)
                } else {
                    let s = self.t(e);
                    if self.s.is_float(e) && self.tass() {
                        format!("#int({})", s)
                    } else {
                        format!("#{}", s)
                    }
                }
            }
            Mode::Addr(e) => {
                let s = self.t(e);
                self.addr(s)
            }
            Mode::AddrX(e) | Mode::AddrY(e) => {
                let s = self.t(e);
                format!(
                    "{},{}",
                    self.addr(s),
                    if matches!(m, Mode::AddrX(_)) {
                        "x"
                    } else {
                        "y"
                    }
                )
            }
            Mode::Ind(e) => format!("({})", self.t(e)),
            Mode::IndX(e) => format!("({},x)", self.t(e)),
            Mode::IndY(e) => format!("({}),y", self.t(e)),
            Mode::Two(a, b) => format!("{},{}", self.t(a), self.t(b)),
        };
        self.trim = false;
        r
    }

    fn instr(&mut self, mn: &str, mode: &Mode, force: Force) -> String {
        let real = self.subst_mode(mode).unwrap_or_else(|| mode.clone());
        let imm = matches!(real, Mode::Imm(_));
        let name = match ops::name(self.dst(), mn, imm) {
            Ok(n) => n.to_string(),
            Err(op) => {
                let b = if self.acme() { "!byte" } else { ".byte" };
                self.note = Some(mn.to_string());
                return match &real {
                    Mode::Imm(e) => format!("{} ${:02x}, {}", b, op, self.t(e)),
                    _ => format!("{} ${:02x}", b, op),
                };
            }
        };
        let force = match self.inline_order {
            Some(n) => self.s.force(mn, &real, force, n),
            None => force,
        };
        let o = self.mode(mode);
        let (pre, post) = match (self.dst(), force) {
            (_, Force::No) => ("", ""),
            (Dialect::Acme, Force::Zp) => ("+1", ""),
            (Dialect::Acme, Force::Abs) => ("+2", ""),
            (Dialect::Tass, Force::Zp) => ("", "@b "),
            (Dialect::Tass, Force::Abs) => ("", "@w "),
            (Dialect::Kick, Force::Zp) => (".zp", ""),
            (Dialect::Kick, Force::Abs) => (".abs", ""),
        };
        if o.is_empty() {
            name
        } else {
            format!("{}{} {}{}", name, pre, post, o)
        }
    }

    // ---- data -----------------------------------------------------------

    fn flatten(&self, items: &[Expr]) -> Vec<Expr> {
        let mut v = vec![];
        for e in items {
            match e {
                Expr::List(l) => v.extend(self.flatten(l)),
                Expr::Un(op, a) if matches!(a.strip(), Expr::List(_)) => {
                    if let Expr::List(l) = a.strip() {
                        v.extend(
                            self.flatten(l)
                                .into_iter()
                                .map(|x| Expr::Un(*op, Box::new(x))),
                        );
                    }
                }
                Expr::Paren(a) if matches!(**a, Expr::List(_)) => {
                    v.extend(self.flatten(std::slice::from_ref(a)))
                }
                e => v.push(e.clone()),
            }
        }
        v
    }

    /// One value of a data line, limited to its size where the target checks.
    fn item(&mut self, e: &Expr, size: usize) -> String {
        if let Expr::Str(t) = e {
            if t.chars().count() == 1 {
                let c = t.chars().next().unwrap();
                return self.chr(c, enc::code(self.src_enc, c));
            }
        }
        let s = self.t(e);
        if self.kick() || size > 2 {
            return s;
        }
        let max = if size == 1 { 256.0 } else { 65536.0 };
        let min = match self.dst() {
            Dialect::Acme => -max / 2.0,
            _ => 0.0,
        };
        let strict = self.src() == Dialect::Tass; // already checked there
        let wrap = match self.s.range(e) {
            Some((a, b)) => a < min || b >= max,
            None if strict => false,
            None => {
                // a difference may be negative, everything else is trusted
                let mut risky = false;
                let mut var = false;
                e.walk(&mut |x| match x {
                    Expr::Bin(BinOp::Sub, _, b) => {
                        risky |= size == 1 || !matches!(b.strip(), Expr::Num { .. })
                    }
                    Expr::Un(UnOp::Neg, _) => risky = true,
                    Expr::Bin(BinOp::Mul | BinOp::Shl | BinOp::Add, ..) if size == 1 => var = true,
                    Expr::Call(..) => var = true,
                    _ => {}
                });
                if matches!(
                    e.strip(),
                    Expr::Un(UnOp::Lo | UnOp::Hi | UnOp::Bank, _)
                        | Expr::Bin(BinOp::And | BinOp::Mod, ..)
                ) {
                    false
                } else {
                    risky && self.tass() || (risky || var) && self.src() == Dialect::Kick
                }
            }
        };
        if !wrap {
            return if self.tass() && self.s.is_float(e) {
                format!("int({})", self.e(e))
            } else {
                s
            };
        }
        let m = if size == 1 { "$ff" } else { "$ffff" };
        let s = self.whole(e, ADD);
        format!("{} & {}", s, m)
    }

    fn data(&mut self, size: usize, be: bool, items: &[Expr]) -> Lines {
        let items = self.flatten(items);
        let a = self.acme();
        if size == 1
            || size == 2 && !be
            || !be && size == 3 && !self.kick()
            || size == 4 && !be
            || a
        {
            let l: Vec<String> = items.iter().map(|e| self.item(e, size)).collect();
            let d = match (self.dst(), size, be) {
                (Dialect::Acme, 1, _) => "!byte",
                (Dialect::Acme, 2, false) => "!word",
                (Dialect::Acme, 2, true) => "!be16",
                (Dialect::Acme, 3, false) => "!le24",
                (Dialect::Acme, 3, true) => "!be24",
                (Dialect::Acme, _, false) => "!le32",
                (Dialect::Acme, _, true) => "!be32",
                (_, 1, _) => ".byte",
                (_, 2, _) => ".word",
                (_, 3, _) => ".long",
                _ => ".dword",
            };
            return vec![format!("{} {}", d, l.join(", "))];
        }
        // byte by byte
        let mut l = vec![];
        for e in &items {
            let mut parts: Vec<String> = (0..size)
                .map(|k| match k {
                    0 => self.x(&Expr::Un(UnOp::Lo, Box::new(e.clone())), W::Num).0,
                    1 => self.x(&Expr::Un(UnOp::Hi, Box::new(e.clone())), W::Num).0,
                    k => {
                        let s = self.p(e, W::Trunc, SHIFT + 1);
                        format!("({} >> {}) & $ff", s, k * 8)
                    }
                })
                .collect();
            if be {
                parts.reverse();
            }
            l.extend(parts);
        }
        vec![format!(".byte {}", l.join(", "))]
    }

    fn set_enc(&mut self, e: Enc, out: &mut Lines) {
        if self.enc == Some(e) || self.acme() {
            return;
        }
        self.enc = Some(e);
        let n = match e {
            Enc::TassNone => ".enc \"none\"",
            Enc::TassScreen => ".enc \"screen\"",
            Enc::Raw if self.tass() => {
                self.raw_enc_used = true;
                ".enc \"ascii_raw\""
            }
            Enc::Raw => ".encoding \"ascii\"",
            Enc::KickPetMixed => ".encoding \"petscii_mixed\"",
            Enc::KickPetUpper => ".encoding \"petscii_upper\"",
            Enc::KickScrMixed => ".encoding \"screencode_mixed\"",
            Enc::KickScrUpper => ".encoding \"screencode_upper\"",
            _ => return,
        };
        out.push(n.to_string());
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        items: &[Expr],
        e: Enc,
        null: bool,
        plen: bool,
        shift: bool,
        xor: &Option<Expr>,
    ) -> Lines {
        enum Seg {
            S(String),
            E(String),
            X(String),
        }
        let xv = match xor {
            Some(x) => match self.known(x) {
                Some(v) => v as i64 as u8,
                None => {
                    self.trouble(
                        "!scrxor mit unbekanntem Wert",
                        "!scrxor with an unknown value",
                    );
                    0
                }
            },
            None => 0,
        };
        let te = enc::target(e, self.dst());
        // bytes with the character they came from
        enum B {
            C(u8, Option<char>),
            E(Expr),
        }
        let mut v: Vec<B> = vec![];
        for it in self.flatten(items) {
            let s = match &it {
                Expr::Str(t) => t.clone(),
                Expr::Chr { c, .. } => c.to_string(),
                Expr::Call(f, a) if f == "nullstr" => match a.first() {
                    Some(Expr::Str(t)) => format!("{}\u{E000}", t),
                    _ => String::new(),
                },
                x => match self.static_str(x) {
                    Some(s) => s,
                    None => {
                        v.push(B::E(x.clone()));
                        continue;
                    }
                },
            };
            for c in s.chars() {
                let u = c as u32;
                // ACME works with the bytes of the UTF-8 file
                if self.src() == Dialect::Acme && u > 126 && !(0xE000..0xE100).contains(&u) {
                    let mut buf = [0; 4];
                    for b in c.encode_utf8(&mut buf).bytes() {
                        v.push(B::C(b ^ xv, None));
                    }
                    continue;
                }
                if (0xE000..0xE100).contains(&u) {
                    v.push(B::C((u - 0xE000) as u8 ^ xv, None));
                } else if u < 32 {
                    v.push(B::C(u as u8 ^ xv, None));
                } else if let Some(b) = enc::code(e, c) {
                    v.push(B::C(b ^ xv, Some(c)));
                } else {
                    self.trouble(
                        &format!("Zeichen „{}“: Wert in der Zeichentabelle des Originals nicht sicher bekannt", c),
                        &format!("Character \"{}\": value in the character table of the original is not known for sure", c),
                    );
                    v.push(B::C(enc::code(Enc::AcmeScr, c).unwrap_or(0x3f), None));
                }
            }
        }
        if shift {
            if let Some(B::C(b, _)) = v.last_mut() {
                *b |= 0x80;
            }
        }
        if null {
            v.push(B::E(Expr::int(0)));
        }
        if plen {
            v.insert(0, B::E(Expr::int(v.len() as i64)));
        }
        let mut segs: Vec<Seg> = vec![];
        let mut any = false;
        let mut lines = vec![];
        let has_str = v.iter().any(|b| match b {
            B::C(b, c) => enc::decode(te, *b, *c).is_some() && c.is_some(),
            B::E(e) => self.is_str(e),
        });
        let neutral = v.iter().all(|b| match b {
            B::C(b, Some(c)) => (0x20..0x40).contains(&(*c as u32)) && *b == *c as u8,
            B::C(_, None) => true,
            B::E(e) => !self.is_str(e),
        });
        if has_str && !neutral {
            self.set_enc(te, &mut lines);
        }
        for b in v {
            match b {
                B::C(b, c) => match c.and_then(|c| enc::decode(te, b, Some(c))) {
                    Some(c) => {
                        any = true;
                        if let Some(Seg::S(s)) = segs.last_mut() {
                            s.push(c);
                        } else {
                            segs.push(Seg::S(c.to_string()));
                        }
                    }
                    None => segs.push(Seg::E(format!("${:02x}", b))),
                },
                B::E(x) => {
                    // a text of unknown length keeps Kick from resolving anything behind it
                    if let (true, Expr::Call(f, a)) = (!self.tass(), &x) {
                        if matches!(f.as_str(), "decstr" | "toIntString" | "format" | "str") {
                            let n = a.last().cloned().unwrap_or(Expr::int(0));
                            let n = if f == "decstr" || f == "toIntString" {
                                a[0].clone()
                            } else {
                                n
                            };
                            for d in self.digits(&n) {
                                segs.push(Seg::E(d));
                            }
                            continue;
                        }
                    }
                    if self.is_str(&x) {
                        any = true;
                        let s = self.e(&x);
                        segs.push(Seg::X(s));
                    } else {
                        let s = self.item(&x, 1);
                        segs.push(Seg::E(s));
                    }
                }
            }
        }
        if segs.is_empty() {
            return lines;
        }
        if self.kick() {
            // one string per .text; numbers go to .byte
            let mut nums: Vec<String> = vec![];
            for s in segs {
                match s {
                    Seg::E(n) => nums.push(n),
                    Seg::S(_) | Seg::X(_) => {
                        if !nums.is_empty() {
                            lines.push(format!(".byte {}", nums.join(", ")));
                            nums.clear();
                        }
                        match s {
                            Seg::S(t) => lines.push(format!(".text {}", self.quote(&t))),
                            Seg::X(t) => lines.push(format!(".text {}", t)),
                            _ => {}
                        }
                    }
                }
            }
            if !nums.is_empty() {
                lines.push(format!(".byte {}", nums.join(", ")));
            }
            return lines;
        }
        let l: Vec<String> = segs
            .into_iter()
            .map(|s| match s {
                Seg::S(t) => self.quote(&t),
                Seg::X(t) | Seg::E(t) => t,
            })
            .collect();
        let d = match (self.dst(), any) {
            (Dialect::Acme, false) => "!byte",
            (Dialect::Acme, _) => match te {
                Enc::AcmePet => "!pet",
                Enc::AcmeScr => "!scr",
                _ => "!text",
            },
            (_, false) => ".byte",
            _ => ".text",
        };
        lines.push(format!("{} {}", d, l.join(", ")));
        lines
    }

    fn static_str(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Str(s) => Some(s.clone()),
            Expr::Paren(a) => self.static_str(a),
            Expr::Chr { c, .. } => Some(c.to_string()),
            Expr::Bin(BinOp::Add | BinOp::Concat, a, b) if self.is_str(e) => {
                Some(format!("{}{}", self.str_or_num(a)?, self.str_or_num(b)?))
            }
            Expr::Call(f, a) if matches!(f.as_str(), "decstr" | "toIntString") => {
                Some(format!("{}", self.known(a.first()?)? as i64))
            }
            Expr::Call(f, a) if f == "format" => match (a.first()?, a.get(1)) {
                (Expr::Str(t), Some(x)) if t == "%d" || t == "%4d" || t == "%5d" => {
                    let v = self.known(x)? as i64;
                    let w = t[1..t.len() - 1].parse::<usize>().unwrap_or(0);
                    Some(format!("{:>w$}", v, w = w))
                }
                _ => None,
            },
            Expr::Call(f, a) if f == "toHexString" => {
                let w = a.get(1).and_then(|x| self.known(x)).unwrap_or(0.0) as usize;
                Some(format!("{:0w$x}", self.known(a.first()?)? as i64, w = w))
            }
            _ => None,
        }
    }
    fn str_or_num(&self, e: &Expr) -> Option<String> {
        if let Some(s) = self.static_str(e) {
            return Some(s);
        }
        self.known(e)
            .filter(|v| v.fract() == 0.0)
            .map(|v| format!("{}", v as i64))
    }

    /// Decimal digits of an address (`SYS` lines).
    fn digits(&mut self, e: &Expr) -> Vec<String> {
        if let Some(v) = self.known(e) {
            return (v as i64)
                .to_string()
                .bytes()
                .map(|b| format!("${:02x}", b))
                .collect();
        }
        let base = match e.strip() {
            Expr::Sym { id: Some(i), .. } => self.s.syms[*i].base as i64,
            _ => self.org,
        };
        let n = if base >= 10000 { 5 } else { 4 };
        let s = self.p(e, W::Num, MUL);
        self.msg(
            Level::Info,
            &format!("Adresse als Text: {} Ziffern, einzeln berechnet.", n),
            &format!("Address as text: {} digits, calculated one by one.", n),
        );
        if self.kick() {
            return (0..n)
                .rev()
                .map(|k| format!("$30 + mod(floor({} / {}), 10)", s, 10i64.pow(k)))
                .collect();
        }
        (0..n)
            .rev()
            .map(|k| {
                let d = 10i64.pow(k);
                if k == n - 1 {
                    format!("$30 + {}/{}", s, d)
                } else if d == 1 {
                    format!("$30 + {}%10", s)
                } else {
                    format!("$30 + {}/{}%10", s, d)
                }
            })
            .collect()
    }

    // ---- statements -----------------------------------------------------

    fn label_text(&self, l: &Label) -> Option<String> {
        match l {
            Label::Named { id: Some(i), .. } if self.s.syms[*i].anon.is_some() => {
                self.label_text(&Label::Anon {
                    name: String::new(),
                    plus: true,
                    minus: true,
                    id: Some(*i),
                })
            }
            Label::Named { id, name } => {
                let s = match id {
                    Some(i) => {
                        let s = &self.s.syms[*i];
                        if self.kick() && s.export {
                            format!("@{}", s.out)
                        } else {
                            s.out.clone()
                        }
                    }
                    None => name.clone(),
                };
                Some(if self.tass() { s } else { format!("{}:", s) })
            }
            Label::Anon { id, .. } => {
                let s = &self.s.syms[(*id)?];
                let a = s.anon.as_ref()?;
                if a.named {
                    return Some(if self.tass() {
                        s.out.clone()
                    } else {
                        format!("{}:", s.out)
                    });
                }
                Some(match self.dst() {
                    Dialect::Kick => "!:".into(),
                    Dialect::Tass => (if a.plus { "+" } else { "-" }).into(),
                    Dialect::Acme => (if a.plus { "+" } else { "-" }).repeat(a.level),
                })
            }
        }
    }

    /// Print labels, operation lines and the comment of a statement.
    fn put(&mut self, st: &Stmt, ops: Lines) {
        let mut labels: Vec<String> = st
            .labels
            .iter()
            .filter_map(|l| self.label_text(l))
            .collect();
        let mut com = st.comment.clone();
        if let Some(n) = self.note.take() {
            if com.is_none() && !ops.is_empty() {
                com = Some(Comment {
                    col: 0,
                    text: format!(" {}", n),
                });
            }
        }
        let indent = self.ind(st);
        let last = labels.pop();
        for l in labels {
            self.push(format!("{}{}", indent, l));
        }
        let mut lines = vec![];
        match (last, ops.is_empty()) {
            (Some(l), true) => lines.push(format!("{}{}", indent, l)),
            (Some(l), false) => {
                let first_dir = ops[0].starts_with(".enc");
                let src_len = st.labels.last().map_or(0, |x| match x {
                    Label::Named { name, .. } => name.chars().count(),
                    Label::Anon { name, .. } => name.chars().count().max(1),
                });
                // keep the column of the operation where possible
                let gap = if st.gap.contains('\t') {
                    st.gap.clone()
                } else {
                    let want = src_len + st.gap.len();
                    " ".repeat(want.saturating_sub(l.chars().count()).max(1))
                };
                let body = if st.gap.contains('\t') {
                    format!("{}\t", indent)
                } else {
                    " ".repeat(column(&indent) + l.chars().count() + gap.len())
                };
                if st.first {
                    self.indent = body.clone();
                }
                let mut it = ops.into_iter();
                if first_dir {
                    // encoding switch goes in front of the label
                    lines.push(format!("{}{}", body, it.next().unwrap()));
                }
                if let Some(o) = it.next() {
                    lines.push(format!("{}{}{}{}", indent, l, gap, o));
                } else {
                    lines.push(format!("{}{}", indent, l));
                }
                lines.extend(it.map(|o| format!("{}{}", body, o)));
            }
            (None, _) => {
                if st.first && !ops.is_empty() {
                    self.indent = indent.clone();
                }
                lines.extend(ops.into_iter().map(|o| format!("{}{}", indent, o)));
            }
        }
        if lines.is_empty() {
            match com {
                Some(c) => self.push(format!("{}{}{}", indent, self.cm(), c.text)),
                None => {
                    if matches!(st.kind, Kind::Empty) {
                        self.push(String::new())
                    }
                }
            }
            return;
        }
        if let Some(c) = com {
            let w = column(&lines[0]);
            let pad = c.col.saturating_sub(w).max(1);
            let m = self.cm();
            lines[0].push_str(&format!("{}{}{}", " ".repeat(pad), m, c.text));
        }
        for l in lines {
            self.push(l);
        }
    }

    fn ind(&self, st: &Stmt) -> String {
        if st.first {
            st.indent.clone()
        } else {
            self.indent.clone()
        }
    }

    fn end_line(&mut self, ind: &str, t: &str, b: &Body) {
        self.line = b.end_line;
        let c = match &b.end_comment {
            Some(c) => format!(" {}{}", self.cm(), c.text),
            None => String::new(),
        };
        self.push(format!("{}{}{}", ind, t, c));
    }

    fn body(&mut self, b: &Body, ind: &str) {
        let save = (self.indent.clone(), self.enc);
        self.indent = format!("{}    ", ind);
        // the block may run in another order than it is written
        self.enc = if self.acme() { Some(Enc::Raw) } else { None };
        self.cur_body.push(b.sid);
        self.stmts(&b.stmts);
        self.cur_body.pop();
        self.indent = save.0;
        self.enc = if self.acme() || self.enc.is_none() && !uses_text(b) {
            save.1
        } else {
            None
        };
    }

    fn stmts(&mut self, v: &[Stmt]) {
        let mut i = 0;
        while i < v.len() {
            let st = &v[i];
            // Kick: "* = $0400 virtual" lasts until the next "*="
            if let Kind::Org {
                virt: true, expr, ..
            } = &st.kind
            {
                let mut j = i + 1;
                while j < v.len() && !matches!(v[j].kind, Kind::Org { .. }) {
                    j += 1;
                }
                self.line = st.line;
                self.virt(st, expr, &v[i + 1..j]);
                i = j;
                continue;
            }
            self.stmt(st, &v[..i]);
            i += 1;
        }
    }

    fn virt(&mut self, st: &Stmt, addr: &Expr, v: &[Stmt]) {
        let ind = self.ind(st);
        let a = self.e(addr);
        match self.dst() {
            Dialect::Tass => {
                self.push(format!("{}.virtual {}", ind, a));
                self.stmts(v);
                self.push(format!("{}.endvirtual", ind));
            }
            Dialect::Kick => {
                self.unroll += 1;
                let n = format!("pc_{}", self.unroll);
                self.push(format!("{}.label {} = *", ind, n));
                self.push(format!("{}* = {} virtual", ind, a));
                self.stmts(v);
                self.push(format!("{}* = {}", ind, n));
            }
            Dialect::Acme => {
                // ACME has no areas without output: labels become constants
                let mut off = 0i64;
                for s in v {
                    self.line = s.line;
                    for l in &s.labels {
                        if let Some(t) = self.label_text(l) {
                            let t = t.trim_end_matches(':').to_string();
                            self.push(format!(
                                "{}{} = {}",
                                self.ind(s),
                                t,
                                if off == 0 {
                                    a.clone()
                                } else {
                                    format!("{} + {}", a, off)
                                }
                            ));
                        }
                    }
                    let size = match &s.kind {
                        Kind::Empty | Kind::Drop(_) => Some(0.0),
                        Kind::Reserve { count } => self.known(count),
                        Kind::Fill { count, size, .. } => {
                            self.known(count).map(|c| c * *size as f64)
                        }
                        Kind::Data { size, items, .. } => Some((size * items.len()) as f64),
                        Kind::Assign { .. } => {
                            self.stmt(s, &[]);
                            Some(0.0)
                        }
                        _ => None,
                    };
                    match size {
                        Some(n) => {
                            off += n as i64;
                            if s.labels.is_empty() && matches!(s.kind, Kind::Empty) {
                                self.stmt(s, &[]);
                            }
                        }
                        None => self.msg(Level::Warn, "Virtueller Bereich: diese Zeile kann in ACME nicht nachgebildet werden.", "Virtual area: this line cannot be rebuilt in ACME."),
                    }
                }
            }
        }
    }

    fn raw_line(&mut self, st: &Stmt, t: &str, de: &str, en: &str) {
        let ind = self.ind(st);
        let labels: Vec<String> = st
            .labels
            .iter()
            .filter_map(|l| self.label_text(l))
            .collect();
        for l in labels {
            self.push(format!("{}{}", ind, l));
        }
        let why = if self.german { de } else { en };
        self.push(format!("{}{} TODO: {}", ind, self.cm(), why));
        self.push(format!("{}{}   {}", ind, self.cm(), t));
        self.msg(
            Level::Error,
            &format!("{}: {}", de, t),
            &format!("{}: {}", en, t),
        );
    }

    fn stmt(&mut self, st: &Stmt, before: &[Stmt]) {
        self.foreign = st.file != self.file;
        self.line = st.line;
        self.problem = None;
        self.note = None;
        // several instructions on one source line stay together
        if !st.first
            && !self.tass()
            && matches!(st.kind, Kind::Instr { .. })
            && st.labels.is_empty()
        {
            if let Some(p) = before.last() {
                if p.line == st.line && matches!(p.kind, Kind::Instr { .. }) && p.comment.is_none()
                {
                    if let Kind::Instr {
                        mn, mode, force, ..
                    } = &st.kind
                    {
                        let s = self.instr(mn, mode, *force);
                        let sep = if self.kick() { "; " } else { " : " };
                        let cm = self.cm();
                        let c = st.comment.clone();
                        let o = self.outs[self.file].as_mut().unwrap();
                        if let Some(l) = o.text.last_mut() {
                            if !l.contains(cm) {
                                l.push_str(sep);
                                l.push_str(&s);
                                if let Some(c) = c {
                                    let pad = c.col.saturating_sub(column(l)).max(1);
                                    l.push_str(&format!("{}{}{}", " ".repeat(pad), cm, c.text));
                                }
                                self.finish_problem();
                                return;
                            }
                        }
                    }
                }
            }
        }
        self.stmt2(st);
        self.finish_problem();
    }

    fn finish_problem(&mut self) {
        if let Some((de, en)) = self.problem.take() {
            let l = if self.serious {
                Level::Error
            } else {
                Level::Warn
            };
            self.msg(l, &format!("{}.", de), &format!("{}.", en));
            if self.serious {
                let t = format!(
                    "{} TODO: {}",
                    self.cm(),
                    if self.german { &de } else { &en }
                );
                self.push(t);
            }
        }
        self.serious = false;
    }

    fn block_head(&mut self, st: &Stmt, head: String) -> String {
        let h = match self.dst() {
            Dialect::Tass => head,
            _ => format!("{} {{", head),
        };
        let mut s = st.clone();
        s.kind = Kind::Drop(String::new());
        self.put(&s, vec![h]);
        self.ind(st)
    }

    fn assign_line(
        &mut self,
        id: Option<Id>,
        name: &str,
        expr: &Expr,
        kind: &AssignKind,
    ) -> Option<String> {
        let Some(mut i) = id else {
            return Some(format!("{} = {}", name, self.e(expr)));
        };
        // assignment to a parameter of an inserted macro: the caller's variable
        if let Some(Mode::Addr(Expr::Sym { id: Some(t), .. })) =
            self.order_subst.iter().rev().find_map(|s| s.get(&i))
        {
            i = *t;
        }
        let s = self.s.syms[i].clone();
        if s.builtin {
            self.msg(
                Level::Info,
                &format!("„{}“ gibt es in KickAss schon mit demselben Wert.", s.out),
                &format!(
                    "\"{}\" already exists in KickAss with the same value.",
                    s.out
                ),
            );
            return Some(format!("// {} = {}", s.out, self.e(expr)));
        }
        self.trim = self.acme() && self.src() != Dialect::Acme;
        let e = self.e(expr);
        self.trim = false;
        let var = s.kind == SK::Var;
        let first = s.file == self.file && s.line == self.line;
        Some(match self.dst() {
            Dialect::Acme => {
                let in_loop = self.s.in_kind(s.body, BK::Loop).is_some();
                if var || in_loop {
                    format!("!set {} = {}", s.out, e)
                } else {
                    format!("{} = {}", s.out, e)
                }
            }
            Dialect::Tass => {
                if s.kind == SK::Param {
                    self.trouble(
                        "Zuweisung an einen Makro-Parameter",
                        "Assignment to a macro parameter",
                    );
                }
                let here = self.s.cont(self.here());
                if var {
                    let o =
                        if here != self.s.cont(s.body) && s.export || self.s.cont(s.body) != here {
                            "::="
                        } else {
                            ":="
                        };
                    format!("{} {} {}", s.out, o, e)
                } else {
                    format!("{} = {}", s.out, e)
                }
            }
            Dialect::Kick => {
                let at = if s.export && !s.predeclare { "@" } else { "" };
                if s.kind == SK::Param {
                    self.trouble(
                        "KickAss-Makros können keine Werte zurückgeben",
                        "KickAss macros cannot return values",
                    );
                }
                if var {
                    if s.predeclare || !first {
                        format!(".eval {} = {}", s.out, e)
                    } else {
                        format!(".var {}{} = {}", at, s.out, e)
                    }
                } else {
                    let mut late = *kind == AssignKind::Label && self.src() == Dialect::Kick
                        || s.refs.iter().any(|r| r.0 < s.order);
                    // only labels can be reached as block.name
                    late |= self
                        .s
                        .in_kind(s.body, BK::Block)
                        .is_some_and(|b| s.refs.iter().any(|r| !self.s.inside(r.1, b)))
                        && !self.is_str(expr);
                    expr.walk(&mut |x| match x {
                        Expr::Pc | Expr::Anon { .. } | Expr::Sym { id: None, .. } => late = true,
                        Expr::Sym { id: Some(j), .. } => {
                            let o = &self.s.syms[*j];
                            late |= o.kind == SK::Label
                                || o.kind == SK::Const
                                    && (o.order > s.order
                                        || self.s.eval(x).is_none()
                                            && !self.is_str(x)
                                            && !matches!(o.expr, Some(Expr::List(_))));
                        }
                        _ => {}
                    });
                    format!(
                        "{} {}{} = {}",
                        if late { ".label" } else { ".const" },
                        at,
                        s.out,
                        e
                    )
                }
            }
        })
    }

    fn stmt2(&mut self, st: &Stmt) {
        match &st.kind {
            Kind::Empty => self.put(st, vec![]),
            Kind::Encoding => {
                let mut s = st.clone();
                s.kind = Kind::Drop(String::new());
                self.put(&s, vec![]);
            }
            Kind::ImportOnce => {}
            Kind::Drop(t) => {
                let t = format!("{} {}", self.cm(), t);
                self.put(st, vec![t]);
            }
            Kind::Raw(t, de, en) => {
                let (t, de, en) = (t.clone(), de.clone(), en.clone());
                self.raw_line(st, &t, &de, &en);
            }
            Kind::Instr {
                mn,
                mode,
                force,
                arg_label,
            } => {
                let mut s = st.clone();
                if let Some((n, id)) = arg_label {
                    // label on the operand of self-modifying code
                    let n = id.map_or(n.clone(), |i| self.s.syms[i].out.clone());
                    let ind = self.ind(st);
                    let labels: Vec<String> = st
                        .labels
                        .iter()
                        .filter_map(|l| self.label_text(l))
                        .collect();
                    for l in labels {
                        self.push(format!("{}{}", ind, l));
                    }
                    s.labels.clear();
                    self.push(format!("{}{} = * + 1", ind, n));
                }
                let l = self.instr(mn, mode, *force);
                self.put(&s, vec![l]);
            }
            Kind::Assign {
                name,
                id,
                expr,
                kind,
            } => {
                // SID files: one constant per property
                if let Some(i) = id {
                    if self.s.syms[*i].media.is_some() {
                        let mut l = vec![format!(
                            "{} {}",
                            self.cm(),
                            self.s.syms[*i].media.as_ref().unwrap().file.clone()
                        )];
                        for m in self.s.syms[*i].members.clone() {
                            if self.s.syms[m].refs.is_empty() {
                                continue;
                            }
                            let v = self
                                .known(self.s.syms[m].expr.as_ref().unwrap())
                                .unwrap_or(0.0) as i64;
                            l.push(format!(
                                "{} = {}",
                                self.s.syms[m].out,
                                if v > 255 {
                                    format!("${:04x}", v)
                                } else {
                                    v.to_string()
                                }
                            ));
                        }
                        return self.put(st, l);
                    }
                }
                if let (Dialect::Acme | Dialect::Tass, Expr::Call(f, _)) = (self.dst(), expr) {
                    if matches!(
                        f.as_str(),
                        "LoadSid" | "LoadPicture" | "LoadBinary" | "Hashtable"
                    ) {
                        return self.raw_line(
                            st,
                            &format!("{} = {}(…)", name, f),
                            "Diese KickAss-Funktion liest Dateien beim Übersetzen und hat kein Gegenstück",
                            "This KickAss function reads files while assembling and has no counterpart",
                        );
                    }
                }
                let mut l = self.assign_line(*id, name, expr, kind);
                // keep the column of the equals sign
                if let (true, Some(t)) = (st.gap.len() > 1, &mut l) {
                    if let Some(p) = t.find('=') {
                        let n = t[..p].trim_end().chars().count();
                        let want =
                            name.chars().count() + st.gap.len() + if self.kick() { 7 } else { 0 };
                        if !t[..p].contains(':') {
                            *t = format!(
                                "{}{}{}",
                                t[..p].trim_end(),
                                " ".repeat(want.saturating_sub(n).max(1)),
                                &t[p..]
                            );
                        }
                    }
                }
                self.put(st, l.into_iter().collect());
            }
            Kind::Org { expr, name, .. } => {
                if let Some(v) = self.known(expr) {
                    self.org = v as i64;
                }
                let e = self.e(expr);
                let mut l = format!("* = {}", e);
                let mut s = st.clone();
                if let Some(n) = name {
                    if self.kick() {
                        l = format!("{} \"{}\"", l, n.replace('"', "'"));
                    } else if s.comment.is_none() {
                        s.comment = Some(Comment {
                            col: 0,
                            text: format!(" {}", n),
                        });
                    }
                }
                self.put(&s, vec![l]);
            }
            Kind::Data { size, be, items } => {
                let l = self.data(*size, *be, items);
                self.put(st, l);
            }
            Kind::Text {
                items,
                enc,
                null,
                plen,
                shift,
                xor,
            } => {
                let l = self.text(items, *enc, *null, *plen, *shift, xor);
                self.put(st, l);
            }
            Kind::Reserve { count } => {
                let c = self.t(count);
                let l = match self.dst() {
                    Dialect::Acme => format!("!skip {}", c),
                    Dialect::Tass => format!(".fill {}", c),
                    Dialect::Kick => format!(".fill {}, 0", c),
                };
                self.put(st, vec![l]);
            }
            Kind::Fill {
                count,
                value,
                size,
                var,
                lohi,
            } => self.fill(st, count, value, *size, *var, *lohi),
            Kind::Align {
                interval,
                rest,
                fill,
            } => self.align(st, interval, rest.as_ref(), fill.as_ref()),
            Kind::Binary { file, skip, len } => {
                let q = format!("\"{}\"", self.asset(file));
                let s = skip.as_ref().map(|e| self.e(e));
                let n = len.as_ref().map(|e| self.e(e));
                let l = match self.dst() {
                    Dialect::Acme => match (n, s) {
                        (None, None) => format!("!binary {}", q),
                        (Some(n), None) => format!("!binary {}, {}", q, n),
                        (n, Some(s)) => format!("!binary {}, {}, {}", q, n.unwrap_or_default(), s)
                            .replace(", , ", ",, "),
                    },
                    d => {
                        let k = if d == Dialect::Tass {
                            ".binary"
                        } else {
                            ".import binary"
                        };
                        match (s, n) {
                            (None, None) => format!("{} {}", k, q),
                            (Some(s), None) => format!("{} {}, {}", k, q, s),
                            (s, Some(n)) => {
                                format!("{} {}, {}, {}", k, q, s.unwrap_or_else(|| "0".into()), n)
                            }
                        }
                    }
                };
                self.put(st, vec![l]);
            }
            Kind::Include { file, idx, .. } => {
                let f = match idx {
                    Some(i) => self.path_to(&self.names[*i].clone()),
                    None => self.asset(file),
                };
                let l = match self.dst() {
                    Dialect::Acme => format!("!source \"{}\"", f),
                    Dialect::Tass => format!(".include \"{}\"", f),
                    Dialect::Kick => format!("#import \"{}\"", f),
                };
                let twice = idx.is_some_and(|i| self.outs[i].is_some() && self.s.files[i].once);
                if twice {
                    let l = format!("{} {}", self.cm(), l);
                    return self.put(st, vec![l]);
                }
                self.put(st, vec![l]);
                if let Some(i) = idx {
                    self.file(*i);
                }
            }
            Kind::If { branches, other } => self.cond(st, branches, other.as_ref()),
            Kind::For {
                var,
                id,
                kind,
                body,
            } => self.looping(st, var, *id, kind, body),
            Kind::While {
                cond,
                body,
                neg,
                post,
            } => {
                let c = if *neg {
                    Expr::Un(UnOp::LNot, Box::new(Expr::Paren(Box::new(cond.clone()))))
                } else {
                    cond.clone()
                };
                let c = self.x(&c, W::Bool).0;
                if *post {
                    return self.raw_line(
                        st,
                        &format!("do … while {}", c),
                        "Schleife mit Prüfung am Ende: bitte als while-Schleife schreiben",
                        "Loop with a check at the end: please write it as a while loop",
                    );
                }
                let h = match self.dst() {
                    Dialect::Acme => format!("!while {}", c),
                    Dialect::Tass => format!(
                        "{} {}",
                        if self.s.bodies[body.sid].labels {
                            ".bwhile"
                        } else {
                            ".while"
                        },
                        c
                    ),
                    Dialect::Kick => format!(".while ({})", c),
                };
                self.loop_body(st, h, body, ".endwhile");
            }
            Kind::Rept { count, body } => {
                let c = self.t(count);
                let h = match self.dst() {
                    Dialect::Acme => {
                        self.unroll += 1;
                        format!("!for rep_{}, 1, {}", self.unroll, c)
                    }
                    Dialect::Tass => format!(
                        "{} {}",
                        if self.s.bodies[body.sid].labels {
                            ".brept"
                        } else {
                            ".rept"
                        },
                        c
                    ),
                    Dialect::Kick => {
                        self.unroll += 1;
                        let v = format!("rep_{}", self.unroll);
                        format!(".for (var {v} = 0; {v} < {c}; {v}++)")
                    }
                };
                self.loop_body(st, h, body, ".endrept");
            }
            Kind::Macro {
                name,
                id,
                params,
                body,
                ..
            } => self.macro_def(st, name, *id, params, body),
            Kind::Call { name, id, args } => self.macro_call(st, name, *id, args),
            Kind::Return(_) | Kind::Section { .. } | Kind::DSection(_) => {}
            Kind::Func { name, body, .. } if !body.is_empty() => {
                self.msg(Level::Info, &format!("Funktion „{}()“: die Ergebnisse werden an jeder Stelle als Zahl eingesetzt.", name), &format!("Function \"{}()\": the results are inserted as numbers at every place.", name));
                let t = format!("{} function {}()", self.cm(), name);
                self.put(st, vec![t]);
            }
            Kind::Func {
                id,
                params,
                ret,
                sid,
                ..
            } => {
                self.cur_body.push(*sid);
                self.func_def(st, *id, params, ret);
                self.cur_body.pop();
            }
            Kind::Scope {
                name,
                id,
                kind,
                body,
            } => self.scope(st, name.as_deref(), *id, kind, body),
            Kind::ZoneSwitch(n) => {
                let t = match n {
                    Some(n) => format!("{} zone {}", self.cm(), n),
                    None => format!("{} zone", self.cm()),
                };
                self.put(st, vec![t]);
            }
            Kind::PseudoPc { addr, body } => {
                let a = self.e(addr);
                let h = match self.dst() {
                    Dialect::Acme => format!("!pseudopc {}", a),
                    Dialect::Tass => format!(".logical {}", a),
                    Dialect::Kick => format!(".pseudopc {}", a),
                };
                let ind = self.block_head(st, h);
                self.body(body, &ind);
                let t = if self.tass() { ".endlogical" } else { "}" };
                self.end_line(&ind, t, body);
            }
            Kind::Virtual { body } => {
                let v = &body.stmts;
                if let Some(Stmt {
                    kind: Kind::Org { expr, .. },
                    ..
                }) = v.first()
                {
                    let e = expr.clone();
                    self.virt(st, &e, &v[1..]);
                } else {
                    self.raw_line(
                        st,
                        ".virtual",
                        "Virtueller Bereich ohne Adresse",
                        "Virtual area without an address",
                    );
                }
            }
            Kind::Weak { body } => {
                if self.tass() {
                    self.put(st, vec![".weak".into()]);
                    self.stmts(&body.stmts);
                    let ind = self.ind(st);
                    self.end_line(&ind, ".endweak", body);
                    return;
                }
                for s in &body.stmts {
                    if let (true, Kind::Assign { id: Some(i), .. }) = (self.acme(), &s.kind) {
                        let n = self.s.syms[*i].out.clone();
                        let ind = self.ind(s);
                        self.line = s.line;
                        self.push(format!("{}!ifndef {} {{", ind, n));
                        self.stmt(s, &[]);
                        self.push(format!("{}}}", ind));
                    } else {
                        self.stmt(s, &[]);
                    }
                }
            }
            Kind::Msg { level, cond, items } => self.message(st, level, cond.as_ref(), items),
            Kind::Cpu(c) => {
                let c02 = c.contains("c02");
                let l = match self.dst() {
                    Dialect::Acme => format!(
                        "!cpu {}",
                        if c02 {
                            "65c02"
                        } else if c == "6502" && self.src() == Dialect::Tass {
                            "6502"
                        } else {
                            "6510"
                        }
                    ),
                    Dialect::Tass => format!(
                        ".cpu \"{}\"",
                        if c02 {
                            "65c02"
                        } else if c == "6502" && self.src() == Dialect::Acme {
                            "6502"
                        } else {
                            "6502i"
                        }
                    ),
                    Dialect::Kick => format!(".cpu {}", if c02 { "_65c02" } else { "_6502" }),
                };
                if matches!(c.as_str(), "65816" | "65ce02" | "4502" | "m65") {
                    self.trouble(
                        "Dieser Prozessor wird nicht unterstützt, nur 6502/6510 und 65C02",
                        "This processor is not supported, only 6502/6510 and 65C02",
                    );
                }
                self.put(st, vec![l]);
            }
            Kind::Define(n) => {
                let l = match self.dst() {
                    Dialect::Kick => format!("#define {}", n),
                    _ => format!("{} = 1", n),
                };
                self.put(st, vec![l]);
            }
        }
    }

    fn func_def(&mut self, st: &Stmt, id: Option<Id>, params: &[Param], ret: &Expr) {
        let out = id.map_or(String::new(), |i| self.s.syms[i].out.clone());
        let ps: Vec<String> = params
            .iter()
            .map(|p| p.id.map_or(p.name.clone(), |i| self.s.syms[i].out.clone()))
            .collect();
        match self.dst() {
            Dialect::Acme => {
                if let Some(i) = id {
                    self.funcs.insert(
                        i,
                        (params.iter().filter_map(|p| p.id).collect(), ret.clone()),
                    );
                }
                let e = self.e(ret);
                let t = format!("; {}({}) = {}", out, ps.join(", "), e);
                self.msg(Level::Info, "ACME kennt keine eigenen Funktionen: die Rechnung wird an jeder Stelle eingesetzt.", "ACME has no user functions: the calculation is inserted at every place.");
                self.put(st, vec![t]);
            }
            Dialect::Tass => {
                let e = self.e(ret);
                self.put(st, vec![format!("{} .function {}", out, ps.join(", "))]);
                let ind = self.ind(st);
                self.push(format!("{}    .endfunction {}", ind, e));
            }
            Dialect::Kick => {
                let e = self.e(ret);
                self.put(st, vec![format!(".function {}({}) {{", out, ps.join(", "))]);
                let ind = self.ind(st);
                self.push(format!("{}    .return {}", ind, e));
                self.push(format!("{}}}", ind));
            }
        }
    }

    fn message(&mut self, st: &Stmt, level: &MsgLevel, cond: Option<&Expr>, items: &[Expr]) {
        // "a" + x  ->  "a", x
        fn split(s: &Emit, e: &Expr, v: &mut Vec<Expr>) {
            match e {
                Expr::Bin(BinOp::Add | BinOp::Concat, a, b) if s.is_str(e) => {
                    split(s, a, v);
                    split(s, b, v);
                }
                Expr::Call(f, a)
                    if matches!(f.as_str(), "toHexString" | "toIntString") && !a.is_empty() =>
                {
                    v.push(a[0].clone())
                }
                Expr::Paren(a) => split(s, a, v),
                e => v.push(e.clone()),
            }
        }
        let mut parts = vec![];
        items.iter().for_each(|e| split(self, e, &mut parts));
        let l: Vec<String> = parts
            .iter()
            .map(|e| match e {
                Expr::Chr { c, .. } => self.quote(&c.to_string()),
                e => self.p(e, W::Num, if self.kick() { ADD + 1 } else { 0 }),
            })
            .collect();
        self.note = None;
        let t = if self.kick() {
            let mut t = l.join(" + ");
            if !parts
                .first()
                .is_some_and(|p| self.is_str(p) || matches!(p, Expr::Chr { .. }))
            {
                t = format!("\"\" + {}", t);
            }
            t
        } else {
            l.join(", ")
        };
        let line = match (self.dst(), level) {
            (Dialect::Kick, MsgLevel::Error) => format!(".error {}", t),
            (Dialect::Kick, _) => format!(".print {}", t),
            (Dialect::Tass, MsgLevel::Error) => format!(".error {}", t),
            (Dialect::Tass, MsgLevel::Warn) => format!(".warn {}", t),
            (Dialect::Acme, MsgLevel::Error) => format!("!error {}", t),
            (Dialect::Acme, MsgLevel::Warn) => format!("!warn {}", t),
            // plain output while assembling: only a comment there
            (_, MsgLevel::Info) => {
                self.problem = None;
                self.serious = false;
                let l = format!("{} print: {}", self.cm(), t);
                return self.put(st, vec![l]);
            }
        };
        let Some(c) = cond else {
            return self.put(st, vec![line]);
        };
        if self.tass() {
            let c = self.x(c, W::Bool).0;
            let l = format!(
                ".c{} {}, {}",
                &line[1..].split(' ').next().unwrap_or("error"),
                c,
                t
            );
            return self.put(st, vec![l]);
        }
        let c = self.x(c, W::Bool).0;
        if self.kick() && *level == MsgLevel::Error {
            // .if must be known in the first pass, .errorif need not
            return self.put(st, vec![format!(".errorif {}, {}", c, t)]);
        }
        let l = if self.acme() {
            format!("!if {} {{ {} }}", c, line)
        } else {
            format!(".if ({}) {{ {} }}", c, line)
        };
        self.put(st, vec![l]);
    }

    fn scope(
        &mut self,
        st: &Stmt,
        name: Option<&str>,
        id: Option<Id>,
        kind: &ScopeKind,
        body: &Body,
    ) {
        let out = id.map(|i| self.s.syms[i].out.clone());
        // 64tass leaves out procedures nobody uses
        let unused = *kind == ScopeKind::Proc
            && !self.tass()
            && id.is_some_and(|i| {
                !self.s.syms[i]
                    .refs
                    .iter()
                    .any(|r| !self.s.inside(r.1, body.sid))
                    && !self.path_used(body.sid)
            });
        if unused {
            self.msg(
                Level::Info,
                &format!("„{}“ (.proc) wird nirgends benutzt. 64tass lässt es weg, hier ist es deshalb abgeschaltet.", name.unwrap_or("")),
                &format!("\"{}\" (.proc) is never used. 64tass leaves it out, so it is switched off here.", name.unwrap_or("")),
            );
            let ind = self.ind(st);
            self.push(format!(
                "{}{}",
                ind,
                if self.acme() {
                    "!if 0 {"
                } else {
                    ".if (false) {"
                }
            ));
        }
        match self.dst() {
            _ if *kind == ScopeKind::Zone => {
                let t = format!("{} zone {}", self.cm(), name.unwrap_or(""));
                self.put(st, vec![t.trim_end().to_string()]);
                self.flat(body);
                if body.end_comment.is_some() {
                    let ind = self.ind(st);
                    self.end_line(&ind, "", body);
                }
            }
            Dialect::Acme => {
                let mut s = st.clone();
                s.kind = Kind::Empty;
                if *kind != ScopeKind::Namespace {
                    if let Some(i) = id {
                        s.labels.push(Label::Named {
                            name: name.unwrap_or("").into(),
                            id: Some(i),
                        });
                    }
                }
                if !s.labels.is_empty() || s.comment.is_some() {
                    self.put(&s, vec![]);
                }
                self.flat(body);
            }
            Dialect::Tass if *kind == ScopeKind::Namespace => {
                self.put(st, vec![format!("; namespace {}", name.unwrap_or(""))]);
                self.flat(body);
            }
            Dialect::Tass => {
                let w = match kind {
                    ScopeKind::Proc => ("proc", "endproc"),
                    _ => ("block", "endblock"),
                };
                let h = match &out {
                    Some(o) => format!("{} .{}", o, w.0),
                    None => format!(".{}", w.0),
                };
                let ind = self.block_head(st, h);
                self.body(body, &ind);
                self.end_line(&ind, &format!(".{}", w.1), body);
            }
            Dialect::Kick => {
                let h = match (&out, kind) {
                    (Some(o), ScopeKind::Namespace) => format!(".namespace {}", o),
                    (Some(o), _) => format!("{}:", o),
                    _ => String::new(),
                };
                let mut s = st.clone();
                s.kind = Kind::Drop(String::new());
                self.put(&s, vec![format!("{} {{", h).trim_start().to_string()]);
                let ind = self.ind(st);
                self.body(body, &ind);
                self.end_line(&ind, "}", body);
            }
        }
        if unused {
            let ind = self.ind(st);
            self.push(format!("{}}}", ind));
        }
    }

    fn dir(&self) -> String {
        let n = &self.names[self.file];
        n.rfind('/')
            .map_or(String::new(), |p| n[..p + 1].to_string())
    }

    /// Path of a file as the target wants it. ACME starts at the main file,
    /// the others at the file that contains the line.
    fn path_to(&self, full: &str) -> String {
        if self.acme() {
            return full.to_string();
        }
        let d = self.dir();
        let mut from: Vec<&str> = d.split('/').filter(|x| !x.is_empty()).collect();
        let mut to: Vec<&str> = full.split('/').collect();
        while !from.is_empty() && to.len() > 1 && from[0] == to[0] {
            from.remove(0);
            to.remove(0);
        }
        format!("{}{}", "../".repeat(from.len()), to.join("/"))
    }

    /// Binary or unknown file: looked up next to its source first.
    fn asset(&self, file: &str) -> String {
        let d = self.dir();
        if d.is_empty() {
            return file.to_string();
        }
        let near = crate::parse::normalize(&format!("{}{}", d, file));
        let is_near = (self.s.load)(&near).is_some();
        match (is_near, self.acme()) {
            (true, true) => near,
            (true, false) => file.to_string(),
            (false, _) if (self.s.load)(file).is_some() => self.path_to(file),
            _ => file.to_string(),
        }
    }

    /// Is anything inside this body used from outside?
    fn path_used(&self, sid: usize) -> bool {
        self.s
            .syms
            .iter()
            .any(|s| self.s.inside(s.body, sid) && s.refs.iter().any(|r| !self.s.inside(r.1, sid)))
    }

    fn flat(&mut self, body: &Body) {
        self.cur_body.push(body.sid);
        self.stmts(&body.stmts);
        self.cur_body.pop();
    }

    fn align(&mut self, st: &Stmt, iv: &Expr, rest: Option<&Expr>, fill: Option<&Expr>) {
        let n = self.known(iv);
        let less = match minus_one(iv) {
            Some(e) => self.e(&e),
            None => format!("{}-1", self.p(iv, W::Num, ADD)),
        };
        if n.is_some_and(|n| n < 1.0 || (n as i64) & (n as i64 - 1) != 0) {
            self.trouble(
                "Ausrichtung ist keine Zweierpotenz",
                "Alignment is not a power of two",
            );
        }
        let zero = fill.is_none_or(|f| self.known(f) == Some(0.0));
        let f = fill.map_or("0".to_string(), |f| self.e(f));
        let r = rest.map(|r| self.p(r, W::Num, ADD + 1));
        let l = match self.dst() {
            Dialect::Acme => format!(
                "!align {}, {}, {}",
                less,
                r.unwrap_or_else(|| "0".into()),
                f
            ),
            Dialect::Tass if r.is_none() => {
                let i = self.e(iv);
                if zero {
                    format!(".align {}", i)
                } else {
                    format!(".align {}, {}", i, f)
                }
            }
            Dialect::Kick if r.is_none() && zero => format!(".align {}", self.e(iv)),
            _ => format!(
                ".fill ({} - *) & {}, {}",
                r.unwrap_or_else(|| "0".into()),
                if n.is_some() {
                    less
                } else {
                    format!("({})", less)
                },
                f
            ),
        };
        self.put(st, vec![l]);
    }

    fn fill(
        &mut self,
        st: &Stmt,
        count: &Expr,
        value: &Expr,
        size: usize,
        var: Option<Id>,
        lohi: bool,
    ) {
        let used = var.is_some_and(|v| !self.s.syms[v].refs.is_empty());
        let c = self.t(count);
        // .fill n, [a,b,c]: the whole list n times
        let list: Vec<Expr> = match value.strip() {
            Expr::List(l) if var.is_some() => l.clone(),
            _ => vec![],
        };
        if let (false, Some(n)) = (list.is_empty(), self.known(count)) {
            if n * list.len() as f64 <= 64.0 {
                let mut items = vec![];
                for k in 0..n as i64 {
                    for e in &list {
                        let mut e = e.clone();
                        e.walk_mut(&mut |x| {
                            if matches!(x, Expr::Sym { id, .. } if id.is_some() && *id == var) {
                                *x = Expr::int(k);
                            }
                        });
                        items.push(e);
                    }
                }
                let lines: Lines = items
                    .chunks(16)
                    .flat_map(|c| self.data(size, false, c))
                    .collect();
                return self.put(st, lines);
            }
        }
        let list_form = !list.is_empty();
        if !used && size == 1 && !lohi && !list_form {
            let v = self.item(value, 1);
            let l = if self.acme() {
                format!("!fill {}, {}", c, v)
            } else {
                format!(".fill {}, {}", c, v)
            };
            return self.put(st, vec![l]);
        }
        if self.kick() {
            // cannot happen from other dialects
            let v = self.e(value);
            return self.put(st, vec![format!(".fillword {}, {}", c, v)]);
        }
        if self.known(count) == Some(0.0) {
            return self.put(st, vec![]);
        }
        let i = var.map_or("i".into(), |v| self.s.syms[v].out.clone());
        let head = |s: &mut Self| -> String {
            if s.acme() {
                let e = match minus_one(count) {
                    Some(e) => s.e(&e),
                    None => format!("{}-1", s.p(count, W::Num, ADD)),
                };
                format!("!for {}, 0, {}", i, e)
            } else {
                format!(".for {i} := 0, {i} < {c}, {i} += 1")
            }
        };
        let mut lines: Lines = vec![];
        let one = |s: &mut Self, v: &Expr, lines: &mut Lines| {
            let h = head(s);
            let d = match v {
                Expr::List(l) => l
                    .iter()
                    .map(|e| s.item(e, size))
                    .collect::<Vec<_>>()
                    .join(", "),
                v => s.item(v, size),
            };
            let w = match (s.acme(), size) {
                (true, 1) => "!byte",
                (true, _) => "!word",
                (_, 1) => ".byte",
                _ => ".word",
            };
            if s.acme() {
                lines.push(format!("{} {{ {} {} }}", h, w, d));
            } else {
                lines.push(h);
                lines.push(format!("    {} {}", w, d));
                lines.push(".endfor".into());
            }
        };
        if lohi {
            let members = match st.labels.last() {
                Some(Label::Named { id: Some(i), .. }) => self.s.syms[*i].members.clone(),
                _ => vec![],
            };
            let lab = |s: &Self, k: usize| {
                members.get(k).map(|m| {
                    if s.acme() {
                        format!("{}:", s.s.syms[*m].out)
                    } else {
                        s.s.syms[*m].out.clone()
                    }
                })
            };
            let v = Expr::Paren(Box::new(value.clone()));
            lines.extend(lab(self, 0));
            one(self, &Expr::Un(UnOp::Lo, Box::new(v.clone())), &mut lines);
            lines.extend(lab(self, 1));
            one(self, &Expr::Un(UnOp::Hi, Box::new(v)), &mut lines);
        } else {
            one(self, value.strip(), &mut lines);
        }
        if !st.labels.is_empty() {
            let mut s = st.clone();
            s.kind = Kind::Empty;
            self.put(&s, vec![]);
            let mut s = st.clone();
            s.labels.clear();
            s.comment = None;
            return self.put(&s, lines);
        }
        self.put(st, lines);
    }

    fn loop_body(&mut self, st: &Stmt, head: String, body: &Body, end: &str) {
        let zone = self.acme() && self.s.bodies[body.sid].labels;
        let head = if zone {
            format!("{} {{ !zone", head)
        } else {
            head
        };
        if zone
            && self.s.in_kind(body.sid, BK::Macro).is_some()
            && self.s.bodies[body.sid].uses_param
        {
            self.trouble(
                "Schleife mit Marken in einem Makro: ACME sieht die Makro-Parameter in der Schleife nicht",
                "Loop with labels inside a macro: ACME does not see the macro parameters inside the loop",
            );
        }
        let ind = self.block_head(st, head);
        self.body(body, &ind);
        let t = if self.tass() {
            end.to_string()
        } else if zone {
            "} }".into()
        } else {
            "}".into()
        };
        self.end_line(&ind, &t, body);
    }

    fn looping(&mut self, st: &Stmt, var: &str, id: Option<Id>, kind: &LoopKind, body: &Body) {
        let v = id.map_or(var.to_string(), |i| self.s.syms[i].out.clone());
        let labels = self.s.bodies[body.sid].labels;
        let one = |e: &Expr| -> Expr { plus_one(e) };
        // everything as start / condition / step
        let mut simple: Option<(Expr, Expr, bool)> = None; // start, last value, up
        match kind {
            LoopKind::Range { start, end } => {
                let down =
                    matches!((self.known(start), self.known(end)), (Some(a), Some(b)) if a > b);
                if down && self.src() == Dialect::Tass {
                    // range(5, 2) is empty
                    return self.put(st, vec![format!("{} {}", self.cm(), "empty loop")]);
                }
                simple = Some((start.clone(), end.clone(), !down));
            }
            LoopKind::C { init, cond, step } => {
                if let (Expr::Bin(op, l, r), Expr::Bin(so, sl, sr)) = (cond.strip(), &step.1) {
                    let is_v = |e: &Expr| matches!(e.strip(), Expr::Sym { id: i, .. } if *i == id && id.is_some());
                    let by1 = is_v(sl) && self.known(sr) == Some(1.0);
                    let up = *so == BinOp::Add;
                    if is_v(l) && by1 && matches!(so, BinOp::Add | BinOp::Sub) {
                        let last = match (op, up) {
                            (BinOp::Lt, true) => Some(minus_one(r).unwrap_or_else(|| {
                                Expr::bin(BinOp::Sub, Expr::Paren(r.clone()), Expr::int(1))
                            })),
                            (BinOp::Le, true) | (BinOp::Ge, false) => Some((**r).clone()),
                            (BinOp::Gt, false) => Some(one(r)),
                            _ => None,
                        };
                        simple = last.map(|l| (init.clone(), l, up));
                    }
                }
            }
            LoopKind::In(list) => {
                let l = self.e(list);
                let h = match self.dst() {
                    Dialect::Acme => format!("!for {} in {}", v, l),
                    Dialect::Tass => {
                        format!("{} {} in {}", if labels { ".bfor" } else { ".for" }, v, l)
                    }
                    Dialect::Kick => {
                        self.unroll += 1;
                        let n = self.unroll;
                        let ind = self.block_head(
                            st,
                            format!(".for (var n_{n} = 0; n_{n} < {l}.size(); n_{n}++)"),
                        );
                        self.push(format!("{}    .var {} = {}.get(n_{})", ind, v, l, n));
                        self.body(body, &ind);
                        return self.end_line(&ind, "}", body);
                    }
                };
                return self.loop_body(st, h, body, ".endfor");
            }
        }
        if self.acme() {
            // "!for" with an empty range would count down
            let runs = id.and_then(|i| self.s.samples.get(&i)).map(|s| s.len());
            if runs == Some(0) {
                self.msg(
                    Level::Info,
                    "Die Schleife hat keine Durchläufe und entfällt.",
                    "The loop never runs and is left out.",
                );
                let ind = self.block_head(st, "!if 0".into());
                self.body(body, &ind);
                return self.end_line(&ind, "}", body);
            }
            if let Some((a, b, _)) = &simple {
                let (a, b) = (self.e(a), self.e(b));
                return self.loop_body(st, format!("!for {}, {}, {}", v, a, b), body, "");
            }
            if let LoopKind::C { init, cond, step } = kind {
                let i = self.e(init);
                let c = self.x(cond, W::Bool).0;
                let s = self.e(&step.1);
                let ind = self.ind(st);
                self.push(format!("{}!set {} = {}", ind, v, i));
                let head = if labels {
                    format!("!while {} {{ !zone", c)
                } else {
                    format!("!while {}", c)
                };
                let ind = self.block_head(st, head);
                self.body(body, &ind);
                self.push(format!("{}    !set {} = {}", ind, v, s));
                self.end_line(&ind, if labels { "} }" } else { "}" }, body);
            }
            return;
        }
        let (i, c, s) = match (&simple, kind) {
            (Some((a, b, up)), _) => {
                let a = self.e(a);
                // i <= n-1  ->  i < n
                let lt = match b.strip() {
                    Expr::Num {
                        v,
                        kind: NumKind::Dec,
                        ..
                    } if *up => Some(Expr::int(*v as i64 + 1)),
                    Expr::Num {
                        v,
                        kind: NumKind::Hex,
                        ..
                    } if *up => Some(Expr::hex(*v as i64 + 1)),
                    Expr::Bin(BinOp::Sub, l, r) if *up && self.known(r) == Some(1.0) => {
                        Some((**l).clone())
                    }
                    _ => None,
                };
                let c = match lt {
                    Some(e) => format!("{} < {}", v, self.p(&e, W::Num, SHIFT)),
                    None => format!(
                        "{} {} {}",
                        v,
                        if *up { "<=" } else { ">=" },
                        self.p(b, W::Num, SHIFT)
                    ),
                };
                (
                    a,
                    c,
                    if self.kick() {
                        format!("{}{}", v, if *up { "++" } else { "--" })
                    } else {
                        format!("{} {} 1", v, if *up { "+=" } else { "-=" })
                    },
                )
            }
            (None, LoopKind::C { init, cond, step }) => {
                let c = self.x(cond, W::Bool).0;
                let s = self.e(&step.1);
                (
                    self.e(init),
                    c,
                    format!("{} {} {}", v, if self.tass() { ":=" } else { "=" }, s),
                )
            }
            _ => return,
        };
        let h = if self.tass() {
            format!(
                "{} {} := {}, {}, {}",
                if labels { ".bfor" } else { ".for" },
                v,
                i,
                c,
                s
            )
        } else {
            format!(".for (var {} = {}; {}; {})", v, i, c, s)
        };
        self.loop_body(st, h, body, ".endfor");
    }

    fn static_if(&mut self, st: &Stmt, branches: &[(Cond, Body)], other: Option<&Body>) {
        let ind = self.ind(st);
        let mut names = vec![];
        for (c, _) in branches {
            self.unroll += 1;
            let n = format!("IF_{}", self.unroll);
            let (yes, t) = match c {
                Cond::Expr(e) => (
                    self.known(e).is_some_and(|v| v != 0.0),
                    self.x(e, W::Bool).0,
                ),
                Cond::IfDef(x, id) => (id.is_some(), format!("ifdef {}", x)),
                Cond::IfNDef(x, id) => (id.is_none(), format!("ifndef {}", x)),
            };
            self.push(format!("{}{} {} = ({})", ind, self.cm(), n, t));
            if yes {
                self.push(format!("{}#define {}", ind, n));
            }
            names.push(n);
        }
        self.msg(
            Level::Info,
            "Beide Zweige definieren denselben Namen. Die Bedingung ist deshalb beim Übersetzen fest entschieden (#define).",
            "Both branches define the same name, so the condition was decided while translating (#define).",
        );
        for (k, (n, (_, b))) in names.iter().zip(branches).enumerate() {
            let h = format!("{} {}", if k == 0 { "#if" } else { "#elif" }, n);
            if k == 0 {
                self.put(
                    &Stmt {
                        kind: Kind::Drop(String::new()),
                        ..st.clone()
                    },
                    vec![h],
                );
            } else {
                self.push(format!("{}{}", ind, h));
            }
            self.body(b, &ind);
        }
        let mut last = &branches[branches.len() - 1].1;
        if let Some(o) = other {
            self.push(format!("{}#else", ind));
            self.body(o, &ind);
            last = o;
        }
        self.end_line(&ind, "#endif", last);
    }

    fn cond(&mut self, st: &Stmt, branches: &[(Cond, Body)], other: Option<&Body>) {
        if branches.is_empty() {
            return self.raw_line(st, "if", "Bedingung fehlt", "Condition is missing");
        }
        let pre = self.s.bodies[branches[0].1.sid].kind == BK::PreIf;
        // "if not defined X: X = 5" is .weak in 64tass
        if self.tass() && branches.len() == 1 && other.is_none() {
            if let (Cond::IfNDef(n, None), b) = &branches[0] {
                let only = b.stmts.iter().all(|s| {
                    matches!(s.kind, Kind::Assign { .. } | Kind::Empty) && s.labels.is_empty()
                });
                if only
                    && b.stmts
                        .iter()
                        .any(|s| matches!(&s.kind, Kind::Assign { name, .. } if name == n))
                {
                    self.put(
                        &Stmt {
                            kind: Kind::Drop(String::new()),
                            ..st.clone()
                        },
                        vec![".weak".into()],
                    );
                    self.flat(b);
                    let ind = self.ind(st);
                    return self.end_line(&ind, ".endweak", b);
                }
            }
        }
        if let (true, [(Cond::Expr(c), b)], None) = (self.kick(), branches, other) {
            let v: Vec<&Stmt> = b
                .stmts
                .iter()
                .filter(|s| !matches!(s.kind, Kind::Empty))
                .collect();
            if let [Stmt {
                kind:
                    Kind::Msg {
                        level: MsgLevel::Error,
                        cond: None,
                        items,
                    },
                comment,
                ..
            }] = &v[..]
            {
                let mut s = st.clone();
                s.comment = s.comment.or(comment.clone());
                return self.message(&s, &MsgLevel::Error, Some(c), items);
            }
        }
        // decided while translating: "#if IF_1" with the condition as a comment
        if pre
            && self.kick()
            && self.src() != Dialect::Kick
            && branches.iter().any(|b| matches!(b.0, Cond::Expr(_)))
        {
            return self.static_if(st, branches, other);
        }
        let ind = self.ind(st);
        let n = branches.len();
        for (k, (c, b)) in branches.iter().enumerate() {
            let t = match c {
                Cond::Expr(e) if pre && self.kick() => self.x(e, W::Bool).0,
                Cond::Expr(e) => self.x(e, W::Bool).0,
                Cond::IfDef(name, id) | Cond::IfNDef(name, id) => {
                    let neg = matches!(c, Cond::IfNDef(..));
                    let out = match id {
                        Some(i) => self.s.syms[*i].out.clone(),
                        None => self.sym(name, None).0,
                    };
                    match self.dst() {
                        Dialect::Acme => format!("{}{}", if neg { "\u{1}n" } else { "\u{1}" }, out),
                        Dialect::Tass => {
                            let known = id.is_some_and(|i| self.s.syms[i].kind != SK::Define);
                            if known {
                                if neg { "false" } else { "true" }.to_string()
                            } else {
                                format!("{}{}", if neg { "!" } else { "" }, out)
                            }
                        }
                        Dialect::Kick => {
                            if pre {
                                format!("{}{}", if neg { "!" } else { "" }, out)
                            } else if neg {
                                "false".into()
                            } else {
                                "true".into()
                            }
                        }
                    }
                }
            };
            let first = k == 0;
            let head = match self.dst() {
                Dialect::Acme => {
                    let w = match t.strip_prefix('\u{1}') {
                        Some(r) => match r
                            .strip_prefix('n')
                            .filter(|_| matches!(c, Cond::IfNDef(..)))
                        {
                            Some(r) => format!("ifndef {}", r),
                            None => format!("ifdef {}", r),
                        },
                        None => format!("if {}", t),
                    };
                    if first {
                        format!("!{} {{", w)
                    } else {
                        format!("}} else {} {{", w)
                    }
                }
                Dialect::Tass => format!("{} {}", if first { ".if" } else { ".elsif" }, t),
                Dialect::Kick if pre => format!("{} {}", if first { "#if" } else { "#elif" }, t),
                Dialect::Kick => {
                    if first {
                        format!(".if ({}) {{", t)
                    } else {
                        format!("}} else .if ({}) {{", t)
                    }
                }
            };
            if first {
                self.put(
                    &Stmt {
                        kind: Kind::Drop(String::new()),
                        ..st.clone()
                    },
                    vec![head],
                );
            } else {
                self.push(format!("{}{}", ind, head));
            }
            self.body(b, &ind);
            self.line = b.end_line;
            let _ = n;
        }
        if let Some(o) = other {
            let h = match self.dst() {
                Dialect::Tass => ".else",
                Dialect::Kick if pre => "#else",
                _ => "} else {",
            };
            self.push(format!("{}{}", ind, h));
            self.body(o, &ind);
        }
        let last = other.unwrap_or(&branches[n - 1].1);
        let t = match self.dst() {
            Dialect::Tass => ".endif",
            Dialect::Kick if pre => "#endif",
            _ => "}",
        };
        self.end_line(&ind, t, last);
    }

    fn macro_def(&mut self, st: &Stmt, name: &str, id: Option<Id>, params: &[Param], body: &Body) {
        if id.is_some_and(|i| self.hoisted.contains(&i)) {
            let t = format!(
                "; macro {}: {}",
                name,
                if self.german {
                    "steht am Anfang"
                } else {
                    "see top of file"
                }
            );
            return self.put(st, vec![t]);
        }
        let out = id.map_or(name.to_string(), |i| self.s.syms[i].out.clone());
        let pseudo = id.is_some_and(|i| self.s.pseudo.contains(&i));
        let ps: Vec<String> = params
            .iter()
            .map(|p| p.id.map_or(p.name.clone(), |i| self.s.syms[i].out.clone()))
            .collect();
        if let Some(i) = id {
            self.macros.insert(i, (params.to_vec(), body.clone()));
        }
        match self.dst() {
            _ if self.inlined(id) => {
                self.msg(
                    Level::Info,
                    &format!("„{}“ bekommt ganze Operanden (#wert, tabelle,x) oder gibt einen Wert zurück. Das geht im Ziel nicht als Makro, der Code wird an jeder Stelle eingesetzt.", name),
                    &format!("\"{}\" gets whole operands (#value, table,x) or gives a value back. The target cannot do that as a macro, the code is inserted at every place.", name),
                );
                let t = format!(
                    "{} {} {} (inline)",
                    self.cm(),
                    out,
                    params
                        .iter()
                        .map(|p| p.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                self.put(st, vec![t]);
            }
            Dialect::Acme => {
                let l: Vec<String> = params
                    .iter()
                    .zip(&ps)
                    .map(|(p, o)| format!("{}{}", if p.byref { "~" } else { "" }, o))
                    .collect();
                let ind = self.block_head(
                    st,
                    format!("!macro {} {}", out, l.join(", "))
                        .trim_end()
                        .to_string(),
                );
                self.body(body, &ind);
                self.end_line(&ind, "}", body);
            }
            Dialect::Tass => {
                let l: Vec<String> = params
                    .iter()
                    .zip(&ps)
                    .map(|(p, o)| {
                        let o = o.trim_start_matches('\\').to_string();
                        match &p.default {
                            Some(d) => format!("{}={}", o, self.e(d)),
                            None => o,
                        }
                    })
                    .collect();
                let open = self.s.bodies[body.sid].open_macro;
                let ind = self.block_head(
                    st,
                    format!(
                        "{} .{} {}",
                        out,
                        if open { "segment" } else { "macro" },
                        l.join(", ")
                    )
                    .trim_end()
                    .to_string(),
                );
                self.body(body, &ind);
                self.end_line(&ind, if open { ".endsegment" } else { ".endmacro" }, body);
            }
            Dialect::Kick => {
                if params.iter().any(|p| p.byref) {
                    self.trouble(
                        "Makro mit Rückgabe-Parameter (~): das kann KickAss nicht",
                        "Macro with a return parameter (~): KickAss cannot do that",
                    );
                }
                let h = if pseudo {
                    format!(".pseudocommand {} {}", out, ps.join(":"))
                } else {
                    format!(".macro {}({})", out, ps.join(", "))
                };
                let ind = self.block_head(st, h.trim_end().to_string());
                self.body(body, &ind);
                self.end_line(&ind, "}", body);
            }
        }
    }

    fn macro_call(&mut self, st: &Stmt, name: &str, id: Option<Id>, args: &[Arg]) {
        if id.is_none()
            && self.src() == Dialect::Kick
            && matches!(name, "BasicUpstart" | "BasicUpstart2")
        {
            return self.upstart(st, name == "BasicUpstart2", args);
        }
        let out = match id {
            Some(i) => self.s.syms[i].out.clone(),
            None => {
                self.msg(
                    Level::Warn,
                    &format!("Makro „{}“ ist im Quelltext nicht definiert.", name),
                    &format!("Macro \"{}\" is not defined in the source.", name),
                );
                name.to_string()
            }
        };
        let pseudo = id.is_some_and(|i| self.s.pseudo.contains(&i));
        // missing arguments: defaults of 64tass
        let mut args = args.to_vec();
        if let Some((ps, _)) = id.and_then(|i| self.macros.get(&i)).cloned() {
            for p in ps.iter().skip(args.len()) {
                if let (false, Some(d)) = (self.tass(), &p.default) {
                    args.push(Arg::Val(d.clone()));
                }
            }
        }
        if self.inlined(id) {
            return self.inline(st, id, &args);
        }
        let mut l = vec![];
        for a in &args {
            l.push(match a {
                Arg::Val(e) => {
                    let s = self.e(e);
                    if self.kick() && pseudo {
                        self.addr(s)
                    } else {
                        s
                    }
                }
                Arg::Ref(e) => {
                    if self.kick() {
                        self.trouble(
                            "Rückgabe-Parameter (~) gibt es in KickAss nicht",
                            "KickAss has no return parameters (~)",
                        );
                    }
                    format!("{}{}", if self.acme() { "~" } else { "" }, self.e(e))
                }
                Arg::Op(m) => self.mode(m),
            });
        }
        let t = match self.dst() {
            Dialect::Acme => format!("+{} {}", out, l.join(", ")),
            Dialect::Tass => format!("#{} {}", out, l.join(", ")),
            Dialect::Kick if pseudo => format!("{} {}", out, l.join(" : ")),
            Dialect::Kick => format!("{}({})", out, l.join(", ")),
        };
        if let Some(n) = self.s.call_names.get(&(self.file, self.line)).cloned() {
            return self.put(st, vec![format!("{} {}", n, t.trim_end())]);
        }
        self.put(st, vec![t.trim_end().to_string()]);
    }

    /// Operand that an expression stands for inside a pseudo command.
    fn arg_mode(&mut self, e: &Expr) -> Option<Mode> {
        match e.strip() {
            Expr::Sym { id: Some(i), .. } => self
                .order_subst
                .iter()
                .rev()
                .find_map(|s| s.get(i))
                .cloned(),
            Expr::Call(f, a) if f == "CmdArgument" && a.len() == 2 => {
                let mut t = a[0].clone();
                self.rewrite(&mut t);
                let mut v = a[1].clone();
                self.rewrite(&mut v);
                let v = self.freeze(&v);
                Some(match self.known(&t)? as usize {
                    0 => Mode::None,
                    1 => Mode::Imm(v),
                    2 => Mode::Addr(v),
                    3 => Mode::AddrX(v),
                    4 => Mode::AddrY(v),
                    5 => Mode::Ind(v),
                    6 => Mode::IndX(v),
                    7 => Mode::IndY(v),
                    _ => return None,
                })
            }
            Expr::Call(f, a) => {
                let (ids, ret, body) =
                    self.s.func(f).and_then(|i| self.s.funcs.get(&i)).cloned()?;
                if self.order_subst.len() > 14 {
                    return None;
                }
                let mut m = HashMap::new();
                for (i, x) in ids.iter().zip(a) {
                    let v = self
                        .arg_mode(x)
                        .unwrap_or_else(|| Mode::Addr(self.freeze(x)));
                    m.insert(*i, v);
                }
                self.order_subst.push(m);
                let r = if body.is_empty() {
                    self.arg_mode(&ret)
                } else {
                    self.run_func(&body).flatten()
                };
                self.order_subst.pop();
                r
            }
            _ => None,
        }
    }

    /// `Some(result)` when a `.return` was reached.
    fn run_func(&mut self, v: &[Stmt]) -> Option<Option<Mode>> {
        for s in v {
            match &s.kind {
                Kind::Return(e) => return Some(self.arg_mode(e)),
                Kind::If { branches, other } => {
                    let mut hit = other.as_ref();
                    for (c, b) in branches {
                        let Cond::Expr(e) = c else { return Some(None) };
                        let mut e = e.clone();
                        self.rewrite(&mut e);
                        match self.known(&e) {
                            Some(v) if v != 0.0 => {
                                hit = Some(b);
                                break;
                            }
                            Some(_) => {}
                            None => return Some(None),
                        }
                    }
                    if let Some(b) = hit {
                        if let Some(r) = self.run_func(&b.stmts) {
                            return Some(r);
                        }
                    }
                }
                Kind::Empty | Kind::Drop(_) => {}
                _ => return Some(None),
            }
        }
        None
    }

    /// `arg.getType()`, `arg.getValue()` and AT_ names become values.
    fn rewrite(&mut self, e: &mut Expr) {
        const TYPES: [&str; 8] = [
            "AT_NONE",
            "AT_IMMEDIATE",
            "AT_ABSOLUTE",
            "AT_ABSOLUTEX",
            "AT_ABSOLUTEY",
            "AT_INDIRECT",
            "AT_IZEROPAGEX",
            "AT_IZEROPAGEY",
        ];
        e.walk_mut(&mut |x| {
            let new = match x {
                Expr::Sym { name, id: None } => TYPES
                    .iter()
                    .position(|t| t == name)
                    .map(|k| Expr::int(k as i64)),
                Expr::Method(o, m, _) if m == "getType" || m == "getValue" => {
                    self.arg_mode(o).map(|a| {
                        let (k, v) = match a {
                            Mode::None => (0, Expr::int(0)),
                            Mode::Imm(v) => (1, v),
                            Mode::Addr(v) | Mode::Two(v, _) => (2, v),
                            Mode::AddrX(v) => (3, v),
                            Mode::AddrY(v) => (4, v),
                            Mode::Ind(v) => (5, v),
                            Mode::IndX(v) => (6, v),
                            Mode::IndY(v) => (7, v),
                        };
                        if m == "getType" {
                            Expr::int(k)
                        } else if matches!(v, Expr::Num { .. } | Expr::Sym { .. }) {
                            v
                        } else {
                            Expr::Paren(Box::new(v))
                        }
                    })
                }
                _ => None,
            };
            if let Some(n) = new {
                *x = n;
            }
        });
    }

    /// Fill in the arguments of a pseudo command and decide its conditions.
    fn fill_in(&mut self, v: &mut Vec<Stmt>) {
        let mut out = vec![];
        for mut s in std::mem::take(v) {
            match &mut s.kind {
                Kind::Instr { mode, .. } => {
                    if let Mode::Addr(e @ Expr::Call(..)) = mode {
                        if let Some(m) = self.arg_mode(&e.clone()) {
                            *mode = m;
                        }
                    }
                }
                Kind::Call { args, .. } => {
                    for a in args {
                        if let Arg::Op(Mode::Addr(e @ Expr::Call(..)))
                        | Arg::Val(e @ Expr::Call(..)) = a
                        {
                            if let Some(m) = self.arg_mode(&e.clone()) {
                                *a = Arg::Op(m);
                            }
                        }
                    }
                }
                _ => {}
            }
            for e in crate::tass::stmt_exprs(&mut s.kind) {
                self.rewrite(e);
            }
            if let Kind::If { branches, other } = &mut s.kind {
                let vals: Vec<Option<f64>> = branches
                    .iter()
                    .map(|(c, _)| {
                        if let Cond::Expr(e) = c {
                            self.known(e)
                        } else {
                            None
                        }
                    })
                    .collect();
                if vals.iter().all(|v| v.is_some()) {
                    let k = vals.iter().position(|v| *v != Some(0.0));
                    let mut b = match k {
                        Some(k) => std::mem::take(&mut branches[k].1.stmts),
                        None => other.take().map(|b| b.stmts).unwrap_or_default(),
                    };
                    self.fill_in(&mut b);
                    out.extend(b);
                    continue;
                }
            }
            for b in s.bodies_mut() {
                self.fill_in(&mut b.stmts);
            }
            out.push(s);
        }
        *v = out;
    }

    /// ACME has no operands as macro arguments, 64tass splits `tab,x` at the comma.
    fn inlined(&self, id: Option<Id>) -> bool {
        id.is_some_and(|i| {
            self.acme() && self.s.pseudo.contains(&i)
                || self.tass() && self.s.comma_args.contains(&i)
                || !self.acme() && self.s.byref.contains(&i)
        })
    }

    /// Put the body of a pseudo command in place of the call.
    fn inline(&mut self, st: &Stmt, id: Option<Id>, args: &[Arg]) {
        let Some((ps, body)) = id.and_then(|i| self.macros.get(&i)).cloned() else {
            return self.raw_line(
                st,
                "?",
                "Makro wird vor seiner Definition benutzt",
                "Macro is used before its definition",
            );
        };
        if self.order_subst.len() > 12 {
            return;
        }
        let mut m = HashMap::new();
        for (k, p) in ps.iter().enumerate() {
            let v = match args.get(k) {
                Some(Arg::Op(m)) => {
                    let mut m = m.clone();
                    for e in m.exprs_mut() {
                        *e = self.freeze(e);
                    }
                    self.subst_mode(&m).unwrap_or(m)
                }
                Some(Arg::Val(e) | Arg::Ref(e)) => self
                    .subst_mode(&Mode::Addr(e.clone()))
                    .unwrap_or(Mode::Addr(self.freeze(e))),
                None => Mode::None,
            };
            if let Some(i) = p.id {
                m.insert(i, v);
            }
        }
        let labels = self.s.bodies[body.sid].labels;
        let ind = self.ind(st);
        let mut s = st.clone();
        s.kind = Kind::Drop(String::new());
        let name = self.s.syms[id.unwrap()].out.clone();
        let l: Vec<String> = args
            .iter()
            .map(|a| match a {
                Arg::Op(m) => self.mode(m),
                Arg::Val(e) | Arg::Ref(e) => self.e(e),
            })
            .collect();
        self.put(
            &s,
            vec![format!(
                "{}{} {} {}",
                if !labels || !self.acme() {
                    ""
                } else {
                    "!zone { "
                },
                self.cm(),
                name,
                l.join(", ")
            )],
        );
        if labels && self.tass() {
            self.push(format!("{}.block", ind));
        }
        if labels && self.kick() {
            self.push(format!("{}{{", ind));
        }
        self.order_subst.push(m);
        let line = self.line;
        let mut b = body.clone();
        self.fill_in(&mut b.stmts);
        let base = if ind.is_empty() {
            "        ".to_string()
        } else {
            ind.clone()
        };
        reindent(&mut b.stmts, &base, line);
        b.stmts
            .retain(|s| !(matches!(s.kind, Kind::Empty) && s.labels.is_empty()));
        let save = self.inline_order;
        self.inline_order = save.or(Some(st.order));
        self.body(&b, &ind);
        self.inline_order = save;
        self.order_subst.pop();
        if labels {
            self.push(format!(
                "{}{}",
                ind,
                if self.tass() { ".endblock" } else { "}" }
            ));
        }
    }

    fn upstart(&mut self, st: &Stmt, two: bool, args: &[Arg]) {
        let Some(Arg::Val(a)) = args.first() else {
            return;
        };
        self.unroll += 1;
        let end = format!(
            "basic_end{}",
            if self.unroll > 1 {
                self.unroll.to_string()
            } else {
                String::new()
            }
        );
        let mut l = vec![];
        if two {
            l.push("* = $0801".to_string());
            self.org = 0x801;
        }
        if self.acme() {
            let d = self.digits(a).join(", ");
            l.push(format!("!word {}, 10", end));
            l.push(format!("!byte $9e, {}, 0", d));
            l.push(format!("{}: !word 0", end));
        } else {
            let e = self.e(a);
            l.push(format!(".word {}, 10", end));
            l.push(".byte $9e".into());
            l.push(format!(".text format(\"%d\", {})", e));
            l.push(".byte 0".into());
            l.push(format!("{} .word 0", end));
        }
        if two {
            l.push("* = $080e".into());
        }
        let mut s = st.clone();
        if s.comment.is_none() {
            s.comment = Some(Comment {
                col: 0,
                text: " 10 SYS …".into(),
            });
        }
        self.put(&s, l);
    }
}

fn reindent(v: &mut [Stmt], ind: &str, line: usize) {
    for s in v {
        s.line = line;
        s.first = true;
        s.indent = ind.to_string();
        s.comment = None;
        let deeper = format!("{}    ", ind);
        for b in s.bodies_mut() {
            b.end_line = line;
            reindent(&mut b.stmts, &deeper, line);
        }
    }
}

fn uses_text(b: &Body) -> bool {
    let mut b = b.clone();
    fn rec(v: &mut [Stmt]) -> bool {
        v.iter_mut().any(|s| {
            matches!(s.kind, Kind::Text { .. } | Kind::Include { .. })
                || s.bodies_mut().into_iter().any(|b| rec(&mut b.stmts))
        })
    }
    rec(&mut b.stmts)
}

pub fn has_chars(v: &mut [Stmt]) -> bool {
    let mut r = false;
    each_expr(v, &mut |e| {
        r |= matches!(e, Expr::Chr { .. } | Expr::Str(_))
    });
    r
}

fn matching(s: &str) -> Option<usize> {
    let mut d = 0;
    let mut q: Option<char> = None;
    for (i, c) in s.char_indices() {
        if let Some(k) = q {
            if c == k {
                q = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => q = Some(c),
            '(' => d += 1,
            ')' => {
                d -= 1;
                if d == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn closes_at_end(s: &str) -> bool {
    matching(s) == Some(s.len() - 1)
}

/// `(a+b)*2` → `[a+b]*2` for Kick operands.
fn hard_brackets(s: &str) -> String {
    match matching(s) {
        Some(i) => format!("[{}]{}", &s[1..i], &s[i + 1..]),
        None => s.to_string(),
    }
}

/// `n` → `n+1`, calculated for plain numbers.
fn plus_one(e: &Expr) -> Expr {
    match e {
        Expr::Num {
            v,
            kind: NumKind::Dec,
            ..
        } => Expr::int(*v as i64 + 1),
        Expr::Num {
            v,
            kind: NumKind::Hex,
            ..
        } => Expr::hex(*v as i64 + 1),
        e => Expr::bin(BinOp::Add, e.clone(), Expr::int(1)),
    }
}
