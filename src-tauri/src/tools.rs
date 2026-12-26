//! Runs the assemblers installed on this computer and compares the programs.

use asmconv_core::Dialect;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub acme: String,
    pub tass: String,
    pub java: String,
    pub kickass: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Run {
    pub ok: bool,
    /// the assembler is not set up
    pub missing: bool,
    pub size: usize,
    pub start: usize,
    pub log: String,
}

#[derive(Serialize)]
pub struct Verdict {
    pub source: Run,
    pub result: Run,
    pub equal: bool,
    /// same bytes, but one file has extra zero bytes at the end or start
    pub padding: bool,
    pub first_diff: Option<usize>,
    pub diffs: usize,
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn search_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    // programs started from the Finder do not see the PATH of the shell
    v.extend(
        [
            "/usr/local/bin",
            "/opt/homebrew/bin",
            "/home/linuxbrew/.linuxbrew/bin",
            "/opt/local/bin",
            "/usr/bin",
        ]
        .map(PathBuf::from),
    );
    if let Some(h) = home() {
        v.extend([h.join("bin"), h.join(".local/bin"), h.join(".linuxbrew/bin")]);
    }
    if cfg!(windows) {
        v.extend(["ucrt64", "clang64", "clangarm64", "mingw64"].map(|e| Path::new("C:\\msys64").join(e).join("bin")));
    }
    for k in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = std::env::var_os(k).map(PathBuf::from) {
            v.extend([p.join("acme"), p.join("64tass"), p.join("Java/latest/bin")]);
        }
    }
    v
}

fn find(name: &str) -> Option<String> {
    let file = if cfg!(windows) {
        format!("{}.exe", name)
    } else {
        name.to_string()
    };
    search_dirs()
        .into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
        .or_else(|| tool_dirs().iter().find_map(|d| find_below(d, &file, 3)))
        .map(|p| p.to_string_lossy().to_string())
}

/// Folders where someone unpacks a downloaded ACME or 64tass.
fn tool_dirs() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = home().into_iter().collect();
    if cfg!(windows) {
        roots.push(PathBuf::from("C:\\"));
        for k in ["ProgramFiles", "ProgramFiles(x86)"] {
            roots.extend(std::env::var_os(k).map(PathBuf::from));
        }
    }
    roots
        .iter()
        .flat_map(|r| ["acme", "64tass"].map(|n| r.join(n)))
        .filter(|d| d.is_dir())
        .collect()
}

/// The ZIP files bring folders of their own, so look a few levels down.
fn find_below(dir: &Path, file: &str, depth: usize) -> Option<PathBuf> {
    let p = dir.join(file);
    if p.is_file() && runs(&p) {
        return Some(p);
    }
    if depth == 0 {
        return None;
    }
    let mut sub: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    sub.sort();
    sub.iter().find_map(|d| find_below(d, file, depth - 1))
}

#[cfg(unix)]
fn runs(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn runs(_: &Path) -> bool {
    true
}

fn find_jar() -> Option<String> {
    let mut dirs = search_dirs();
    if let Some(h) = home() {
        for d in [
            "KickAssembler",
            "KickAss",
            "kickassembler",
            "Applications/KickAssembler",
            "Documents/KickAssembler",
            "Dokumente/KickAssembler",
        ] {
            dirs.push(h.join(d));
        }
    }
    dirs.extend(
        [
            "/usr/share/kickassembler",
            "/usr/local/share/kickassembler",
            "/opt/kickassembler",
            "/Applications/KickAssembler",
            "C:\\KickAssembler",
            "C:\\KickAss",
        ]
        .map(PathBuf::from),
    );
    dirs.into_iter()
        .flat_map(|d| ["KickAss.jar", "kickass.jar"].map(|n| d.join(n)))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

/// The ACME ("acme") or 64tass ("64tass") that comes with the app, next to it.
fn built_in(name: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let p = exe
        .parent()?
        .join(format!("asmconv-{name}{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then(|| p.to_string_lossy().to_string())
}

/// The included programs are saved as "nothing entered": the path of an
/// AppImage is another one at every start.
pub fn forget_built_in(t: &mut Tools) {
    for (p, n) in [(&mut t.acme, "acme"), (&mut t.tass, "64tass")] {
        if Some(&*p) == built_in(n).as_ref() {
            p.clear();
        }
    }
}

/// What the user has installed.
pub fn installed() -> Tools {
    Tools {
        acme: find("acme").unwrap_or_default(),
        tass: find("64tass").unwrap_or_default(),
        ..Default::default()
    }
}

/// Fill in what is empty or gone: the included programs, then installed ones.
pub fn detect(t: &mut Tools) {
    let gone = |p: &str| p.is_empty() || !Path::new(p).is_file();
    if gone(&t.acme) {
        t.acme = built_in("acme").or_else(|| find("acme")).unwrap_or_default();
    }
    if gone(&t.tass) {
        t.tass = built_in("64tass").or_else(|| find("64tass")).unwrap_or_default();
    }
    if gone(&t.java) {
        t.java = find("java").unwrap_or_default();
    }
    if gone(&t.kickass) {
        t.kickass = find_jar().unwrap_or_default();
    }
}

fn run(mut c: Command) -> (bool, String) {
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => return (false, e.to_string()),
    };
    // read in threads, so a long output cannot block the assembler
    let read = |r: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = vec![];
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).to_string()
        })
    };
    let o = read(child.stdout.take().map(|x| Box::new(x) as _));
    let e = read(child.stderr.take().map(|x| Box::new(x) as _));
    let t = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if t.elapsed() > Duration::from_secs(90) => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => break false,
        }
    };
    let log = format!(
        "{}{}",
        o.join().unwrap_or_default(),
        e.join().unwrap_or_default()
    );
    (ok, log)
}

