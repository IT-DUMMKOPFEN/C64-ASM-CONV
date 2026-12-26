//! Mnemonics: the names differ between the assemblers for illegal opcodes.

use crate::ast::Dialect;

const LEGAL: &[&str] = &[
    "adc", "and", "asl", "bcc", "bcs", "beq", "bit", "bmi", "bne", "bpl", "brk", "bvc", "bvs",
    "clc", "cld", "cli", "clv", "cmp", "cpx", "cpy", "dec", "dex", "dey", "eor", "inc", "inx",
    "iny", "jmp", "jsr", "lda", "ldx", "ldy", "lsr", "nop", "ora", "pha", "php", "pla", "plp",
    "rol", "ror", "rti", "rts", "sbc", "sec", "sed", "sei", "sta", "stx", "sty", "tax", "tay",
    "tsx", "txa", "txs", "tya",
];
const C02: &[&str] = &[
    "bra", "phx", "phy", "plx", "ply", "stz", "trb", "tsb", "wai", "stp",
];

/// Common name for an illegal opcode mnemonic, or the name itself.
pub fn canon(d: Dialect, mn: &str, c02: bool) -> Option<String> {
    let m = mn.to_ascii_lowercase();
    if LEGAL.contains(&m.as_str()) {
        return Some(m);
    }
    if c02 {
        if C02.contains(&m.as_str()) {
            return Some(m);
        }
        if m.len() == 4
            && ["rmb", "smb", "bbr", "bbs"].contains(&&m[..3])
            && (b'0'..=b'7').contains(&m.as_bytes()[3])
        {
            return Some(m);
        }
    }
    let c = match m.as_str() {
        "slo" | "rla" | "sre" | "rra" | "sax" | "lax" | "dcp" | "isc" | "anc" | "arr" | "las"
        | "tas" | "shx" | "shy" => m.as_str(),
        "alr" | "asr" => "alr",
        "sbx" => "sbx",
        "ane" => "ane",
        "lxa" => "lxa",
        "sha" => "sha",
        "jam" => "jam",
        "dop" | "top" if d == Dialect::Acme => "nop",
        "axs" if d != Dialect::Acme => "sbx",
        "xaa" if d != Dialect::Acme => "ane",
        "ahx" if d != Dialect::Acme => "sha",
        "dcm" if d != Dialect::Acme => "dcp",
        "ins" | "isb" if d != Dialect::Acme => "isc",
        "lae" | "lds" if d != Dialect::Acme => "las",
        "shs" if d != Dialect::Acme => "tas",
        "anc2" | "sbc2" if d == Dialect::Kick => m.as_str(),
        _ => return None,
    };
    Some(c.to_string())
}

pub fn is_illegal(c: &str) -> bool {
    !LEGAL.contains(&c)
        && !C02.contains(&c)
        && !(c.len() == 4 && matches!(&c[..3], "rmb" | "smb" | "bbr" | "bbs"))
}

/// Name in the target assembler. `Err` holds the opcode byte for `.byte`.
pub fn name(d: Dialect, c: &str, imm: bool) -> Result<&str, u8> {
    match (d, c) {
        (Dialect::Kick, "alr") => Ok("alr"),
        (Dialect::Acme, "alr") => Ok("asr"),
        (Dialect::Kick, "sbx") => Ok("axs"),
        (Dialect::Kick, "ane") => Ok("xaa"),
        (Dialect::Kick, "sha") => Ok("ahx"),
        (Dialect::Kick, "lxa") => Ok("lax"),
        (Dialect::Kick, "jam") => Err(0x02),
        (Dialect::Acme, "lax") if imm => Ok("lxa"),
        (Dialect::Acme | Dialect::Tass, "anc2") => Err(0x2b),
        (Dialect::Acme | Dialect::Tass, "sbc2") => Err(0xeb),
        _ => Ok(c),
    }
}

/// Has the instruction both a zero page and an absolute form in this mode?
/// `idx`: 0 none, 1 x, 2 y
pub fn has_zp_and_abs(c: &str, idx: u8) -> bool {
    match c {
        "jmp" | "jsr" | "shx" | "shy" | "tas" | "las" | "bra" => false,
        _ if c.starts_with('b') && c != "bit" => false,
        "sha" => false,
        "ldx" | "lax" | "stx" | "sax" => idx != 1,
        _ => idx != 2,
    }
}
