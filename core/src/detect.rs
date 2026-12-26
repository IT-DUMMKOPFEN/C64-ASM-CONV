//! Guesses the dialect of a source text.

use crate::ast::Dialect;

pub fn detect(text: &str) -> Option<Dialect> {
    let (mut a, mut t, mut k) = (0i32, 0i32, 0i32);
    for l in text.lines().take(4000) {
        let s = l.trim();
        if s.is_empty() {
            continue;
        }
        if s.starts_with("//")
            || s.starts_with("/*")
            || s.starts_with("#import")
            || s.starts_with("#if")
            || s.starts_with("#define")
        {
            k += 3;
            continue;
        }
        let code = s.split(';').next().unwrap_or("").trim();
        if s.starts_with(';') {
            a += 1;
            t += 1;
            continue;
        }
        for w in code.split(|c: char| c.is_whitespace() || c == '(' || c == ':') {
            match w.to_ascii_lowercase().as_str() {
                "!byte" | "!by" | "!word" | "!text" | "!pet" | "!scr" | "!fill" | "!zone"
                | "!macro" | "!if" | "!for" | "!to" | "!src" | "!source" | "!bin" | "!binary"
                | "!set" | "!align" | "!cpu" | "!tx" | "!08" | "!16" | "!ct" | "!convtab"
                | "!pseudopc" | "!addr" | "!skip" | "!hex" | "!ifdef" | "!ifndef" => a += 6,
                ".proc" | ".pend" | ".block" | ".bend" | ".endif" | ".fi" | ".endm"
                | ".endmacro" | ".next" | ".null" | ".ptext" | ".shift" | ".enc" | ".include"
                | ".binary" | ".logical" | ".here" | ".cerror" | ".endproc" | ".endblock"
                | ".endfor" | ".rept" | ".cdef" | ".section" | ".dsection" | ".rta"
                | ".endfunction" | ".elsif" => t += 6,
                ".const" | ".var" | ".label" | ".eval" | ".pc" | ".pseudopc" | ".import"
                | ".pseudocommand" | ".encoding" | ".namespace" | ".segment" | ".segmentdef"
                | ".print" | ".lohifill" | ".fillword" | ".return" | "basicupstart2"
                | "basicupstart" | ".filenamespace" | ".macro" => {
                    if w.eq_ignore_ascii_case(".var")
                        || w.eq_ignore_ascii_case(".macro")
                        || w.eq_ignore_ascii_case(".namespace")
                        || w.eq_ignore_ascii_case(".segment")
                    {
                        // "name .macro" is 64tass
                        if code.starts_with('.') || code.starts_with(':') {
                            k += 6
                        } else {
                            t += 6
                        }
                    } else {
                        k += 6
                    }
                }
                ".byte" | ".word" | ".text" | ".fill" | ".align" => {
                    t += 1;
                    k += 1;
                }
                _ => {}
            }
        }
        if code.starts_with(".if(")
            || code.starts_with(".for(")
            || code.starts_with(".if (")
            || code.starts_with(".for (")
            || code.starts_with('!') && code.ends_with(':')
        {
            k += 6;
        }
        if code.starts_with('+') && code.chars().nth(1).is_some_and(|c| c.is_alphabetic()) {
            a += 4;
        }
        if code.starts_with('#') {
            t += 3;
        }
        if s.contains("//") && !s.contains("://") {
            k += 2;
        }
        if s.contains(';') {
            a += 1;
            t += 1;
        }
        if code.ends_with('{') || code.starts_with('}') {
            a += 1;
            k += 1;
        }
    }
    let m = a.max(t).max(k);
    if m < 3 {
        return None;
    }
    let win = [(a, Dialect::Acme), (t, Dialect::Tass), (k, Dialect::Kick)];
    let mut best: Vec<_> = win.iter().filter(|x| x.0 == m).collect();
    if best.len() == 1 {
        best.pop().map(|x| x.1)
    } else {
        None
    }
}
