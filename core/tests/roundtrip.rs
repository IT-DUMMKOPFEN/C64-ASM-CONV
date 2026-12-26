//! Translates the feature files in tests/data in every direction, assembles
//! original and result with the real assemblers and compares the bytes.
//! Needs `acme` and `64tass` in the PATH. With KICKASS_JAR set to the path of
//! KickAss.jar, Kick sources and results are assembled too; without it they
//! are checked by translating them back.
use asmconv_core::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

struct Src {
    d: Dialect,
    main: String,
    files: HashMap<String, String>,
}

fn load(d: Dialect, main: &str) -> Src {
    let mut files = HashMap::new();
    for f in std::fs::read_dir(data()).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|e| e == "asm") {
            files.insert(
                p.file_name().unwrap().to_string_lossy().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            );
        }
    }
    Src {
        d,
        main: main.into(),
        files,
    }
}

fn to(s: &Src, dst: Dialect) -> Src {
    let loader = |f: &str| {
        s.files
            .get(f)
            .map(|t| t.as_bytes().to_vec())
            .or_else(|| std::fs::read(data().join(f)).ok())
    };
    let r = convert(
        &s.main,
        &s.files[&s.main],
        s.d,
        dst,
        &Options::default(),
        &loader,
    );
    let bad: Vec<_> = r
        .messages
        .iter()
        .filter(|m| m.level == Level::Error)
        .collect();
    assert!(bad.is_empty(), "{:?} -> {:?}: {:?}", s.d, dst, bad);
    Src {
        d: dst,
        main: r.files[0].name.clone(),
        files: r.files.into_iter().map(|f| (f.name, f.text)).collect(),
    }
}

fn assemble(s: &Src, tag: &str) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("asmconv-{}-{}", std::process::id(), tag));
    std::fs::create_dir_all(&dir).unwrap();
    for (n, t) in &s.files {
        std::fs::write(dir.join(n), t).unwrap();
    }
    for b in ["data.bin", "test.sid"] {
        std::fs::copy(data().join(b), dir.join(b)).unwrap();
    }
    let mut c = match s.d {
        Dialect::Acme => {
            let mut c = Command::new("acme");
            c.args(["-f", "cbm", "-o", "out.prg"]);
            c
        }
        Dialect::Tass => {
            let mut c = Command::new("64tass");
            c.args(["-q", "-C", "-a", "-o", "out.prg"]);
            c
        }
        Dialect::Kick => {
            let mut c = Command::new("java");
            c.args(["-jar", &jar().unwrap(), "-o", "out.prg"]);
            c
        }
    };
    let o = c
        .arg(&s.main)
        .current_dir(&dir)
        .output()
        .expect("acme and 64tass must be installed");
    assert!(
        o.status.success(),
        "{}: {}\n{}",
        tag,
        String::from_utf8_lossy(&o.stderr),
        s.files[&s.main]
    );
    let b = std::fs::read(dir.join("out.prg")).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    b
}

fn jar() -> Option<String> {
    std::env::var("KICKASS_JAR").ok()
}

/// Memory picture: unused bytes at the edges do not count.
fn image(b: &[u8]) -> Vec<u8> {
    let at = b[0] as usize | (b[1] as usize) << 8;
    let mut m = vec![0; 0x20000];
    m[at..at + b.len() - 2].copy_from_slice(&b[2..]);
    m
}

#[test]
fn real_kick_assembler() {
    if jar().is_none() {
        eprintln!("KICKASS_JAR is not set: skipped");
        return;
    }
    for (d, f) in [
        (Dialect::Acme, "acme.asm"),
        (Dialect::Acme, "acme2.asm"),
        (Dialect::Acme, "acme3.asm"),
        (Dialect::Tass, "tass.asm"),
        (Dialect::Kick, "kick.asm"),
        (Dialect::Kick, "kick2.asm"),
    ] {
        let s = load(d, f);
        let want = image(&assemble(&s, &format!("real-{}", f)));
        for t in [Dialect::Acme, Dialect::Tass, Dialect::Kick] {
            if t != d {
                assert!(
                    image(&assemble(&to(&s, t), &format!("real-{}-{}", f, t.id()))) == want,
                    "{} -> {:?}",
                    f,
                    t
                );
            }
        }
    }
}

#[test]
fn acme_everywhere() {
    for (n, f) in ["acme.asm", "acme3.asm"].into_iter().enumerate() {
        let s = load(Dialect::Acme, f);
        let want = assemble(&s, &format!("a{n}"));
        let t = to(&s, Dialect::Tass);
        let k = to(&s, Dialect::Kick);
        assert_eq!(assemble(&t, &format!("a{n}-a-t")), want);
        assert_eq!(assemble(&to(&t, Dialect::Acme), &format!("a{n}-a-t-a")), want);
        assert_eq!(assemble(&to(&k, Dialect::Acme), &format!("a{n}-a-k-a")), want);
        assert_eq!(assemble(&to(&k, Dialect::Tass), &format!("a{n}-a-k-t")), want);
    }
}

#[test]
fn tass_everywhere() {
    let s = load(Dialect::Tass, "tass.asm");
    let want = assemble(&s, "t");
    let k = to(&s, Dialect::Kick);
    assert_eq!(assemble(&to(&s, Dialect::Acme), "t-a"), want);
    assert_eq!(assemble(&to(&k, Dialect::Acme), "t-k-a"), want);
    assert_eq!(assemble(&to(&k, Dialect::Tass), "t-k-t"), want);
}

#[test]
fn kick_to_both_gives_the_same_program() {
    let s = load(Dialect::Kick, "kick.asm");
    let a = assemble(&to(&s, Dialect::Acme), "k-a");
    let t = assemble(&to(&s, Dialect::Tass), "k-t");
    assert_eq!(a, t);
    assert!(a.len() > 2000);
}

#[test]
fn detects_the_dialect() {
    for (d, f) in [
        (Dialect::Acme, "acme.asm"),
        (Dialect::Tass, "tass.asm"),
        (Dialect::Kick, "kick.asm"),
        (Dialect::Kick, "k1_lib.asm"),
    ] {
        assert_eq!(
            detect(&std::fs::read_to_string(data().join(f)).unwrap()),
            Some(d),
            "{}",
            f
        );
    }
}

#[test]
fn result_names() {
    assert_eq!(
        out_name("src/game.a", Dialect::Acme, Dialect::Kick),
        "src/game_kick.asm"
    );
    assert_eq!(
        out_name("game_kick.asm", Dialect::Kick, Dialect::Acme),
        "game_acme.asm"
    );
}
