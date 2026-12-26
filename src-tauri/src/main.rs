#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tools;

use asmconv_core::{self as core, Dialect, Level, Options};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tools::{Tools, Verdict};

/// Serialises access to the history files.
#[derive(Default)]
struct AppState {
    history: Mutex<()>,
}

#[derive(Serialize)]
struct Source {
    path: String,
    name: String,
    text: String,
    dialect: Option<&'static str>,
}

#[derive(Deserialize)]
struct Job {
    /// file name of the source, e.g. `game.asm`
    name: String,
    /// full path if it came from a file
    path: Option<String>,
    text: String,
    from: String,
    to: String,
    #[serde(default)]
    tass_plain: bool,
    header: bool,
    follow: bool,
    lang: String,
}

#[derive(Serialize)]
struct FileOut {
    source: String,
    name: String,
    text: String,
    map: Vec<usize>,
}

#[derive(Serialize)]
struct MsgOut {
    level: &'static str,
    file: usize,
    source: String,
    line: usize,
    de: String,
    en: String,
}

#[derive(Serialize)]
struct ResultOut {
    files: Vec<FileOut>,
    messages: Vec<MsgOut>,
    lines: usize,
    command: String,
    ms: u128,
}

fn dialects(j: &Job) -> Result<(Dialect, Dialect), String> {
    Ok((
        Dialect::from_id(&j.from).ok_or("?")?,
        Dialect::from_id(&j.to).ok_or("?")?,
    ))
}

fn folder(j: &Job) -> Option<PathBuf> {
    j.path
        .as_deref()
        .and_then(|p| Path::new(p).parent())
        .map(|p| p.to_path_buf())
}

fn translate(j: &Job, lib: Option<PathBuf>) -> Result<core::Converted, String> {
    let (src, dst) = dialects(j)?;
    let dir = folder(j);
    let opt = Options {
        tass_plain: j.tass_plain,
        header: j.header,
        follow: j.follow,
        german: j.lang != "en",
    };
    let (name, text) = (j.name.clone(), j.text.clone());
    // own thread with a large stack: sources may be nested deeply
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            // !source <cbm/...>: files of the ACME library
            let lib = lib.filter(|_| src == Dialect::Acme);
            let load = |f: &str| {
                [&dir, &lib]
                    .into_iter()
                    .flatten()
                    .find_map(|d| std::fs::read(d.join(f)).ok())
            };
            core::convert(&name, &text, src, dst, &opt, &load)
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Interner Fehler beim Übersetzen. Bitte die Quelle an IT-Dummkopfen melden. / Internal error while translating. Please report the source to IT-Dummkopfen.".to_string())
}

#[tauri::command]
async fn convert(app: tauri::AppHandle, job: Job) -> Result<ResultOut, String> {
    let t = std::time::Instant::now();
    let r = translate(&job, acme_lib(&app))?;
    let (_, dst) = dialects(&job)?;
    let names: Vec<String> = r.files.iter().map(|f| f.source.clone()).collect();
    let main = r.files.first().map(|f| f.name.clone()).unwrap_or_default();
    let stem = main
        .rsplit_once('.')
        .map_or(main.clone(), |x| x.0.to_string());
    Ok(ResultOut {
        messages: r
            .messages
            .into_iter()
            .map(|m| MsgOut {
                level: match m.level {
                    Level::Error => "error",
                    Level::Warn => "warn",
                    Level::Info => "info",
                },
                source: names.get(m.file).cloned().unwrap_or_default(),
                file: m.file,
                line: m.line,
                de: m.de,
                en: m.en,
            })
            .collect(),
        files: r
            .files
            .into_iter()
            .map(|f| FileOut {
                source: f.source,
                name: f.name,
                text: f.text,
                map: f.map,
            })
            .collect(),
        lines: r.lines,
        command: core::command(dst, &main, &format!("{}.prg", stem)),
        ms: t.elapsed().as_millis(),
    })
}

fn read_source(path: &str) -> Result<Source, String> {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size > 8 << 20 {
        return Err("Die Datei ist zu groß für einen Quelltext (über 8 MB). / The file is too large for a source (over 8 MB).".into());
    }
    let b = std::fs::read(path)
        .map_err(|e| format!("Datei kann nicht gelesen werden: {e} / Cannot read file: {e}"))?;
    if b.contains(&0) {
        return Err("Das ist keine Textdatei. / This is not a text file.".into());
    }
    let text = core::parse::decode_text(&b)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let name = Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(Source {
        path: path.into(),
        name,
        dialect: core::detect(&text).map(|d| d.id()),
        text,
    })
}