/// Assemble `main` (inside `dir`); `inc` is the folder of the original source,
/// where binary files are found.
pub fn assemble(
    t: &Tools,
    d: Dialect,
    dir: &Path,
    main: &str,
    inc: Option<&Path>,
    tass_plain: bool,
    acme_lib: Option<&Path>,
) -> (Run, Vec<u8>) {
    let out = dir.join("asmconv-out.prg");
    let go = |case: bool| -> Option<Command> {
        let _ = std::fs::remove_file(&out);
        let c = match d {
            Dialect::Acme if !t.acme.is_empty() => {
                let mut c = Command::new(&t.acme);
                c.args(["-f", "cbm", "-o"]).arg(&out);
                // !source <cbm/...> of the included ACME
                if let (Some(l), None) = (acme_lib, std::env::var_os("ACME")) {
                    if Some(&t.acme) == built_in("acme").as_ref() {
                        c.env("ACME", l);
                    }
                }
                if let Some(i) = inc {
                    c.arg("-I").arg(i);
                }
                c.arg(main);
                c
            }
            Dialect::Tass if !t.tass.is_empty() => {
                let mut c = Command::new(&t.tass);
                c.arg("-q");
                if case {
                    c.arg("-C");
                }
                if !tass_plain {
                    c.arg("-a");
                }
                if let Some(i) = inc {
                    c.arg("-I").arg(i);
                }
                c.arg("-o").arg(&out).arg(main);
                c
            }
            Dialect::Kick if !t.java.is_empty() && !t.kickass.is_empty() => {
                let mut c = Command::new(&t.java);
                c.arg("-jar").arg(&t.kickass).arg(main).arg("-o").arg(&out);
                if let Some(i) = inc {
                    c.arg("-libdir").arg(i);
                }
                c
            }
            _ => return None,
        };
        let mut c = c;
        c.current_dir(dir);
        Some(c)
    };
    let Some(c) = go(true) else {
        return (
            Run {
                missing: true,
                ..Default::default()
            },
            vec![],
        );
    };
    let (mut ok, mut log) = run(c);
    if !ok && d == Dialect::Tass {
        // sources written without -C
        if let Some(c) = go(false) {
            let (o, l) = run(c);
            if o {
                (ok, log) = (o, l);
            }
        }
    }
    let bytes = std::fs::read(&out).unwrap_or_default();
    ok = ok && !bytes.is_empty();
    let start = if bytes.len() > 1 {
        bytes[0] as usize | (bytes[1] as usize) << 8
    } else {
        0
    };
    let mut log: String = log.trim().to_string();
    if log.len() > 6000 {
        let mut k = 6000;
        while !log.is_char_boundary(k) {
            k -= 1;
        }
        log.truncate(k);
        log.push_str("\n…");
    }
    (
        Run {
            ok,
            missing: false,
            size: bytes.len(),
            start,
            log,
        },
        bytes,
    )
}

/// Compare as memory pictures: unused bytes count as zero.
pub fn compare(source: Run, a: &[u8], result: Run, b: &[u8]) -> Verdict {
    let mut v = Verdict {
        equal: false,
        padding: false,
        first_diff: None,
        diffs: 0,
        source,
        result,
    };
    if !v.source.ok || !v.result.ok {
        return v;
    }
    let image = |p: &[u8], at: usize| {
        let mut m = vec![0u8; 0x20000];
        for (i, x) in p.iter().skip(2).enumerate() {
            if let Some(c) = m.get_mut(at + i) {
                *c = *x;
            }
        }
        m
    };
    let (x, y) = (image(a, v.source.start), image(b, v.result.start));
    v.first_diff = (0..x.len()).find(|&i| x[i] != y[i]);
    v.diffs = (0..x.len()).filter(|&i| x[i] != y[i]).count();
    v.equal = v.first_diff.is_none();
    v.padding = v.equal && a != b;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_unpacked_zip() {
        let d = std::env::temp_dir().join(format!("asmconv-{}", std::process::id()));
        let sub = d.join("acme0.97win/acme");
        std::fs::create_dir_all(&sub).unwrap();
        let f = sub.join("acme.exe");
        std::fs::write(&f, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(find_below(&d, "acme.exe", 3), None); // not a program
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(find_below(&d, "acme.exe", 3), Some(f));
        let _ = std::fs::remove_dir_all(&d);
    }
}
