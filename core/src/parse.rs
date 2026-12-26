//! Shared parser state, include handling and the brace based block
//! tokenizer used for ACME and Kick Assembler.

use crate::ast::*;
use crate::expr::*;
use std::collections::HashSet;

pub type Loader<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

pub struct Project<'a> {
    pub d: Dialect,
    pub files: Vec<SourceFile>,
    pub load: Loader<'a>,
    pub messages: Vec<Message>,
    pub enc: Enc,
    /// 64tass started without `-a`
    pub tass_plain: bool,
    pub c02: bool,
    pub follow: bool,
    pub tass_macros: HashSet<String>,
    /// encodings defined in a 64tass source, and the one being defined
    pub tass_encs: std::collections::HashMap<String, Enc>,
    pub tass_enc: String,
    pub depth: usize,
    pub outname: Option<String>,
}

impl<'a> Project<'a> {
    pub fn new(d: Dialect, load: Loader<'a>, tass_plain: bool, follow: bool) -> Project<'a> {
        let mut p = Project {
            d,
            files: vec![],
            load,
            messages: vec![],
            enc: Enc::Raw,
            tass_plain,
            c02: false,
            follow,
            tass_macros: HashSet::new(),
            tass_encs: Default::default(),
            tass_enc: String::new(),
            depth: 0,
            outname: None,
        };
        p.enc = p.default_enc();
        p
    }
    pub fn default_enc(&self) -> Enc {
        match self.d {
            Dialect::Acme => Enc::Raw,
            Dialect::Tass if self.tass_plain => Enc::Raw,
            Dialect::Tass => Enc::TassNone,
            Dialect::Kick => Enc::KickScrMixed,
        }
    }
    pub fn msg(&mut self, level: Level, file: usize, line: usize, de: &str, en: &str) {
        self.messages.push(Message {
            level,
            file,
            line,
            de: de.into(),
            en: en.into(),
        });
    }

    pub fn add_file(&mut self, name: &str, text: &str) -> usize {
        let idx = self.files.len();
        self.files.push(SourceFile {
            name: name.into(),
            stmts: vec![],
            once: false,
            lines: text.lines().count(),
        });
        let stmts = match self.d {
            Dialect::Tass => crate::tass::parse(self, idx, text),
            _ => Braces::new(self, idx, text).parse_file(),
        };
        self.files[idx].stmts = stmts;
        idx
    }

    /// Load and parse an included file. Returns its index.
    pub fn include(&mut self, from: usize, line: usize, file: &str) -> Option<usize> {
        if !self.follow {
            return None;
        }
        let dir = match self.files[from].name.rfind('/') {
            Some(p) => self.files[from].name[..p + 1].to_string(),
            None => String::new(),
        };
        for name in [format!("{}{}", dir, file), file.to_string()] {
            let name = normalize(&name);
            if let Some(i) = self.files.iter().position(|f| f.name == name) {
                return Some(i);
            }
            if self.depth > 24 {
                return None;
            }
            if let Some(b) = (self.load)(&name) {
                let text = decode_text(&b);
                self.depth += 1;
                let i = self.add_file(&name, &text);
                self.depth -= 1;
                return Some(i);
            }
        }
        self.msg(
            Level::Warn,
            from,
            line,
            &format!("Eingebundene Datei „{}“ nicht gefunden. Der Verweis bleibt, die Datei wird nicht mit übersetzt.", file),
            &format!("Included file \"{}\" not found. The reference stays, the file is not translated.", file),
        );
        None
    }
}

pub fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut v: Vec<&str> = vec![];
    for part in p.split('/') {
        match part {
            "." | "" if !v.is_empty() || part == "." => {}
            ".." if v.last().is_some_and(|l| *l != ".." && !l.is_empty()) => {
                v.pop();
            }
            x => v.push(x),
        }
    }
    v.join("/")
}