#[tauri::command]
async fn open_source(app: tauri::AppHandle) -> Result<Option<Source>, String> {
    let p = app
        .dialog()
        .file()
        .add_filter(
            "Assembler",
            &["asm", "a", "s", "inc", "src", "tas", "ka", "txt", "lib"],
        )
        .add_filter("*", &["*"])
        .blocking_pick_file();
    match p {
        Some(p) => {
            read_source(&p.into_path().map_err(|e| e.to_string())?.to_string_lossy()).map(Some)
        }
        None => Ok(None),
    }
}

#[tauri::command]
async fn load_source(path: String) -> Result<Source, String> {
    read_source(&path)
}

#[tauri::command]
fn detect(text: String) -> Option<&'static str> {
    core::detect(&text).map(|d| d.id())
}

#[derive(Serialize)]
struct Saved {
    paths: Vec<String>,
    /// included files that exist already and were not written
    exists: Vec<String>,
}

/// Ask for the main file; included files go next to it.
#[tauri::command]
async fn save_result(
    app: tauri::AppHandle,
    job: Job,
    target: Option<String>,
    overwrite: bool,
) -> Result<Option<Saved>, String> {
    let r = translate(&job, acme_lib(&app))?;
    let Some(main) = r.files.first() else {
        return Ok(None);
    };
    let path = match target {
        Some(t) => PathBuf::from(t),
        None => {
            let mut d = app
                .dialog()
                .file()
                .set_file_name(&main.name)
                .add_filter("Assembler", &["asm", "a", "s"]);
            if let Some(f) = folder(&job) {
                d = d.set_directory(f);
            }
            let Some(p) = d.blocking_save_file() else {
                return Ok(None);
            };
            let mut p = p.into_path().map_err(|e| e.to_string())?;
            if p.extension().is_none() {
                p.set_extension("asm");
            }
            p
        }
    };
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let others: Vec<(PathBuf, &str)> = r.files[1..]
        .iter()
        .map(|f| (dir.join(&f.name), f.text.as_str()))
        .collect();
    let exists: Vec<String> = others
        .iter()
        .filter(|(p, t)| std::fs::read(p).is_ok_and(|b| b != t.as_bytes()))
        .map(|(p, _)| p.to_string_lossy().to_string())
        .collect();
    if !exists.is_empty() && !overwrite {
        return Ok(Some(Saved {
            paths: vec![path.to_string_lossy().to_string()],
            exists,
        }));
    }
    let mut paths = vec![];
    for (p, t) in std::iter::once((path.clone(), main.text.as_str())).chain(others) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(&p, t).map_err(|e| {
            format!(
                "Speichern fehlgeschlagen: {e} ({0}) / Saving failed: {e} ({0})",
                p.display()
            )
        })?;
        paths.push(p.to_string_lossy().to_string());
    }
    Ok(Some(Saved {
        paths,
        exists: vec![],
    }))
}

/// Assemble original and translation and compare the bytes.
#[tauri::command]
async fn verify(app: tauri::AppHandle, job: Job) -> Result<Verdict, String> {
    let (src, dst) = dialects(&job)?;
    let r = translate(&job, acme_lib(&app))?;
    let t = load_settings(&app).tools;
    let inc = folder(&job);
    let lib = acme_lib(&app);
    let base = std::env::temp_dir().join(format!("c64-asm-conv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (a, b) = (base.join("source"), base.join("result"));
    let io = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(&a).map_err(io)?;
    std::fs::create_dir_all(&b).map_err(io)?;
    std::fs::write(a.join(&job.name), &job.text).map_err(io)?;
    for f in &r.files {
        // names with "../" stay inside the temporary folder
        let p = b.join(f.name.replace("../", ""));
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(io)?;
        }
        std::fs::write(p, &f.text).map_err(io)?;
    }
    let main = r.files.first().map(|f| f.name.clone()).unwrap_or_default();
    let (sa, ba) = tools::assemble(&t, src, &a, &job.name, inc.as_deref(), job.tass_plain, lib.as_deref());
    let (sb, bb) = tools::assemble(&t, dst, &b, &main, inc.as_deref(), false, lib.as_deref());
    let _ = std::fs::remove_dir_all(&base);
    Ok(tools::compare(sa, &ba, sb, &bb))
}

// ---- settings ------------------------------------------------------------

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    tools: Tools,
}

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let d = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

/// The ACME library: the one of the user, beside the program or in the resources.
fn acme_lib(app: &tauri::AppHandle) -> Option<PathBuf> {
    let own = std::env::var_os("ACME").map(PathBuf::from);
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("ACME_Lib")));
    let res = app.path().resource_dir().ok().map(|d| d.join("ACME_Lib"));
    [own, beside, res].into_iter().flatten().find(|d| d.is_dir())
}

#[tauri::command]
async fn installed_tools() -> Tools {
    tools::installed()
}

