//! Kick Assembler source parser.

use crate::acme::{named, take_gap, wider};
use crate::ast::*;
use crate::expr::*;
use crate::ops;
use crate::parse::*;

pub fn statement(
    b: &mut Braces,
    out: &mut Vec<Stmt>,
    line: usize,
    first: bool,
    indent: &str,
    text: &str,
) {
    let v = chars(text);
    let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
    let mut labels = vec![];
    let mut gap = String::from(" ");
    // a label may stand on the line before its scope: "name: {"
    loop {
        p.ws();
        let save = p.i;
        let c = p.peek();
        if c == '!' {
            p.i += 1;
            let n = p.ident();
            if p.peek() == ':' {
                p.i += 1;
                let extra = if n.is_empty() { 1 } else { 2 };
                labels.push(Label::Anon {
                    name: n,
                    plus: true,
                    minus: true,
                    id: None,
                });
                gap = wider(take_gap(&mut p), extra);
                continue;
            }
            p.i = save;
            break;
        }
        let at = c == '@' && is_id_start(p.at(1));
        if is_id_start(c) || at {
            if at {
                p.i += 1;
            }
            let n = p.ident();
            let mut k = 0;
            while p.at(k).is_whitespace() {
                k += 1;
            }
            // "name:" is a label; "mnemonic label:arg" is not reached here
            if !n.is_empty() && p.at(k) == ':' && k == 0 {
                p.i += 1;
                labels.push(named(&if at { format!("@{}", n) } else { n }));
                gap = wider(take_gap(&mut p), 1);
                continue;
            }
            p.i = save;
        }
        break;
    }
    let rest = p.rest();
    let mut st = b.stmt(line, first, indent, labels, Kind::Empty);
    st.gap = gap;
    if rest.is_empty() {
        if b.open_now() && st.labels.len() == 1 {
            if let Label::Named { name, .. } = &st.labels[0] {
                let name = name.clone();
                let (body, c) = b.body();
                st.labels.clear();
                st.kind = Kind::Scope {
                    name: Some(name),
                    id: None,
                    kind: ScopeKind::Block,
                    body,
                };
                st.comment = c;
            }
        }
        out.push(st);
        return;
    }
    let mut extra = vec![];
    let (kind, com) = match op(b, &rest, line, &mut extra) {
        Ok(x) => x,
        Err(e) => (syntax(&rest, &e), None),
    };
    st.kind = kind;
    st.comment = com;
    if !(matches!(st.kind, Kind::Empty) && st.labels.is_empty() && !extra.is_empty()) {
        out.push(st);
    }
    out.append(&mut extra);
}

type K = Result<(Kind, Option<Comment>), String>;

/// `{ ... }` or a single statement.
fn body_or_single(
    b: &mut Braces,
    rest: &str,
    line: usize,
) -> Result<(Body, Option<Comment>), String> {
    if !rest.is_empty() {
        let mut body = Body {
            end_line: line,
            ..Default::default()
        };
        statement(b, &mut body.stmts, line, true, "    ", rest);
        return Ok((body, None));
    }
    if b.open() {
        return Ok(b.body());
    }
    if b.next_text(true).is_some() {
        let t = b.take_text();
        return body_or_single(b, &t, line);
    }
    Err("{".into())
}

fn params(s: &str, sep: char) -> Vec<Param> {
    split_top(s, sep)
        .iter()
        .map(|x| Param {
            name: x.trim().into(),
            default: None,
            byref: false,
            id: None,
        })
        .filter(|p| !p.name.is_empty())
        .collect()
}