/// UTF-8 (with or without BOM) or Latin-1.
pub fn decode_text(b: &[u8]) -> String {
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

pub fn raw(text: &str, de: &str, en: &str) -> Kind {
    Kind::Raw(text.trim().to_string(), de.to_string(), en.to_string())
}

pub fn syntax(text: &str, e: &str) -> Kind {
    raw(
        text,
        &format!("Zeile nicht verstanden (bei {})", e),
        &format!("Line not understood (at {})", e),
    )
}

pub fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// Visual column with tab stops of 8.
pub fn column(s: &str) -> usize {
    s.chars()
        .fold(0, |c, ch| if ch == '\t' { (c / 8 + 1) * 8 } else { c + 1 })
}

#[derive(Clone, Debug)]
enum Tok {
    Text {
        line: usize,
        lead: Option<String>,
        s: String,
    },
    Open {
        line: usize,
    },
    Close {
        line: usize,
    },
    Com {
        line: usize,
        col: usize,
        s: String,
    },
    Nl {
        line: usize,
    },
}

fn tokenize(text: &str, d: Dialect) -> Vec<Tok> {
    let kick = d == Dialect::Kick;
    let mut out = vec![];
    let mut in_block = false;
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut cur_line = 0;
    let mut cur_lead: Option<String> = None;
    for (n, l) in text.lines().enumerate() {
        let line = n + 1;
        let c: Vec<char> = l.trim_end().chars().collect();
        let mut i = 0;
        let mut first = depth <= 0;
        macro_rules! flush {
            () => {
                if !cur.trim().is_empty() {
                    out.push(Tok::Text {
                        line: cur_line,
                        lead: cur_lead.take(),
                        s: cur.trim().to_string(),
                    });
                }
                cur.clear();
                #[allow(unused_assignments)]
                {
                    cur_lead = None;
                }
            };
        }
        if in_block {
            // inside /* ... */
            let s: String = c.iter().collect();
            if let Some(p) = s.find("*/") {
                in_block = false;
                let t = s[..p].trim_end().to_string();
                if !t.trim().is_empty() {
                    out.push(Tok::Com { line, col: 0, s: t });
                }
                i = s[..p].chars().count() + 2;
            } else {
                out.push(Tok::Com { line, col: 0, s });
                out.push(Tok::Nl { line });
                continue;
            }
        }
        let is_pre = kick && depth <= 0 && l.trim_start().starts_with('#');
        while i < c.len() {
            let ch = c[i];
            if first && cur.is_empty() {
                let mut j = i;
                while j < c.len() && c[j].is_whitespace() {
                    j += 1;
                }
                cur_lead = Some(
                    c[..j]
                        .iter()
                        .map(|x| if x.is_whitespace() { *x } else { ' ' })
                        .collect(),
                );
                first = false;
                if j > i {
                    i = j;
                    continue;
                }
            }
            if ch == ';' && !kick || ch == '/' && kick && c.get(i + 1) == Some(&'/') {
                let k = if kick { 2 } else { 1 };
                let col = column(&c[..i].iter().collect::<String>());
                if depth <= 0 {
                    flush!();
                }
                out.push(Tok::Com {
                    line,
                    col,
                    s: c[i + k..].iter().collect(),
                });
                break;
            }
            if kick && ch == '/' && c.get(i + 1) == Some(&'*') {
                let col = column(&c[..i].iter().collect::<String>());
                let s: String = c[i + 2..].iter().collect();
                if let Some(p) = s.find("*/") {
                    out.push(Tok::Com {
                        line,
                        col,
                        s: s[..p].trim_end().to_string(),
                    });
                    i += 2 + s[..p].chars().count() + 2;
                    continue;
                }
                if depth <= 0 {
                    flush!();
                }
                out.push(Tok::Com { line, col, s });
                in_block = true;
                break;
            }
            if cur.is_empty() {
                if ch.is_whitespace() {
                    i += 1;
                    continue;
                }
                cur_line = line;
            }
            if ch == '"' || (ch == '\'' && !cur.ends_with(|x: char| x.is_alphanumeric())) {
                let esc = !kick || cur.ends_with('@');
                cur.push(ch);
                i += 1;
                while i < c.len() {
                    cur.push(c[i]);
                    if c[i] == '\\' && esc && i + 1 < c.len() {
                        i += 1;
                        cur.push(c[i]);
                    } else if c[i] == ch {
                        break;
                    }
                    i += 1;
                }
                i += 1;
                continue;
            }
            match ch {
                '(' | '[' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' | ']' => {
                    depth -= 1;
                    cur.push(ch);
                }
                '{' if !is_pre => {
                    flush!();
                    depth = 0;
                    out.push(Tok::Open { line });
                }
                '}' if !is_pre => {
                    flush!();
                    depth = 0;
                    out.push(Tok::Close { line });
                }
                ':' if !kick && depth <= 0 => {
                    // label: or statement separator
                    if cur.chars().all(|x| is_id(x) || x == '.' || x == '@') {
                        cur.push(':');
                    }
                    flush!();
                }
                ';' if kick && depth <= 0 => {
                    flush!();
                }
                _ => cur.push(ch),
            }
            i += 1;
        }
        if depth > 0 && kick {
            cur.push(' ');
        } else {
            depth = 0;
            flush!();
        }
        out.push(Tok::Nl { line });
    }
    out
}

