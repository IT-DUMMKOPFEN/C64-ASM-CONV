//! C64-ASM-CONV: translates C64 assembler sources between ACME, 64tass and
//! Kick Assembler, in every direction.

pub mod acme;
pub mod ast;
pub mod detect;
pub mod emit;
pub mod enc;
pub mod expr;
pub mod kick;
pub mod ops;
pub mod parse;
pub mod sem;
pub mod tass;

pub use ast::{Dialect, Level, Message};
pub use detect::detect;

#[derive(Clone, Debug)]
pub struct Options {
    /// 64tass sources are assembled without `-a`
    pub tass_plain: bool,
    /// comment lines at the top of the result
    pub header: bool,
    /// translate included files too
    pub follow: bool,
    /// comments in the result: German or English
    pub german: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            tass_plain: false,
            header: true,
            follow: true,
            german: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OutFile {
    pub source: String,
    pub name: String,
    pub text: String,
    /// source line for each line of the result, 0 = none
    pub map: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Converted {
    pub files: Vec<OutFile>,
    pub messages: Vec<Message>,
    /// source lines, included files counted
    pub lines: usize,
    /// file name from ACME `!to`
    pub outname: Option<String>,
}

/// Name of the translated file: `game.asm` → `game_kick.asm`.
pub fn out_name(name: &str, src: Dialect, dst: Dialect) -> String {
    let (dir, base) = match name.rfind('/') {
        Some(p) => name.split_at(p + 1),
        None => ("", name),
    };
    let (stem, ext) = match base.rfind('.') {
        Some(p) if p > 0 => (&base[..p], &base[p + 1..]),
        _ => (base, "asm"),
    };
    let stem = stem.strip_suffix(&format!("_{}", src.id())).unwrap_or(stem);
    let ext = if ext == "a" && dst != Dialect::Acme {
        "asm"
    } else {
        ext
    };
    format!("{}{}_{}.{}", dir, stem, dst.id(), ext)
}

/// Command line that assembles the result.
pub fn command(dst: Dialect, file: &str, prg: &str) -> String {
    match dst {
        Dialect::Acme => format!("acme -f cbm -o {} {}", prg, file),
        Dialect::Tass => format!("64tass -C -a -o {} {}", prg, file),
        Dialect::Kick => format!("java -jar KickAss.jar {} -o {}", file, prg),
    }
}

/// Translate `text`. `load` reads files relative to the main file.
pub fn convert(
    name: &str,
    text: &str,
    src: Dialect,
    dst: Dialect,
    opt: &Options,
    load: parse::Loader,
) -> Converted {
    let mut p = parse::Project::new(src, load, opt.tass_plain, opt.follow);
    p.add_file(name, text);
    if src == Dialect::Tass {
        tass::sections(&mut p);
    }
    for f in &mut p.files {
        f.once = f
            .stmts
            .iter()
            .any(|s| matches!(s.kind, ast::Kind::ImportOnce));
    }
    // a file that only includes such files is one too
    for _ in 0..4 {
        let once: Vec<bool> = p.files.iter().map(|f| f.once).collect();
        for f in p.files.iter_mut().skip(1) {
            let mut inc = false;
            f.once |= f.stmts.iter().all(|s| {
                s.labels.is_empty()
                    && match &s.kind {
                        ast::Kind::Empty | ast::Kind::Msg { .. } => true,
                        ast::Kind::Include { idx: Some(i), .. } => {
                            inc = true;
                            once[*i]
                        }
                        _ => false,
                    }
            }) && inc;
        }
    }
    let outname = p.outname.clone();
    let lines = p.files.iter().map(|f| f.lines).sum();
    let mut s = sem::Sem::new(p, dst);
    s.run();
    let names: Vec<String> = s
        .files
        .iter()
        .map(|f| out_name(&f.name, src, dst))
        .collect();
    let mut e = emit::Emit::new(&mut s, names.clone(), opt.german);
    e.run();
    let raw = e.raw_enc_used;
    let mut outs: Vec<Option<emit::Out>> = std::mem::take(&mut e.outs);
    drop(e);

    // lines the target needs in front of everything else
    let mut head: Vec<String> = vec![];
    let cm = if dst == Dialect::Kick { "//" } else { ";" };
    if opt.header {
        let base = names[0].rsplit('/').next().unwrap_or("").to_string();
        let prg = format!(
            "{}.prg",
            base.rsplit_once('.').map_or(base.as_str(), |x| x.0)
        );
        head.push(format!(
            "{} C64-ASM-CONV: {} -> {}",
            cm,
            src.title(),
            dst.title()
        ));
        head.push(format!("{} {}", cm, command(dst, &base, &prg)));
        head.push(String::new());
    }
    let n = head.len();
    if dst == Dialect::Tass {
        if s.illegal && !s.has_cpu {
            head.push("        .cpu \"6502i\"".into());
        }
        if raw {
            head.push("        .enc \"ascii_raw\"".into());
            head.push("        .cdef \" ~\", 32".into());
            head.push("        .enc \"none\"".into());
        }
        for y in s.syms.iter().filter(|y| y.predeclare) {
            head.push(format!("{} := 0", y.out));
        }
        let flags = s.undefined_flags.clone();
        if !flags.is_empty() {
            head.push("        .weak".into());
            head.extend(flags.iter().map(|f| format!("{} = 0", f)));
            head.push("        .endweak".into());
        }
    }
    if dst == Dialect::Acme && s.illegal && !s.has_cpu {
        head.push("        !cpu 6510".into());
    }
    if dst == Dialect::Kick {
        for y in s.syms.iter().filter(|y| y.predeclare) {
            head.push(format!(".var {} = 0", y.out));
        }
    }
    if head.len() > n {
        head.push(String::new());
    }

    let mut files = vec![];
    for (i, o) in outs.iter_mut().enumerate() {
        let Some(o) = o.take() else { continue };
        let (mut t, mut m) = (o.text, o.map);
        if i == 0 && !head.is_empty() {
            m.splice(0..0, std::iter::repeat_n(0, head.len()));
            t.splice(0..0, head.clone());
        }
        let mut text = t.join("\n");
        text.push('\n');
        files.push(OutFile {
            source: s.files[i].name.clone(),
            name: names[i].clone(),
            text,
            map: m,
        });
    }
    let mut messages = s.messages;
    // one message per place
    let mut seen = std::collections::HashSet::new();
    messages.retain(|m| seen.insert((m.file, m.line, m.de.clone())));
    messages.sort_by_key(|m| (m.file, m.line));
    Converted {
        files,
        messages,
        lines,
        outname,
    }
}