/// `x=1`, `x++`, `x+=2` as (variable, new value)
fn assignment(b: &mut Braces, s: &str, line: usize) -> Result<(String, Expr), String> {
    let v = chars(s);
    let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
    p.ws();
    let at = p.peek() == '@';
    if at {
        p.i += 1;
    }
    let n = p.ident();
    if n.is_empty() {
        return Err(s.into());
    }
    p.ws();
    let me = Expr::sym(&n);
    for (t, o) in [("++", BinOp::Add), ("--", BinOp::Sub)] {
        if p.starts(t) {
            p.i += 2;
            return if p.end() {
                Ok((n, Expr::bin(o, me, Expr::int(1))))
            } else {
                Err(p.rest())
            };
        }
    }
    for (t, o) in [
        ("+=", BinOp::Add),
        ("-=", BinOp::Sub),
        ("*=", BinOp::Mul),
        ("/=", BinOp::Div),
    ] {
        if p.starts(t) {
            p.i += 2;
            let e = b.ex(&p.rest(), line)?;
            return Ok((n, Expr::bin(o, me, Expr::Paren(Box::new(e)))));
        }
    }
    if p.peek() == '=' && p.at(1) != '=' {
        p.i += 1;
        let e = b.ex(&p.rest(), line)?;
        return Ok((if at { format!("@{}", n) } else { n }, e));
    }
    if p.peek() == '.' && !at {
        // list methods that change the list
        p.i += 1;
        let m = p.ident();
        if p.peek() == '(' && m == "add" {
            let a = p.args()?;
            return Ok((n, Expr::bin(BinOp::Concat, me, Expr::List(a))));
        }
    }
    Err(s.into())
}

fn op(b: &mut Braces, s: &str, line: usize, extra: &mut Vec<Stmt>) -> K {
    let v = chars(s);
    let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
    let c = p.peek();
    if c == '*' {
        p.i += 1;
        if p.eat('=') {
            return org(b, &p.rest(), line);
        }
        return Err("*".into());
    }
    if c == '#' {
        return pre(b, s, line);
    }
    if c == '.' {
        return directive(b, s, line, extra);
    }
    let colon = c == ':';
    if colon {
        p.i += 1;
    }
    let at = p.peek() == '@';
    if at {
        p.i += 1;
    }
    let mut n = p.ident();
    if n.is_empty() {
        return Err(s.into());
    }
    if !colon && !at {
        if let Some(mn) = ops::canon(Dialect::Kick, &n, b.pr.c02) {
            let mut force = Force::No;
            if p.peek() == '.' {
                p.i += 1;
                match p.ident().to_ascii_lowercase().as_str() {
                    "a" | "abs" | "absx" | "ax" | "absy" | "ay" => force = Force::Abs,
                    "z" | "zp" | "zx" | "zpx" | "zy" | "zpy" => force = Force::Zp,
                    "im" | "imm" | "i" | "ind" | "r" | "rel" | "izx" | "izpx" | "izy" | "izpy" => {}
                    x => return Err(format!(".{}", x)),
                }
            }
            p.ws();
            // argument label:  lda value:#$00
            let save = p.i;
            let mut arg_label = None;
            if is_id_start(p.peek()) || p.peek() == '!' {
                let bang = p.peek() == '!';
                if bang {
                    p.i += 1;
                }
                let l = p.ident();
                p.ws();
                if p.peek() == ':' && !bang && !l.is_empty() {
                    p.i += 1;
                    arg_label = Some((l, None));
                } else {
                    p.i = save;
                }
            }
            let (mode, _) = p.operand()?;
            if !p.end() {
                return Err(p.rest());
            }
            if p.lohi_doubt {
                b.doubt(line);
            }
            return Ok((
                Kind::Instr {
                    mn,
                    mode,
                    force,
                    arg_label,
                },
                None,
            ));
        }
    }
    while p.peek() == '.' {
        p.i += 1;
        n = format!("{}.{}", n, p.ident());
    }
    if p.peek() == '(' {
        let save = p.i;
        if let Ok(a) = p.args() {
            if p.end() {
                return Ok((
                    Kind::Call {
                        name: n,
                        id: None,
                        args: a.into_iter().map(Arg::Val).collect(),
                    },
                    None,
                ));
            }
        }
        p.i = save;
    }
    // pseudo command
    let mut args = vec![];
    while !p.end() {
        let (m, _) = p.operand()?;
        args.push(Arg::Op(m));
        if !p.eat(':') {
            break;
        }
    }
    if !p.end() {
        return Err(p.rest());
    }
    Ok((
        Kind::Call {
            name: n,
            id: None,
            args,
        },
        None,
    ))
}

