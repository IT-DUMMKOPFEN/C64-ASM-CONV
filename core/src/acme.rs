//! ACME source parser.

use crate::ast::*;
use crate::expr::*;
use crate::ops;
use crate::parse::*;

pub fn named(n: &str) -> Label {
    Label::Named {
        name: n.into(),
        id: None,
    }
}

pub fn statement(
    b: &mut Braces,
    out: &mut Vec<Stmt>,
    line: usize,
    first: bool,
    indent: &str,
    text: &str,
) {
    let mut labels = vec![];
    let v = chars(text);
    let mut p = P::new(&v, Dialect::Acme, b.pr.enc);
    let mut gap = String::from(" ");
    // label left over from "name:" on the same line
    if let Some(l) = out.last() {
        if l.line == line && matches!(l.kind, Kind::Empty) && !l.labels.is_empty() && !first {
            let l = out.pop().unwrap();
            labels = l.labels;
            let mut st_first = l.first;
            std::mem::swap(&mut st_first, &mut { first });
            return finish(b, out, line, l.first, &l.indent, labels, gap, p);
        }
    }
    // labels
    let c = p.peek();
    if c == '+' || c == '-' {
        let mut k = 0;
        while p.at(k) == c {
            k += 1;
        }
        let n = p.at(k);
        if n == '\0' || n.is_whitespace() || n == ':' {
            labels.push(Label::Anon {
                name: c.to_string().repeat(k),
                plus: c == '+',
                minus: c == '-',
                id: None,
            });
            p.i += k;
            if p.peek() == ':' {
                p.i += 1;
            }
            gap = take_gap(&mut p);
        }
    } else if is_id_start(c) || ((c == '.' || c == '@') && is_id_start(p.at(1))) {
        let save = p.i;
        let pre = if c == '.' || c == '@' {
            p.i += 1;
            c.to_string()
        } else {
            String::new()
        };
        let n = format!("{}{}", pre, p.ident());
        let after = p.peek();
        let is_mn =
            pre.is_empty() && ops::canon(Dialect::Acme, &n, b.pr.c02).is_some() && after != ':';
        let mut k = 0;
        while p.at(k).is_whitespace() {
            k += 1;
        }
        let assign = p.at(k) == '=' && p.at(k + 1) != '=';
        if is_mn && !assign || assign {
            if assign {
                gap = " ".repeat(k.max(1));
            }
            p.i = save;
        } else {
            if after == ':' {
                p.i += 1;
            }
            labels.push(named(&n));
            gap = wider(take_gap(&mut p), (after == ':') as usize);
        }
    }
    finish(b, out, line, first, indent, labels, gap, p)
}

/// Room for the characters around a label (`:` or `!`).
pub fn wider(g: String, n: usize) -> String {
    if g.contains('\t') {
        g
    } else {
        g + &" ".repeat(n)
    }
}

pub fn take_gap(p: &mut P) -> String {
    let st = p.i;
    p.ws();
    let g: String = p.s[st..p.i].iter().collect();
    if g.is_empty() {
        " ".into()
    } else {
        g
    }
}