pub struct Braces<'p, 'a> {
    pub pr: &'p mut Project<'a>,
    toks: Vec<Tok>,
    pos: usize,
    file: usize,
    used_line: usize,
    stop: bool,
}

pub struct Head {
    pub labels: Vec<Label>,
    pub gap: String,
}

impl<'p, 'a> Braces<'p, 'a> {
    pub fn new(pr: &'p mut Project<'a>, file: usize, text: &str) -> Self {
        let toks = tokenize(text, pr.d);
        Braces {
            pr,
            toks,
            pos: 0,
            file,
            used_line: 0,
            stop: false,
        }
    }

    pub fn parse_file(&mut self) -> Vec<Stmt> {
        let mut out = vec![];
        loop {
            self.block(&mut out, false);
            if self.pos >= self.toks.len() || self.stop {
                return out;
            }
            // stray closing brace
            let line = self.line();
            self.pos += 1;
            out.push(self.stmt(
                line,
                true,
                "",
                vec![],
                raw(
                    "}",
                    "Schließende Klammer ohne Anfang",
                    "Closing brace without a start",
                ),
            ));
        }
    }

    pub fn line(&self) -> usize {
        match self.toks.get(self.pos) {
            Some(
                Tok::Text { line, .. }
                | Tok::Open { line }
                | Tok::Close { line }
                | Tok::Com { line, .. }
                | Tok::Nl { line },
            ) => *line,
            None => self.toks.len(),
        }
    }

    pub fn stmt(
        &self,
        line: usize,
        first: bool,
        indent: &str,
        labels: Vec<Label>,
        kind: Kind,
    ) -> Stmt {
        Stmt {
            file: self.file,
            line,
            first,
            indent: indent.into(),
            gap: " ".into(),
            labels,
            kind,
            comment: None,
            order: 0,
        }
    }

    pub fn warn(&mut self, line: usize, de: &str, en: &str) {
        let f = self.file;
        self.pr.msg(Level::Warn, f, line, de, en);
    }
    pub fn info(&mut self, line: usize, de: &str, en: &str) {
        let f = self.file;
        self.pr.msg(Level::Info, f, line, de, en);
    }

    pub fn ex(&mut self, s: &str, line: usize) -> Result<Expr, String> {
        let v = chars(s);
        let mut p = P::new(&v, self.pr.d, self.pr.enc);
        let e = p.expr()?;
        if !p.end() {
            return Err(format!("'{}'", p.rest()));
        }
        if p.lohi_doubt {
            self.doubt(line);
        }
        Ok(e)
    }

    pub fn doubt(&mut self, line: usize) {
        self.info(
            line,
            "„<“ oder „>“ vor einer Rechnung ohne Klammern: gelesen als Low-/High-Byte der ganzen Rechnung.",
            "\"<\" or \">\" in front of a calculation without brackets: read as low/high byte of the whole calculation.",
        );
    }

    pub fn list(&mut self, s: &str, line: usize) -> Result<Vec<Expr>, String> {
        let mut v = vec![];
        for p in split_esc(s, ',', self.pr.d == Dialect::Acme) {
            v.push(self.ex(&p, line)?);
        }
        Ok(v)
    }

