//! conv <from> <to> <in> [outdir]   writes the result and prints messages
use asmconv_core::*;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (s, d) = (
        Dialect::from_id(&a[0]).unwrap(),
        Dialect::from_id(&a[1]).unwrap(),
    );
    let p = Path::new(&a[2]);
    let dir = p.parent().unwrap().to_path_buf();
    let text = parse::decode_text(&std::fs::read(p).unwrap());
    let load = |f: &str| std::fs::read(dir.join(f)).ok();
    let r = convert(
        &p.file_name().unwrap().to_string_lossy(),
        &text,
        s,
        d,
        &Options::default(),
        &load,
    );
    match a.get(3) {
        Some(o) => {
            for f in &r.files {
                let t = Path::new(o).join(&f.name);
                std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                std::fs::write(t, &f.text).unwrap();
            }
        }
        None => print!("{}", r.files[0].text),
    }
    for m in &r.messages {
        eprintln!(
            "{:?} {}:{} {}",
            m.level,
            r.files.get(m.file).map_or("?", |f| &f.source),
            m.line,
            m.de
        );
    }
}
