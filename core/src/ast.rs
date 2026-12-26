//! Common syntax tree shared by all three assembler dialects.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialect {
    Acme,
    Tass,
    Kick,
}

impl Dialect {
    pub fn from_id(s: &str) -> Option<Dialect> {
        match s {
            "acme" => Some(Dialect::Acme),
            "tass" => Some(Dialect::Tass),
            "kick" => Some(Dialect::Kick),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Dialect::Acme => "acme",
            Dialect::Tass => "tass",
            Dialect::Kick => "kick",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Dialect::Acme => "ACME",
            Dialect::Tass => "64tass",
            Dialect::Kick => "Kick Assembler",
        }
    }
}

pub type Id = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumKind {
    Dec,
    Hex,
    Bin,
    Float,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    /// bitwise complement
    Not,
    /// logical not
    LNot,
    Lo,
    Hi,
    Bank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Pow,
    Mul,
    Div,
    /// integer division on purpose (ACME `DIV`)
    IDiv,
    Mod,
    Add,
    Sub,
    Shl,
    Shr,
    Lshr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Xor,
    Or,
    LAnd,
    LOr,
    Concat,
}

impl BinOp {
    pub fn is_cmp(self) -> bool {
        use BinOp::*;
        matches!(self, Lt | Le | Gt | Ge | Eq | Ne)
    }
    pub fn is_bit(self) -> bool {
        use BinOp::*;
        matches!(self, And | Or | Xor)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num {
        v: f64,
        digits: String,
        kind: NumKind,
    },
    Str(String),
    /// character literal with its value in the encoding that was active
    Chr {
        c: char,
        code: Option<u8>,
    },
    Sym {
        name: String,
        id: Option<Id>,
    },
    /// anonymous / multi label reference
    Anon {
        name: String,
        plus: bool,
        count: usize,
        id: Option<Id>,
    },
    Pc,
    Un(UnOp, Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Tern(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Method(Box<Expr>, String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Paren(Box<Expr>),
}

impl Expr {
    pub fn int(v: i64) -> Expr {
        Expr::Num {
            v: v as f64,
            digits: v.to_string(),
            kind: NumKind::Dec,
        }
    }
    pub fn hex(v: i64) -> Expr {
        let w = if v > 0xffff {
            6
        } else if v > 0xff {
            4
        } else {
            2
        };
        Expr::Num {
            v: v as f64,
            digits: format!("{:0w$x}", v, w = w),
            kind: NumKind::Hex,
        }
    }
    pub fn sym(n: &str) -> Expr {
        Expr::Sym {
            name: n.to_string(),
            id: None,
        }
    }
    pub fn bin(op: BinOp, a: Expr, b: Expr) -> Expr {
        Expr::Bin(op, Box::new(a), Box::new(b))
    }
    pub fn un(op: UnOp, a: Expr) -> Expr {
        Expr::Un(op, Box::new(a))
    }
    pub fn strip(&self) -> &Expr {
        match self {
            Expr::Paren(e) => e.strip(),
            e => e,
        }
    }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Expr)) {
        f(self);
        match self {
            Expr::Un(_, a) | Expr::Paren(a) => a.walk(f),
            Expr::Bin(_, a, b) | Expr::Index(a, b) => {
                a.walk(f);
                b.walk(f);
            }
            Expr::Tern(a, b, c) => {
                a.walk(f);
                b.walk(f);
                c.walk(f);
            }
            Expr::Call(_, v) | Expr::List(v) => v.iter().for_each(|e| e.walk(f)),
            Expr::Method(a, _, v) => {
                a.walk(f);
                v.iter().for_each(|e| e.walk(f));
            }
            _ => {}
        }
    }
    /// Visit every node; children first, so a node can be replaced.
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        match self {
            Expr::Un(_, a) | Expr::Paren(a) => a.walk_mut(f),
            Expr::Bin(_, a, b) | Expr::Index(a, b) => {
                a.walk_mut(f);
                b.walk_mut(f);
            }
            Expr::Tern(a, b, c) => {
                a.walk_mut(f);
                b.walk_mut(f);
                c.walk_mut(f);
            }
            Expr::Call(_, v) | Expr::List(v) => v.iter_mut().for_each(|e| e.walk_mut(f)),
            Expr::Method(a, _, v) => {
                a.walk_mut(f);
                v.iter_mut().for_each(|e| e.walk_mut(f));
            }
            _ => {}
        }
        f(self);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    None,
    Imm(Expr),
    /// plain address: zero page, absolute or relative
    Addr(Expr),
    AddrX(Expr),
    AddrY(Expr),
    Ind(Expr),
    IndX(Expr),
    IndY(Expr),
    /// 65c02 bbr/bbs: zero page address and branch target
    Two(Expr, Expr),
}

impl Mode {
    pub fn exprs_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            Mode::None => vec![],
            Mode::Imm(e)
            | Mode::Addr(e)
            | Mode::AddrX(e)
            | Mode::AddrY(e)
            | Mode::Ind(e)
            | Mode::IndX(e)
            | Mode::IndY(e) => vec![e],
            Mode::Two(a, b) => vec![a, b],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Force {
    No,
    Zp,
    Abs,
}

/// Character encodings of all dialects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Enc {
    /// bytes as they are in the source (ASCII)
    Raw,
    AcmePet,
    AcmeScr,
    TassNone,
    TassScreen,
    KickPetMixed,
    KickPetUpper,
    KickScrMixed,
    KickScrUpper,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MsgLevel {
    Error,
    Warn,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    Expr(Expr),
    IfDef(String, Option<Id>),
    IfNDef(String, Option<Id>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AssignKind {
    Const,
    Var,
    /// assignment to an existing variable
    Set,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScopeKind {
    /// ACME `!zone x { }`
    Zone,
    /// 64tass `.block`, Kick `label: { }` and plain `{ }`
    Block,
    /// 64tass `.proc`
    Proc,
    /// Kick `.namespace`
    Namespace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub default: Option<Expr>,
    pub byref: bool,
    pub id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Val(Expr),
    Ref(Expr),
    Op(Mode),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Body {
    pub stmts: Vec<Stmt>,
    /// id of the block scope, set by the resolver
    pub sid: usize,
    /// comment behind the line that closes the block
    pub end_comment: Option<Comment>,
    pub end_line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoopKind {
    /// from start to end (inclusive), counting up or down
    Range {
        start: Expr,
        end: Expr,
    },
    /// init; condition; step
    C {
        init: Expr,
        cond: Expr,
        step: (String, Expr),
    },
    In(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Empty,
    Instr {
        mn: String,
        mode: Mode,
        force: Force,
        arg_label: Option<(String, Option<Id>)>,
    },
    Assign {
        name: String,
        id: Option<Id>,
        expr: Expr,
        kind: AssignKind,
    },
    Org {
        expr: Expr,
        name: Option<String>,
        virt: bool,
    },
    Data {
        size: usize,
        be: bool,
        items: Vec<Expr>,
    },
    Text {
        items: Vec<Expr>,
        enc: Enc,
        null: bool,
        plen: bool,
        shift: bool,
        xor: Option<Expr>,
    },
    Reserve {
        count: Expr,
    },
    Fill {
        count: Expr,
        value: Expr,
        size: usize,
        var: Option<Id>,
        lohi: bool,
    },
    /// align to `interval`; `rest` is the wanted remainder
    Align {
        interval: Expr,
        rest: Option<Expr>,
        fill: Option<Expr>,
    },
    Binary {
        file: String,
        skip: Option<Expr>,
        len: Option<Expr>,
    },
    Include {
        file: String,
        idx: Option<usize>,
        once: bool,
    },
    If {
        branches: Vec<(Cond, Body)>,
        other: Option<Body>,
    },
    For {
        var: String,
        id: Option<Id>,
        kind: LoopKind,
        body: Body,
    },
    While {
        cond: Expr,
        body: Body,
        neg: bool,
        post: bool,
    },
    Rept {
        count: Expr,
        body: Body,
    },
    Macro {
        name: String,
        id: Option<Id>,
        params: Vec<Param>,
        body: Body,
        pseudo: bool,
        open: bool,
    },
    Call {
        name: String,
        id: Option<Id>,
        args: Vec<Arg>,
    },
    Func {
        name: String,
        id: Option<Id>,
        params: Vec<Param>,
        ret: Expr,
        sid: usize,
        body: Vec<Stmt>,
    },
    /// Kick `.return` inside a longer function
    Return(Expr),
    Scope {
        name: Option<String>,
        id: Option<Id>,
        kind: ScopeKind,
        body: Body,
    },
    ZoneSwitch(Option<String>),
    PseudoPc {
        addr: Expr,
        body: Body,
    },
    Virtual {
        body: Body,
    },
    Weak {
        body: Body,
    },
    /// 64tass `.section`: moved to the `.dsection` of the same name
    Section {
        name: String,
        body: Body,
    },
    DSection(String),
    Msg {
        level: MsgLevel,
        cond: Option<Expr>,
        items: Vec<Expr>,
    },
    Cpu(String),
    /// encoding switch: nothing to print, the target switches on demand
    Encoding,
    ImportOnce,
    Define(String),
    /// no code; kept as a comment
    Drop(String),
    /// could not be translated
    Raw(String, String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub col: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    Named {
        name: String,
        id: Option<Id>,
    },
    Anon {
        name: String,
        plus: bool,
        minus: bool,
        id: Option<Id>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub file: usize,
    pub line: usize,
    /// first statement of its source line
    pub first: bool,
    pub indent: String,
    pub gap: String,
    pub labels: Vec<Label>,
    pub kind: Kind,
    pub comment: Option<Comment>,
    /// position in the program, set by the resolver
    pub order: usize,
}

impl Stmt {
    pub fn bodies_mut(&mut self) -> Vec<&mut Body> {
        match &mut self.kind {
            Kind::If { branches, other } => {
                let mut v: Vec<&mut Body> = branches.iter_mut().map(|b| &mut b.1).collect();
                if let Some(o) = other {
                    v.push(o);
                }
                v
            }
            Kind::For { body, .. }
            | Kind::While { body, .. }
            | Kind::Rept { body, .. }
            | Kind::Macro { body, .. }
            | Kind::Scope { body, .. }
            | Kind::PseudoPc { body, .. }
            | Kind::Virtual { body }
            | Kind::Section { body, .. }
            | Kind::Weak { body } => vec![body],
            _ => vec![],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SourceFile {
    pub name: String,
    pub stmts: Vec<Stmt>,
    pub once: bool,
    pub lines: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Level {
    Error,
    Warn,
    Info,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub level: Level,
    pub file: usize,
    pub line: usize,
    pub de: String,
    pub en: String,
}