fn org(b: &mut Braces, s: &str, line: usize) -> K {
    let v = chars(s);
    let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
    let e = p.expr()?;
    p.ws();
    let mut name = None;
    if p.peek() == '"' {
        name = Some(p.string()?.0);
        p.ws();
    }
    let r = p.rest();
    if !r.is_empty() && r != "virtual" {
        return Err(r);
    }
    let _ = line;
    Ok((
        Kind::Org {
            expr: e,
            name,
            virt: r == "virtual",
        },
        None,
    ))
}

fn pre(b: &mut Braces, s: &str, line: usize) -> K {
    let (w, a) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    let a = a.trim();
    match w {
        "#import" => import_source(b, a, line),
        "#importonce" => Ok((Kind::ImportOnce, None)),
        "#define" => Ok((Kind::Define(a.into()), None)),
        "#if" => {
            let mut branches = vec![];
            let mut other = None;
            let mut cond = precond(a);
            loop {
                let mut body = Body::default();
                b.block(&mut body.stmts, true);
                body.end_line = b.line();
                let last = std::mem::take(&mut cond);
                let t = b.next_text(false);
                match last {
                    Some(c) => branches.push((c, body)),
                    None => other = Some(body),
                }
                let Some(t) = t else { break };
                b.take_text();
                if let Some(r) = t.strip_prefix("#elif") {
                    cond = precond(r.trim());
                } else if t.starts_with("#endif") {
                    break;
                }
            }
            Ok((Kind::If { branches, other }, None))
        }
        _ => Ok((
            raw(
                s,
                "Diese Präprozessor-Zeile wird nicht unterstützt",
                "This preprocessor line is not supported",
            ),
            None,
        )),
    }
}

fn precond(a: &str) -> Option<Cond> {
    let t = a.trim();
    let id = |x: &str| !x.is_empty() && x.chars().all(is_id);
    if id(t) {
        return Some(Cond::IfDef(t.into(), None));
    }
    if let Some(r) = t.strip_prefix('!') {
        if id(r.trim()) {
            return Some(Cond::IfNDef(r.trim().into(), None));
        }
    }
    // combined condition: names become defined("x")
    let mut e = parse_all(t, Dialect::Kick, Enc::Raw).ok()?;
    e.walk_mut(&mut |x| {
        if let Expr::Sym { name, .. } = x {
            *x = Expr::Call("defined".into(), vec![Expr::Str(name.clone())]);
        }
    });
    Some(Cond::Expr(e))
}

fn import_source(b: &mut Braces, a: &str, line: usize) -> K {
    let file = unquote(a).ok_or_else(|| a.to_string())?;
    let f = b.file();
    let idx = b.pr.include(f, line, &file);
    Ok((
        Kind::Include {
            file,
            idx,
            once: false,
        },
        None,
    ))
}

