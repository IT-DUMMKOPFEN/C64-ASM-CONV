//! Character tables of the three assemblers.

use crate::ast::Enc;

/// Byte that `c` becomes in the encoding, or None when the assembler rejects
/// the character or its value is not documented.
pub fn code(e: Enc, c: char) -> Option<u8> {
    let u = c as u32;
    if u > 0xff {
        return None;
    }
    let b = u as u8;
    if (0x20..0x40).contains(&b) {
        return if e == Enc::Unknown { None } else { Some(b) };
    }
    if e == Enc::Unknown {
        // codes 32..63 are the same everywhere; others are not
        return None;
    }
    let lower = b.is_ascii_lowercase();
    let upper = b.is_ascii_uppercase();
    match e {
        Enc::Raw => Some(b),
        Enc::AcmePet => Some(match b {
            _ if lower => b - 0x20,
            _ if upper => b + 0x80,
            _ => b,
        }),
        Enc::AcmeScr => match b {
            _ if lower => Some(b - 0x60),
            _ if upper => Some(b),
            b'@' | b'[' | b'\\' | b']' | b'^' | b'_' => Some(b - 0x40),
            b'`' => Some(0x40),
            _ => Some(b),
        },
        Enc::KickPetMixed => Some(match b {
            _ if lower => b - 0x20,
            _ if upper => b + 0x80,
            _ => b,
        }),
        Enc::KickPetUpper => Some(b),
        Enc::KickScrMixed => Some(match b {
            _ if lower => b - 0x60,
            b'@' | b'[' | b']' => b - 0x40,
            _ => b,
        }),
        Enc::KickScrUpper => Some(match b {
            _ if upper => b - 0x40,
            b'@' | b'[' | b']' => b - 0x40,
            _ => b,
        }),
        Enc::TassNone => match b {
            _ if lower => Some(b - 0x20),
            _ if upper => Some(b + 0x80),
            b'@' | b'[' | b']' => Some(b),
            _ => None,
        },
        Enc::TassScreen => match b {
            _ if lower => Some(b - 0x60),
            _ if upper => Some(b),
            b'@' | b'[' | b']' => Some(b - 0x40),
            _ => None,
        },
        Enc::Unknown => None,
    }
}

/// Character that gives `b` in the encoding; `hint` is tried first.
pub fn decode(e: Enc, b: u8, hint: Option<char>) -> Option<char> {
    if let Some(h) = hint {
        if code(e, h) == Some(b) && (' '..='~').contains(&h) {
            return Some(h);
        }
    }
    (0x20u8..0x7f)
        .map(|x| x as char)
        .find(|&c| code(e, c) == Some(b))
}

/// Matching encoding of the target assembler.
pub fn target(e: Enc, dst: crate::ast::Dialect) -> Enc {
    use crate::ast::Dialect::*;
    use Enc::*;
    match dst {
        Acme => match e {
            AcmePet | TassNone | KickPetMixed | KickPetUpper => AcmePet,
            AcmeScr | TassScreen | KickScrMixed | KickScrUpper => AcmeScr,
            _ => Raw,
        },
        Tass => match e {
            AcmePet | TassNone | KickPetMixed | KickPetUpper => TassNone,
            AcmeScr | TassScreen | KickScrMixed | KickScrUpper => TassScreen,
            _ => Raw,
        },
        Kick => match e {
            AcmePet | TassNone | KickPetMixed => KickPetMixed,
            KickPetUpper => KickPetUpper,
            AcmeScr | TassScreen | KickScrMixed => KickScrMixed,
            KickScrUpper => KickScrUpper,
            _ => Raw,
        },
    }
}