    /// Is the next token (skipping line ends for Kick) an opening brace?
    pub fn open(&mut self) -> bool {
        let mut k = self.pos;
        if self.pr.d == Dialect::Kick {
            while matches!(self.toks.get(k), Some(Tok::Nl { .. } | Tok::Com { .. })) {
                k += 1;
            }
        }
        matches!(self.toks.get(k), Some(Tok::Open { .. }))
    }

    /// Opening brace directly behind the current statement?
    pub fn open_now(&self) -> bool {
        matches!(self.toks.get(self.pos), Some(Tok::Open { .. }))
    }

    /// Text of the next statement.
    pub fn next_text(&self, skip_nl: bool) -> Option<String> {
        let mut k = self.pos;
        while skip_nl && matches!(self.toks.get(k), Some(Tok::Nl { .. } | Tok::Com { .. })) {
            k += 1;
        }
        match self.toks.get(k) {
            Some(Tok::Text { s, .. }) => Some(s.clone()),
            _ => None,
        }
    }
    pub fn take_text(&mut self) -> String {
        while !matches!(self.toks.get(self.pos), Some(Tok::Text { .. })) {
            self.pos += 1;
        }
        if let Tok::Text { s, line, .. } = &self.toks[self.pos] {
            let s = s.clone();
            self.used_line = *line;
            self.pos += 1;
            return s;
        }
        String::new()
    }

    /// Parse `{ ... }`; the opening brace must follow. A comment behind the
    /// brace is returned for the head statement.
    pub fn body(&mut self) -> (Body, Option<Comment>) {
        let mut head = None;
        loop {
            match self.toks.get(self.pos) {
                Some(Tok::Open { line }) => {
                    self.used_line = *line;
                    self.pos += 1;
                    break;
                }
                Some(Tok::Com { col, s, .. }) => {
                    head = Some(Comment {
                        col: *col,
                        text: s.clone(),
                    });
                    self.pos += 1;
                }
                Some(_) => self.pos += 1,
                None => return (Body::default(), head),
            }
        }
        if let Some(Tok::Com { col, s, .. }) = self.toks.get(self.pos) {
            head = Some(Comment {
                col: *col,
                text: s.clone(),
            });
            self.pos += 1;
        }
        let mut b = Body::default();
        self.block(&mut b.stmts, false);
        b.end_line = self.line();
        self.used_line = b.end_line;
        if self.pos < self.toks.len() {
            self.pos += 1; // }
        } else if !self.stop {
            let l = b.end_line;
            self.warn(
                l,
                "Eine geschweifte Klammer wird nicht geschlossen.",
                "A curly brace is never closed.",
            );
        }
        if let Some(Tok::Com { col, s, .. }) = self.toks.get(self.pos) {
            b.end_comment = Some(Comment {
                col: *col,
                text: s.clone(),
            });
            self.pos += 1;
        }
        (b, head)
    }

    /// Raw text of a `{ }` group (for `.enum` and friends).
    pub fn group_text(&mut self) -> String {
        let mut t = String::new();
        let mut depth = 0;
        while let Some(k) = self.toks.get(self.pos) {
            match k {
                Tok::Open { line } => {
                    self.used_line = *line;
                    if depth > 0 {
                        t.push('{');
                    }
                    depth += 1;
                }
                Tok::Close { line } => {
                    self.used_line = *line;
                    depth -= 1;
                    if depth == 0 {
                        self.pos += 1;
                        return t;
                    }
                    t.push('}');
                }
                Tok::Text { s, .. } => {
                    if !t.is_empty() && !t.ends_with(',') && !s.starts_with(',') {
                        t.push(' ');
                    }
                    t.push_str(s)
                }
                _ => {}
            }
            self.pos += 1;
        }
        t
    }