fn finish(
    b: &mut Braces,
    out: &mut Vec<Stmt>,
    line: usize,
    first: bool,
    indent: &str,
    labels: Vec<Label>,
    gap: String,
    mut p: P,
) {
    p.ws();
    let rest = p.rest();
    let mut st = b.stmt(line, first, indent, labels, Kind::Empty);
    st.gap = gap;
    if rest.is_empty() {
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

/// `!ifdef name !eof` where the file defines `name` itself: include it once.
fn guard(arg: &str, text: &str) -> bool {
    let Some((n, r)) = arg.split_once(char::is_whitespace) else {
        return false;
    };
    matches!(r.trim(), "!eof" | "!endoffile")
        && text.lines().any(|l| {
            l.trim_start()
                .strip_prefix(n)
                .is_some_and(|r| r.trim_start().starts_with('='))
        })
}

/// ACME allows the same constant twice if the value is the same. The others
/// do not, so only the first one stays.
pub fn drop_repeated(stmts: &mut [Stmt], text: &str) {
    let mut seen: std::collections::HashMap<String, Expr> = Default::default();
    let lines: Vec<&str> = text.lines().collect();
    for s in stmts {
        let Kind::Assign {
            name,
            expr,
            kind: AssignKind::Const,
            ..
        } = &s.kind
        else {
            continue;
        };
        if name.starts_with(['.', '@']) || !s.labels.is_empty() {
            continue;
        }
        if seen.get(name) != Some(expr) {
            seen.entry(name.clone()).or_insert_with(|| expr.clone());
            continue;
        }
        let l = lines.get(s.line.wrapping_sub(1)).unwrap_or(&"");
        let l = l.split(';').next().unwrap_or("").trim();
        s.kind = Kind::Drop(l.to_string());
    }
}

fn need(b: &mut Braces) -> Result<(Body, Option<Comment>), String> {
    if b.open() {
        Ok(b.body())
    } else {
        Err("{".into())
    }
}

fn op(b: &mut Braces, s: &str, line: usize, extra: &mut Vec<Stmt>) -> K {
    let v = chars(s);
    let mut p = P::new(&v, Dialect::Acme, b.pr.enc);
    let c = p.peek();
    // program counter
    if c == '*' {
        p.i += 1;
        if p.eat('=') {
            let parts = split_esc(&p.rest(), ',', true);
            if parts.is_empty() {
                return Err(s.into());
            }
            let e = b.ex(&parts[0], line)?;
            let name = parts.iter().skip(1).find_map(|x| {
                x.split_once("name")
                    .map(|y| y.1.trim().trim_matches('"').to_string())
            });
            return Ok((
                Kind::Org {
                    expr: e,
                    name,
                    virt: false,
                },
                None,
            ));
        }
        return Err("*".into());
    }
    if c == '+' {
        p.i += 1;
        p.ws();
        let pre = if p.peek() == '.' {
            p.i += 1;
            "."
        } else {
            ""
        };
        let n = format!("{}{}", pre, p.ident());
        let mut args = vec![];
        for a in split_esc(&p.rest(), ',', true) {
            let a = a.trim();
            if let Some(r) = a.strip_prefix('~') {
                args.push(Arg::Ref(b.ex(r, line)?));
            } else {
                args.push(Arg::Val(b.ex(a, line)?));
            }
        }
        return Ok((
            Kind::Call {
                name: n,
                id: None,
                args,
            },
            None,
        ));
    }
    if c == '!' {
        return pseudo(b, s, line, extra);
    }
    let pre = if (c == '.' || c == '@') && is_id_start(p.at(1)) {
        p.i += 1;
        c.to_string()
    } else {
        String::new()
    };
    let n = format!("{}{}", pre, p.ident());
    if n.is_empty() {
        return Err(s.into());
    }
    let save = p.i;
    p.ws();
    if p.peek() == '=' && p.at(1) != '=' {
        p.i += 1;
        let e = b.ex(&p.rest(), line)?;
        return Ok((
            Kind::Assign {
                name: n,
                id: None,
                expr: e,
                kind: AssignKind::Const,
            },
            None,
        ));
    }
    p.i = save;
    let mn = ops::canon(Dialect::Acme, &n, b.pr.c02).ok_or_else(|| n.clone())?;
    let mut force = Force::No;
    if p.peek() == '+' {
        match p.at(1) {
            '1' => force = Force::Zp,
            '2' => force = Force::Abs,
            _ => return Err(p.rest()),
        }
        p.i += 2;
    }
    let (mode, _) = p.operand()?;
    if !p.end() {
        return Err(p.rest());
    }
    Ok((
        Kind::Instr {
            mn,
            mode,
            force,
            arg_label: None,
        },
        None,
    ))
}

fn pseudo(b: &mut Braces, s: &str, line: usize, extra: &mut Vec<Stmt>) -> K {
    let v = chars(s);
    let mut k = 1;
    while k < v.len() && is_id(v[k]) {
        k += 1;
    }
    let name: String = v[1..k].iter().collect::<String>().to_ascii_lowercase();
    let arg: String = v[k..].iter().collect::<String>().trim().to_string();
    let data = |b: &mut Braces, size: usize, be: bool| -> K {
        Ok((
            Kind::Data {
                size,
                be,
                items: b.list(&arg, line)?,
            },
            None,
        ))
    };
    let text = |b: &mut Braces, enc: Enc, a: &str, xor: Option<Expr>| -> K {
        let save = b.pr.enc;
        b.pr.enc = enc;
        let r = b.list(a, line);
        b.pr.enc = save;
        Ok((
            Kind::Text {
                items: r?,
                enc,
                null: false,
                plen: false,
                shift: false,
                xor,
            },
            None,
        ))
    };
    match name.as_str() {
        "byte" | "by" | "8" | "08" => data(b, 1, false),
        "word" | "wo" | "16" | "le16" => data(b, 2, false),
        "be16" => data(b, 2, true),
        "24" | "le24" => data(b, 3, false),
        "be24" => data(b, 3, true),
        "32" | "le32" => data(b, 4, false),
        "be32" => data(b, 4, true),
        "hex" | "h" => {
            let h: Vec<char> = arg.chars().filter(|c| !c.is_whitespace()).collect();
            let mut items = vec![];
            for p in h.chunks(2) {
                let t: String = p.iter().collect();
                items.push(Expr::hex(
                    i64::from_str_radix(&t, 16).map_err(|_| t.clone())?,
                ));
            }
            Ok((
                Kind::Data {
                    size: 1,
                    be: false,
                    items,
                },
                None,
            ))
        }
        "text" | "tx" => {
            let e = b.pr.enc;
            text(b, e, &arg, None)
        }
        "pet" => text(b, Enc::AcmePet, &arg, None),
        "scr" => text(b, Enc::AcmeScr, &arg, None),
        "raw" => text(b, Enc::Raw, &arg, None),
        "scrxor" => {
            let parts = split_esc(&arg, ',', true);
            if parts.is_empty() {
                return Err(s.into());
            }
            let x = b.ex(&parts[0], line)?;
            text(b, Enc::AcmeScr, &parts[1..].join(","), Some(x))
        }
        "fill" | "fi" => {
            let mut l = b.list(&arg, line)?;
            if l.is_empty() {
                return Err(arg);
            }
            let value = if l.len() > 1 {
                l.remove(1)
            } else {
                Expr::int(0)
            };
            Ok((
                Kind::Fill {
                    count: l.remove(0),
                    value,
                    size: 1,
                    var: None,
                    lohi: false,
                },
                None,
            ))
        }
        "skip" => Ok((
            Kind::Reserve {
                count: b.ex(&arg, line)?,
            },
            None,
        )),
        "align" => {
            let mut l = b.list(&arg, line)?;
            if l.len() < 2 {
                return Err(arg);
            }
            let fill = if l.len() > 2 {
                l.pop()
            } else {
                Some(Expr::hex(0xea))
            };
            let rest = l.pop().unwrap();
            let and = l.pop().unwrap();
            let interval = match &and {
                Expr::Num { v, .. } => Expr::int(*v as i64 + 1),
                e => Expr::bin(BinOp::Add, Expr::Paren(Box::new(e.clone())), Expr::int(1)),
            };
            let rest = match &rest {
                Expr::Num { v, .. } if *v == 0.0 => None,
                e => Some(e.clone()),
            };
            Ok((
                Kind::Align {
                    interval,
                    rest,
                    fill,
                },
                None,
            ))
        }
        "binary" | "bin" => {
            let parts = split_esc(&arg, ',', true);
            if parts.is_empty() {
                return Err(s.into());
            }
            let file = unquote(&parts[0]).ok_or_else(|| parts[0].clone())?;
            let get = |b: &mut Braces, i: usize| -> Result<Option<Expr>, String> {
                match parts.get(i) {
                    Some(t) if !t.trim().is_empty() => Ok(Some(b.ex(t, line)?)),
                    _ => Ok(None),
                }
            };
            let len = get(b, 1)?;
            let skip = get(b, 2)?;
            Ok((Kind::Binary { file, skip, len }, None))
        }
        "source" | "src" => {
            let file = unquote(&arg).ok_or_else(|| arg.clone())?;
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
        "zone" | "zn" | "sz" | "subzone" => {
            let n = if arg.is_empty() {
                None
            } else {
                Some(arg.clone())
            };
            if b.open() {
                let (body, c) = b.body();
                return Ok((
                    Kind::Scope {
                        name: n,
                        id: None,
                        kind: ScopeKind::Zone,
                        body,
                    },
                    c,
                ));
            }
            Ok((Kind::ZoneSwitch(n), None))
        }
        "ifdef" if guard(&arg, &b.pr.text) => Ok((Kind::ImportOnce, None)),
        "if" | "ifdef" | "ifndef" => {
            let cond = |b: &mut Braces, w: &str, a: &str| -> Result<Cond, String> {
                Ok(match w {
                    "if" => Cond::Expr(b.ex(a, line)?),
                    "ifdef" => Cond::IfDef(a.trim().into(), None),
                    _ => Cond::IfNDef(a.trim().into(), None),
                })
            };
            let c0 = cond(b, &name, &arg)?;
            let (body, com) = need(b)?;
            let mut branches = vec![(c0, body)];
            let mut other = None;
            while let Some(t) = b.next_text(false) {
                if t != "else" && !t.starts_with("else ") {
                    break;
                }
                b.take_text();
                let r = t[4..].trim().to_string();
                if r.is_empty() {
                    other = Some(need(b)?.0);
                    break;
                }
                let (w, a) = r.split_once(char::is_whitespace).unwrap_or((&r, ""));
                let c = cond(b, w, a)?;
                branches.push((c, need(b)?.0));
            }
            Ok((Kind::If { branches, other }, com))
        }
        "for" => {
            let kind;
            let var;
            if let Some((v, l)) = arg.split_once(" in ") {
                var = v.trim().to_string();
                kind = LoopKind::In(b.ex(l, line)?);
            } else {
                let parts = split_esc(&arg, ',', true);
                if parts.is_empty() {
                    return Err(s.into());
                }
                var = parts[0].trim().to_string();
                let a = b.ex(parts.get(1).ok_or("!for")?, line)?;
                kind = match parts.get(2) {
                    Some(e) => LoopKind::Range {
                        start: a,
                        end: b.ex(e, line)?,
                    },
                    None => LoopKind::Range {
                        start: Expr::int(1),
                        end: a,
                    },
                };
            }
            let (body, c) = need(b)?;
            Ok((
                Kind::For {
                    var,
                    id: None,
                    kind,
                    body,
                },
                c,
            ))
        }
        "while" | "do" => {
            let word = |t: &str| -> Option<(bool, String)> {
                t.strip_prefix("while")
                    .map(|r| (false, r.to_string()))
                    .or_else(|| t.strip_prefix("until").map(|r| (true, r.to_string())))
            };
            let full = if name == "while" {
                format!("while {}", arg)
            } else {
                arg.clone()
            };
            if let Some((neg, c)) = word(&full) {
                let cond = b.ex(&c, line)?;
                let (body, com) = need(b)?;
                return Ok((
                    Kind::While {
                        cond,
                        body,
                        neg,
                        post: false,
                    },
                    com,
                ));
            }
            let (body, com) = need(b)?;
            if let Some((neg, c)) = b.next_text(false).as_deref().and_then(word) {
                b.take_text();
                let cond = b.ex(&c, line)?;
                return Ok((
                    Kind::While {
                        cond,
                        body,
                        neg,
                        post: true,
                    },
                    com,
                ));
            }
            Err("!do".into())
        }
        "macro" => {
            let mut p = P::new(&v, Dialect::Acme, b.pr.enc);
            p.i = k;
            p.ws();
            let pre = if p.peek() == '.' {
                p.i += 1;
                "."
            } else {
                ""
            };
            let n = format!("{}{}", pre, p.ident());
            let mut params = vec![];
            for a in split_esc(&p.rest(), ',', true) {
                let a = a.trim();
                let byref = a.starts_with('~');
                params.push(Param {
                    name: a.trim_start_matches('~').trim().into(),
                    default: None,
                    byref,
                    id: None,
                });
            }
            let (body, c) = need(b)?;
            Ok((
                Kind::Macro {
                    name: n,
                    id: None,
                    params,
                    body,
                    pseudo: false,
                    open: false,
                },
                c,
            ))
        }
        "set" | "addr" | "address" => {
            if arg.is_empty() && name != "set" {
                let (body, _) = need(b)?;
                extra.extend(body.stmts);
                return Ok((Kind::Empty, None));
            }
            let (n, e) = arg.split_once('=').ok_or_else(|| arg.clone())?;
            let expr = b.ex(e, line)?;
            let kind = if name == "set" {
                AssignKind::Var
            } else {
                AssignKind::Const
            };
            Ok((
                Kind::Assign {
                    name: n.trim().into(),
                    id: None,
                    expr,
                    kind,
                },
                None,
            ))
        }
        "pseudopc" => {
            let addr = b.ex(&arg, line)?;
            let (body, c) = need(b)?;
            Ok((Kind::PseudoPc { addr, body }, c))
        }
        "convtab" | "ct" => {
            let e = match arg.as_str() {
                "pet" => Enc::AcmePet,
                "scr" => Enc::AcmeScr,
                "raw" => Enc::Raw,
                _ => {
                    return Ok((
                        raw(
                            s,
                            "Eigene Zeichentabelle: bitte von Hand übertragen",
                            "Custom character table: please convert by hand",
                        ),
                        None,
                    ))
                }
            };
            if b.open() {
                let save = std::mem::replace(&mut b.pr.enc, e);
                let (body, _) = b.body();
                b.pr.enc = save;
                extra.extend(body.stmts);
                return Ok((Kind::Empty, None));
            }
            b.pr.enc = e;
            Ok((Kind::Encoding, None))
        }
        "cpu" => {
            let c = arg.to_ascii_lowercase();
            b.pr.c02 = c.contains("c02") || c.contains("ce02") || c == "65816";
            Ok((Kind::Cpu(c), None))
        }
        "to" => {
            if let Some(f) = split_esc(&arg, ',', true).first().and_then(|x| unquote(x)) {
                b.pr.outname = Some(f);
            }
            Ok((Kind::Drop(s.into()), None))
        }
        "sl" | "symbollist" | "nowarn" => Ok((Kind::Drop(s.into()), None)),
        "initmem" => {
            b.info(line, "!initmem hat kein Gegenstück als Befehl (KickAss: -fillbyte). Zeile bleibt als Kommentar.", "!initmem has no matching directive (KickAss: -fillbyte). The line stays as a comment.");
            Ok((Kind::Drop(s.into()), None))
        }
        "error" | "serious" | "warn" => {
            let level = if name == "warn" {
                MsgLevel::Warn
            } else {
                MsgLevel::Error
            };
            Ok((
                Kind::Msg {
                    level,
                    cond: None,
                    items: b.list(&arg, line)?,
                },
                None,
            ))
        }
        "eof" | "endoffile" => {
            b.finish();
            Ok((Kind::Drop(s.into()), None))
        }
        _ => Ok((
            raw(
                s,
                "Dieser ACME-Befehl wird nicht unterstützt",
                "This ACME directive is not supported",
            ),
            None,
        )),
    }
}