fn directive(b: &mut Braces, s: &str, line: usize, extra: &mut Vec<Stmt>) -> K {
    let v = chars(s);
    let mut k = 1;
    while k < v.len() && is_id(v[k]) {
        k += 1;
    }
    let name: String = v[1..k].iter().collect::<String>().to_ascii_lowercase();
    let arg: String = v[k..].iter().collect::<String>().trim().to_string();
    let assign = |b: &mut Braces, extra: &mut Vec<Stmt>, kind: AssignKind| -> K {
        let mut parts = split_top(&arg, ',').into_iter();
        let one = |b: &mut Braces, t: &str| -> Result<Kind, String> {
            if !t.contains('=') && kind == AssignKind::Var {
                return Ok(Kind::Assign {
                    name: t.trim().into(),
                    id: None,
                    expr: Expr::int(0),
                    kind: AssignKind::Var,
                });
            }
            let (n, expr) = assignment(b, t, line)?;
            Ok(Kind::Assign {
                name: n,
                id: None,
                expr,
                kind: kind.clone(),
            })
        };
        let first = one(b, &parts.next().ok_or("=")?)?;
        for t in parts {
            let k = one(b, &t)?;
            extra.push(b.stmt(line, true, "", vec![], k));
        }
        Ok((first, None))
    };
    let unsupported = |b: &mut Braces, de: &str, en: &str| -> K {
        if b.open_now() {
            b.group_text();
        }
        Ok((raw(s, de, en), None))
    };
    match name.as_str() {
        "byte" | "by" => Ok((
            Kind::Data {
                size: 1,
                be: false,
                items: b.list(&arg, line)?,
            },
            None,
        )),
        "word" | "wo" => Ok((
            Kind::Data {
                size: 2,
                be: false,
                items: b.list(&arg, line)?,
            },
            None,
        )),
        "dword" | "dw" => Ok((
            Kind::Data {
                size: 4,
                be: false,
                items: b.list(&arg, line)?,
            },
            None,
        )),
        "text" | "te" => {
            let e = b.pr.enc;
            Ok((
                Kind::Text {
                    items: b.list(&arg, line)?,
                    enc: e,
                    null: false,
                    plen: false,
                    shift: false,
                    xor: None,
                },
                None,
            ))
        }
        "fill" | "fillword" | "lohifill" => {
            let mut l = b.list(&arg, line)?;
            if l.len() != 2 {
                return Err(arg);
            }
            let value = l.pop().unwrap();
            let size = if name == "fillword" { 2 } else { 1 };
            Ok((
                Kind::Fill {
                    count: l.pop().unwrap(),
                    value,
                    size,
                    var: Some(usize::MAX),
                    lohi: name == "lohifill",
                },
                None,
            ))
        }
        "align" => Ok((
            Kind::Align {
                interval: b.ex(&arg, line)?,
                rest: None,
                fill: None,
            },
            None,
        )),
        "const" => assign(b, extra, AssignKind::Const),
        "var" => assign(b, extra, AssignKind::Var),
        "label" => {
            if b.open_now() {
                return unsupported(
                    b,
                    "„.label“ mit eigenem Block wird nicht unterstützt",
                    "\".label\" with its own block is not supported",
                );
            }
            assign(b, extra, AssignKind::Label)
        }
        "eval" => {
            let a = arg
                .strip_prefix("var ")
                .map(|r| (r.to_string(), AssignKind::Var))
                .unwrap_or((arg.clone(), AssignKind::Set));
            let (n, expr) = assignment(b, &a.0, line)?;
            Ok((
                Kind::Assign {
                    name: n,
                    id: None,
                    expr,
                    kind: a.1,
                },
                None,
            ))
        }
        "pc" => org(b, arg.trim_start().strip_prefix('=').ok_or("=")?, line),
        "pseudopc" => {
            let addr = b.ex(&arg, line)?;
            let (body, c) = body_or_single(b, "", line)?;
            Ok((Kind::PseudoPc { addr, body }, c))
        }
        "import" => {
            let (w, r) = arg
                .split_once(char::is_whitespace)
                .ok_or_else(|| arg.clone())?;
            if w == "source" {
                return import_source(b, r.trim(), line);
            }
            if w == "text" {
                return unsupported(
                    b,
                    "„.import text“ wandelt Zeichen um und hat kein Gegenstück",
                    "\".import text\" converts characters and has no counterpart",
                );
            }
            let parts = split_top(r, ',');
            if parts.is_empty() {
                return Err(arg);
            }
            let file = unquote(&parts[0]).ok_or_else(|| parts[0].clone())?;
            let mut skip = match parts.get(1) {
                Some(t) => Some(b.ex(t, line)?),
                None => None,
            };
            let len = match parts.get(2) {
                Some(t) => Some(b.ex(t, line)?),
                None => None,
            };
            if w == "c64" {
                skip = Some(match skip {
                    None => Expr::int(2),
                    Some(e) => Expr::bin(BinOp::Add, Expr::Paren(Box::new(e)), Expr::int(2)),
                });
            }
            Ok((Kind::Binary { file, skip, len }, None))
        }
        "macro" | "pseudocommand" => {
            let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
            p.i = k;
            p.ws();
            if p.peek() == '@' {
                p.i += 1;
            }
            let n = p.ident();
            let r = p.rest();
            let pr = if name == "macro" {
                params(&paren_split(&r).ok_or("(")?.0, ',')
            } else {
                params(&r, if r.contains(';') { ';' } else { ':' })
            };
            let (body, c) = body_or_single(b, "", line)?;
            Ok((
                Kind::Macro {
                    name: n,
                    id: None,
                    params: pr,
                    body,
                    pseudo: name != "macro",
                    open: false,
                },
                c,
            ))
        }
        "function" => {
            let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
            p.i = k;
            p.ws();
            if p.peek() == '@' {
                p.i += 1;
            }
            let n = p.ident();
            let pr = params(&paren_split(&p.rest()).ok_or("(")?.0, ',');
            let (body, c) = body_or_single(b, "", line)?;
            let mut v: Vec<Stmt> = body
                .stmts
                .into_iter()
                .filter(|s| !matches!(s.kind, Kind::Empty))
                .collect();
            if v.len() == 1 {
                if let Kind::Return(e) = &v[0].kind {
                    return Ok((
                        Kind::Func {
                            name: n,
                            id: None,
                            params: pr,
                            ret: e.clone(),
                            sid: 0,
                            body: vec![],
                        },
                        c,
                    ));
                }
            }
            v.retain(|s| !matches!(s.kind, Kind::Drop(_)));
            Ok((
                Kind::Func {
                    name: n,
                    id: None,
                    params: pr,
                    ret: Expr::Pc,
                    sid: 0,
                    body: v,
                },
                c,
            ))
        }
        "return" => Ok((
            Kind::Return(if arg.is_empty() {
                Expr::int(0)
            } else {
                b.ex(&arg, line)?
            }),
            None,
        )),
        "if" => {
            let (c, r) = paren_split(&arg).ok_or("(")?;
            let cond = Cond::Expr(b.ex(&c, line)?);
            let (body, com) = body_or_single(b, &r, line)?;
            let mut other = None;
            if let Some(t) = b.next_text(true) {
                if t == "else" || t.starts_with("else ") || t.starts_with("else.") {
                    b.take_text();
                    other = Some(body_or_single(b, t[4..].trim(), line)?.0);
                }
            }
            // "else .if" chains become one statement
            let mut branches = vec![(cond, body)];
            while let Some(o) = &mut other {
                if o.stmts.len() == 1 && o.stmts[0].labels.is_empty() {
                    if let Kind::If {
                        branches: b2,
                        other: o2,
                    } = &mut o.stmts[0].kind
                    {
                        branches.append(b2);
                        other = o2.take();
                        continue;
                    }
                }
                break;
            }
            Ok((Kind::If { branches, other }, com))
        }
        "for" => {
            let (c, r) = paren_split(&arg).ok_or("(")?;
            let parts = split_top(&c, ';');
            if parts.len() != 3 {
                return Err(c);
            }
            let init = parts[0].trim();
            let mut vars = split_top(init.strip_prefix("var ").unwrap_or(init), ',');
            if vars.is_empty() {
                return Err(c);
            }
            let head = assignment(b, &vars.remove(0), line)?;
            for v in vars {
                let (n, expr) = assignment(b, &v, line)?;
                b.warn(
                    line,
                    "Schleife mit mehreren Variablen: bitte prüfen.",
                    "Loop with several variables: please check.",
                );
                extra.push(b.stmt(
                    line,
                    true,
                    "",
                    vec![],
                    Kind::Assign {
                        name: n,
                        id: None,
                        expr,
                        kind: AssignKind::Var,
                    },
                ));
            }
            let cond = b.ex(&parts[1], line)?;
            let step = assignment(b, &parts[2], line)?;
            let (body, com) = body_or_single(b, &r, line)?;
            Ok((
                Kind::For {
                    var: head.0,
                    id: None,
                    kind: LoopKind::C {
                        init: head.1,
                        cond,
                        step,
                    },
                    body,
                },
                com,
            ))
        }
        "while" => {
            let (c, r) = paren_split(&arg).ok_or("(")?;
            let cond = b.ex(&c, line)?;
            let (body, com) = body_or_single(b, &r, line)?;
            Ok((
                Kind::While {
                    cond,
                    body,
                    neg: false,
                    post: false,
                },
                com,
            ))
        }
        "namespace" => {
            let (body, c) = body_or_single(b, "", line)?;
            Ok((
                Kind::Scope {
                    name: Some(arg),
                    id: None,
                    kind: ScopeKind::Namespace,
                    body,
                },
                c,
            ))
        }
        "zp" if b.open() => {
            let (body, _) = b.body();
            extra.extend(body.stmts);
            Ok((Kind::Empty, None))
        }
        "encoding" => {
            let n = unquote(&arg).unwrap_or_default();
            b.pr.enc = match n.as_str() {
                "ascii" => Enc::Raw,
                "petscii_mixed" => Enc::KickPetMixed,
                "petscii_upper" => Enc::KickPetUpper,
                "screencode_mixed" => Enc::KickScrMixed,
                "screencode_upper" => Enc::KickScrUpper,
                _ => return Err(arg),
            };
            Ok((Kind::Encoding, None))
        }
        "enum" => {
            let t = b.group_text();
            let mut last: Option<Expr> = None;
            for x in split_top(&t, ',') {
                let (n, e) = match x.split_once('=') {
                    Some((n, e)) => (n.trim().to_string(), b.ex(e, line)?),
                    None => (
                        x.trim().to_string(),
                        match &last {
                            None => Expr::int(0),
                            Some(Expr::Num { v, .. }) => Expr::int(*v as i64 + 1),
                            Some(e) => Expr::bin(BinOp::Add, e.clone(), Expr::int(1)),
                        },
                    ),
                };
                if n.is_empty() {
                    continue;
                }
                last = Some(e.clone());
                extra.push(b.stmt(
                    line,
                    true,
                    "",
                    vec![],
                    Kind::Assign {
                        name: n,
                        id: None,
                        expr: e,
                        kind: AssignKind::Const,
                    },
                ));
            }
            Ok((Kind::Empty, None))
        }
        "print" | "printnow" => Ok((
            Kind::Msg {
                level: MsgLevel::Info,
                cond: None,
                items: vec![b.ex(&arg, line).unwrap_or(Expr::Str(arg.clone()))],
            },
            None,
        )),
        "error" => Ok((
            Kind::Msg {
                level: MsgLevel::Error,
                cond: None,
                items: vec![b.ex(&arg, line)?],
            },
            None,
        )),
        "errorif" => {
            let mut p = P::new(&v, Dialect::Kick, b.pr.enc);
            p.i = k;
            let c = p.expr()?;
            p.eat(',');
            let m = p.expr()?;
            Ok((
                Kind::Msg {
                    level: MsgLevel::Error,
                    cond: Some(c),
                    items: vec![m],
                },
                None,
            ))
        }
        "cpu" => {
            let c = arg.trim_start_matches('_').to_ascii_lowercase();
            b.pr.c02 = c.contains("c02");
            Ok((Kind::Cpu(c), None))
        }
        "importonce" => Ok((Kind::ImportOnce, None)),
        "break" | "watch" | "memblock" => Ok((Kind::Drop(s.into()), None)),
        "assert" | "asserterror" => {
            // ".assert "x", { code }, { code }"
            while b.open_now() {
                b.group_text();
                if b.next_text(true).is_some_and(|t| t.starts_with(',')) {
                    b.take_text();
                }
            }
            Ok((Kind::Drop(s.into()), None))
        }
        "filenamespace" => {
            // rest of the file
            let mut body = Body::default();
            b.block(&mut body.stmts, false);
            body.end_line = b.line();
            Ok((
                Kind::Scope {
                    name: Some(arg),
                    id: None,
                    kind: ScopeKind::Namespace,
                    body,
                },
                None,
            ))
        }
        "segmentdef" | "segment" => Ok((
            raw(
                s,
                "Segmente gibt es nur in KickAss. Bitte durch eine feste Adresse (*=) ersetzen",
                "Segments exist only in KickAss. Please replace them by a fixed address (*=)",
            ),
            None,
        )),
        "struct" | "define" | "disk" | "file" | "segmentout" | "plugin" | "filemodify" => {
            unsupported(
                b,
                "Diese KickAss-Funktion gibt es im Ziel nicht",
                "This KickAss feature does not exist in the target",
            )
        }
        _ => unsupported(
            b,
            "Dieser KickAss-Befehl wird nicht unterstützt",
            "This KickAss directive is not supported",
        ),
    }
}