    /// Statements up to a closing brace (not consumed), the end of the file
    /// or, with `pre`, a Kick preprocessor `#elif/#else/#endif`.
    pub fn block(&mut self, out: &mut Vec<Stmt>, pre: bool) {
        while let Some(t) = self.toks.get(self.pos).cloned() {
            if self.stop {
                return;
            }
            match t {
                Tok::Close { .. } => return,
                Tok::Nl { line } => {
                    if self.used_line != line {
                        out.push(self.stmt(line, true, "", vec![], Kind::Empty));
                    }
                    self.used_line = line;
                    self.pos += 1;
                }
                Tok::Com { line, col, s } => {
                    self.pos += 1;
                    let c = Comment { col, text: s };
                    match out.last_mut() {
                        Some(l)
                            if l.line == line
                                && l.comment.is_none()
                                && self.used_line == line
                                && !matches!(l.kind, Kind::Empty if l.labels.is_empty()) =>
                        {
                            l.comment = Some(c)
                        }
                        _ => {
                            let mut st =
                                self.stmt(line, true, &" ".repeat(col), vec![], Kind::Empty);
                            st.comment = Some(c);
                            out.push(st);
                        }
                    }
                    self.used_line = line;
                }
                Tok::Open { line } => {
                    let (b, c) = self.body();
                    let mut st = self.stmt(
                        line,
                        true,
                        "",
                        vec![],
                        Kind::Scope {
                            name: None,
                            id: None,
                            kind: ScopeKind::Block,
                            body: b,
                        },
                    );
                    st.comment = c;
                    out.push(st);
                }
                Tok::Text { line, lead, s } => {
                    if pre && (s.starts_with("#e")) {
                        return;
                    }
                    self.pos += 1;
                    let first = self.used_line != line;
                    self.used_line = line;
                    let n = out.len();
                    let ind = lead.unwrap_or_default();
                    match self.pr.d {
                        Dialect::Acme => crate::acme::statement(self, out, line, first, &ind, &s),
                        _ => crate::kick::statement(self, out, line, first, &ind, &s),
                    }
                    // comment behind a head line "x {"
                    let _ = n;
                }
            }
        }
    }

    pub fn finish(&mut self) {
        self.stop = true;
    }
    pub fn file(&self) -> usize {
        self.file
    }
}

/// Split at a separator outside of quotes and brackets.
pub fn split_top(s: &str, sep: char) -> Vec<String> {
    split_esc(s, sep, false)
}

/// The same; `esc`: a backslash protects the next character (ACME).
pub fn split_esc(s: &str, sep: char, esc: bool) -> Vec<String> {
    let mut v = vec![];
    let mut depth = 0;
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut prev = '\0';
    let mut esc_now = esc;
    for c in s.chars() {
        if let Some(k) = q {
            cur.push(c);
            if c == k && !(esc_now && prev == '\\') {
                q = None;
            }
            prev = if prev == '\\' && c == '\\' { '\0' } else { c };
            continue;
        }
        match c {
            '"' | '\'' => {
                esc_now = esc || cur.ends_with('@');
                q = Some(c);
                cur.push(c);
                prev = '\0';
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(c);
            }
            c if c == sep && depth == 0 => v.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    if !cur.trim().is_empty() || !v.is_empty() {
        v.push(cur);
    }
    v
}

/// Text between the first `(` and its partner, and what follows.
pub fn paren_split(s: &str) -> Option<(String, String)> {
    let v = chars(s.trim_start());
    if v.first() != Some(&'(') {
        return None;
    }
    let mut depth = 0;
    let mut q: Option<char> = None;
    for (i, &c) in v.iter().enumerate() {
        if let Some(k) = q {
            if c == k {
                q = None;
            }
            continue;
        }
        match c {
            '"' => q = Some(c),
            '\'' if v.get(i + 2) == Some(&'\'') => q = Some(c),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((
                        v[1..i].iter().collect(),
                        v[i + 1..].iter().collect::<String>().trim().to_string(),
                    ));
                }
            }
            _ => {}
        }
    }
    None
}

pub fn unquote(s: &str) -> Option<String> {
    let s = s.trim();
    let q = s.chars().next()?;
    if q == '<' && s.ends_with('>') {
        return Some(s[1..s.len() - 1].to_string());
    }
    if (q == '"' || q == '\'') && s.len() >= 2 && s.ends_with(q) {
        return Some(s[1..s.len() - 1].to_string());
    }
    None
}