fn load_settings(app: &tauri::AppHandle) -> Settings {
    let mut s: Settings = data_dir(app)
        .ok()
        .and_then(|d| std::fs::read(d.join("settings.json")).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    tools::detect(&mut s.tools);
    s
}

#[tauri::command]
async fn get_tools(app: tauri::AppHandle) -> Tools {
    load_settings(&app).tools
}

#[tauri::command]
async fn set_tools(app: tauri::AppHandle, mut tools: Tools) -> Result<Tools, String> {
    tools::forget_built_in(&mut tools);
    let s = Settings { tools };
    let b = serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?;
    std::fs::write(data_dir(&app)?.join("settings.json"), b).map_err(|e| e.to_string())?;
    Ok(load_settings(&app).tools)
}

#[tauri::command]
async fn pick_tool(app: tauri::AppHandle, jar: bool) -> Result<Option<String>, String> {
    let mut d = app.dialog().file();
    if jar {
        d = d.add_filter("KickAss.jar", &["jar"]);
    }
    match d.blocking_pick_file() {
        Some(p) => Ok(Some(
            p.into_path()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string(),
        )),
        None => Ok(None),
    }
}

/// Open one of the known web pages in the browser.
#[tauri::command]
async fn open_page(app: tauri::AppHandle, page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "kickass" => "http://theweb.dk/KickAssembler/Main.html",
        "java" => "https://adoptium.net/",
        "brew" => "https://brew.sh/",
        "ports" => "https://www.macports.org/install.php",
        "msys" => "https://www.msys2.org/",
        "acme-src" => "https://sourceforge.net/projects/acme-crossass/",
        "tass-src" => "https://sourceforge.net/projects/tass64/",
        "acme-win" => "https://sourceforge.net/projects/acme-crossass/files/win32/",
        "acme-mac" => "https://sourceforge.net/projects/acme-crossass/files/macOS/",
        "tass-win" => "https://sourceforge.net/projects/tass64/files/binaries/",
        _ => return Err("?".into()),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ---- history -------------------------------------------------------------

const MAX_HISTORY: usize = 100;

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    id: String,
    /// milliseconds since 1970
    time: u64,
    name: String,
    path: Option<String>,
    from: String,
    to: String,
    lines: usize,
    errors: usize,
    warnings: usize,
    /// result of the byte comparison
    checked: Option<bool>,
}

fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 40 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

fn hist_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let d = data_dir(app)?.join("history");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn hist_index(d: &Path) -> Vec<Entry> {
    std::fs::read(d.join("index.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn hist_write(d: &Path, v: &[Entry]) -> Result<(), String> {
    let b = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    let tmp = d.join("index.tmp");
    std::fs::write(&tmp, b)
        .and_then(|_| std::fs::rename(&tmp, d.join("index.json")))
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn history_list(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<Entry>, String> {
    let _g = state.history.lock().unwrap_or_else(|e| e.into_inner());
    Ok(hist_index(&hist_dir(&app)?))
}

/// Add an entry or replace the one with the same id.
#[tauri::command]
async fn history_put(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    entry: Entry,
    text: String,
) -> Result<(), String> {
    if !good_id(&entry.id) {
        return Err("id".into());
    }
    let _g = state.history.lock().unwrap_or_else(|e| e.into_inner());
    let d = hist_dir(&app)?;
    let mut v = hist_index(&d);
    v.retain(|e| e.id != entry.id);
    std::fs::write(d.join(format!("{}.asm", entry.id)), text).map_err(|e| e.to_string())?;
    v.insert(0, entry);
    for old in v.drain(MAX_HISTORY.min(v.len())..) {
        if good_id(&old.id) {
            let _ = std::fs::remove_file(d.join(format!("{}.asm", old.id)));
        }
    }
    hist_write(&d, &v)
}

#[tauri::command]
async fn history_text(app: tauri::AppHandle, id: String) -> Result<String, String> {
    if !good_id(&id) {
        return Err("id".into());
    }
    std::fs::read_to_string(hist_dir(&app)?.join(format!("{}.asm", id))).map_err(|e| e.to_string())
}

/// Remove one entry, or all with an empty id.
#[tauri::command]
async fn history_remove(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Entry>, String> {
    let _g = state.history.lock().unwrap_or_else(|e| e.into_inner());
    let d = hist_dir(&app)?;
    let (gone, keep): (Vec<Entry>, Vec<Entry>) = hist_index(&d)
        .into_iter()
        .partition(|e| id.is_empty() || e.id == id);
    for e in gone {
        if good_id(&e.id) {
            let _ = std::fs::remove_file(d.join(format!("{}.asm", e.id)));
        }
    }
    hist_write(&d, &keep)?;
    Ok(keep)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            convert,
            open_source,
            load_source,
            detect,
            save_result,
            verify,
            get_tools,
            set_tools,
            pick_tool,
            open_page,
            installed_tools,
            history_list,
            history_put,
            history_text,
            history_remove
        ])
        .run(tauri::generate_context!())
        .expect("error while running C64-ASM-CONV");
}
