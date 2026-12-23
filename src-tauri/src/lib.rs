mod apps;
mod archive;
mod content;
mod dupes;
mod i18n;
mod smart;
mod fsops;
mod watchdog;
mod webwiki;
mod library;
mod maps;
mod tw;
mod media;
mod meta;
mod projects;
mod shield;
mod web;
mod sizes;
mod pdfrepair;
mod screen;
#[cfg(desktop)]
mod tray;

use fsops::{Entry, Mode, TransferResult};
use library::{LibraryInfo, Registry, Report};
use media::MediaInfo;
use meta::MetaPatch;
use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebouncedEvent, Debouncer};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// The folder currently shown in the UI is watched; changes are pushed as `fs-change` events.
#[derive(Default)]
struct Watcher(Mutex<Option<Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>>>);

/// Central metadata index (all projects + global store).
struct Index(Mutex<Registry>);

/// Projects: named collections of files and folders from anywhere.
struct Projs(Mutex<projects::Projects>);
struct Smart(smart::SmartFolders);

/// TiddlyWiki bags and recipes (serialised: one sync at a time).
struct Wikis(Mutex<tw::Store>);

type CmdResult<T> = Result<T, String>;

fn decorated(state: &State<'_, Index>, mut entries: Vec<Entry>) -> CmdResult<Vec<Entry>> {
    let reg = state.0.lock().map_err(err)?;
    for e in &mut entries {
        fsops::decorate(e, reg.get(Path::new(&e.path)));
    }
    Ok(entries)
}

/// Run a reconcile in the background and tell the UI if anything was repaired.
fn reconcile_async(app: AppHandle, paths: Option<Vec<PathBuf>>) {
    std::thread::spawn(move || {
        let state = app.state::<Index>();
        let report: Report = {
            let Ok(mut reg) = state.0.lock() else { return };
            match &paths {
                Some(p) => reg.reconcile_for(p),
                None => reg.reconcile_all(),
            }
        };
        if !report.is_empty() {
            let _ = app.emit("index-report", report);
        }
    });
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize)]
struct Place {
    name: String,
    path: String,
}

#[derive(Serialize)]
struct FolderMeta {
    tags: Vec<String>,
    color: Option<String>,
}

#[tauri::command]
fn home_dir() -> CmdResult<String> {
    dirs::home_dir().map(|p| p.to_string_lossy().to_string()).ok_or_else(|| tr!("Kein Home-Verzeichnis", "No home folder").into())
}

#[tauri::command]
fn places() -> Vec<Place> {
    fsops::places()
        .into_iter()
        .map(|(name, p)| Place { name, path: p.to_string_lossy().to_string() })
        .collect()
}

/// Remembered folder sizes now; unknown and old ones are counted in the background ("dir-sizes" event per counted folder).
#[tauri::command]
fn dir_sizes(app: AppHandle, state: State<'_, sizes::SizeIndex>, paths: Vec<String>) -> std::collections::HashMap<String, sizes::DirSize> {
    let (known, start) = state.request(&paths);
    if start {
        let idx = state.inner().clone();
        std::thread::spawn(move || idx.work(|p| {
            let _ = app.emit("dir-sizes", p.to_string());
        }));
    }
    known
}

#[tauri::command]
fn forget_dir_sizes(state: State<'_, sizes::SizeIndex>, dirs: Vec<String>) {
    state.sizes.lock().unwrap_or_else(|e| e.into_inner()).forget(&dirs);
}

#[tauri::command]
fn volumes() -> Vec<Place> {
    fsops::volumes()
        .into_iter()
        .map(|(name, p)| Place { name, path: p.to_string_lossy().to_string() })
        .collect()
}

#[derive(Serialize)]
struct Found {
    entries: Vec<Entry>,
    /// The search stopped early (too many hits or out of time).
    more: bool,
}

/// Files and folders whose name contains `text`, below each of `roots`.
#[tauri::command]
async fn find(state: State<'_, Index>, roots: Vec<String>, text: String, include_hidden: bool, limit: usize) -> CmdResult<Found> {
    let roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).filter(|p| archive::split(&p.to_string_lossy()).is_none()).collect();
    let (entries, more) = fsops::find(&roots, &text, include_hidden, limit, std::time::Duration::from_secs(4));
    Ok(Found { entries: decorated(&state, entries)?, more })
}

#[derive(Serialize)]
struct ContentHit {
    snippet: String,
    page: Option<u32>,
}

#[derive(Serialize)]
struct ContentFound {
    entries: Vec<Entry>,
    /// By path: where the words are.
    hits: std::collections::HashMap<String, ContentHit>,
    more: bool,
}

/// Documents below `roots` whose text holds all `words` (PDFs, Office files, text).
#[tauri::command]
async fn find_content(state: State<'_, Index>, roots: Vec<String>, words: Vec<String>, include_hidden: bool, limit: usize) -> CmdResult<ContentFound> {
    let roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).filter(|p| archive::split(&p.to_string_lossy()).is_none()).collect();
    let bases = roots.clone();
    let (found, more) =
        tauri::async_runtime::spawn_blocking(move || content::search(&roots, &words, include_hidden, limit, std::time::Duration::from_secs(20))).await.map_err(err)?;
    let mut entries = vec![];
    let mut hits = std::collections::HashMap::new();
    for h in found {
        if let Ok(mut e) = fsops::make_entry(&h.path) {
            let parent = h.path.parent().unwrap_or(Path::new(""));
            if let Some(base) = bases.iter().find(|b| parent.starts_with(b)) {
                e.rel_dir = Some(parent.strip_prefix(base).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/"));
            }
            hits.insert(e.path.clone(), ContentHit { snippet: h.snippet, page: h.page });
            entries.push(e);
        }
    }
    Ok(ContentFound { entries: decorated(&state, entries)?, hits, more })
}

// File-system commands run on the async pool so large folders don't block the UI thread.

#[tauri::command]
async fn list_dir(state: State<'_, Index>, path: String, include_hidden: bool) -> CmdResult<Vec<Entry>> {
    if let Some((archive, inner)) = archive::split(&path) {
        return archive::list(&archive, &inner).map_err(err);
    }
    // Folders tagged with brausa ≤ 0.2 still carry per-folder sidecars: fold them into the index.
    state.0.lock().map_err(err)?.migrate_dir(Path::new(&path)).map_err(err)?;
    decorated(&state, fsops::list_dir(Path::new(&path), include_hidden).map_err(err)?)
}

#[tauri::command]
async fn walk(
    state: State<'_, Index>,
    root: String,
    max_depth: usize,
    include_hidden: bool,
    limit: usize,
    exts: Option<Vec<String>>,
) -> CmdResult<Vec<Entry>> {
    if let Some((archive, inner)) = archive::split(&root) {
        return archive::walk(&archive, &inner, limit).map_err(err);
    }
    let entries = fsops::walk(Path::new(&root), max_depth, include_hidden, limit, exts.as_deref());
    {
        let mut reg = state.0.lock().map_err(err)?;
        let dirs: std::collections::BTreeSet<&Path> = entries.iter().filter_map(|e| Path::new(&e.path).parent()).collect();
        for d in dirs {
            reg.migrate_dir(d).map_err(err)?;
        }
    }
    decorated(&state, entries)
}

#[tauri::command]
async fn transfer(app: AppHandle, state: State<'_, Index>, projs: State<'_, Projs>, paths: Vec<String>, target_dir: String, mode: String) -> CmdResult<TransferResult> {
    let mode = match mode.as_str() {
        "move" => Mode::Move,
        "copy" => Mode::Copy,
        m => return Err(format!("Unbekannter Modus: {m}")),
    };
    // Into an archive means packing a copy; the originals stay where they are.
    if let Some((arch, dir)) = archive::split(&target_dir) {
        let sources = paths.iter().map(|p| real_path(&app, p)).collect::<CmdResult<Vec<_>>>()?;
        let added = archive::add(&arch, &dir, &sources, &|old| retire(&app, old)).map_err(err)?;
        return Ok(TransferResult { moved: paths.into_iter().zip(added).collect(), errors: vec![] });
    }
    // Out of an archive means unpacking: the archive itself stays unchanged.
    let (inside, paths): (Vec<String>, Vec<String>) = paths.into_iter().partition(|p| archive::split(p).is_some());
    let mut res = fsops::transfer(&paths, Path::new(&target_dir), mode);
    for p in inside {
        match archive::extract_to(&p, Path::new(&target_dir)) {
            Ok(to) => {
                res.moved.insert(p, to.to_string_lossy().to_string());
            }
            Err(e) => res.errors.push(fsops::TransferError { path: p, message: e.to_string() }),
        }
    }
    // Metadata follows the files inside the index (also across projects).
    let mut reg = state.0.lock().map_err(err)?;
    for (from, to) in &res.moved {
        let (from, to) = (Path::new(from), Path::new(to));
        let r = if mode == Mode::Move { reg.moved(from, to) } else { reg.copied(from, to) };
        r.map_err(err)?;
        if mode == Mode::Move {
            projs.0.lock().map_err(err)?.moved(from, to).map_err(err)?;
        }
    }
    Ok(res)
}

#[tauri::command]
async fn update_meta(state: State<'_, Index>, paths: Vec<String>, patch: MetaPatch) -> CmdResult<Vec<Entry>> {
    paths.iter().try_for_each(|p| read_only(p))?;
    let mut out = Vec::with_capacity(paths.len());
    {
        let mut reg = state.0.lock().map_err(err)?;
        for p in &paths {
            reg.patch(Path::new(p), &patch).map_err(err)?;
        }
    }
    for p in &paths {
        out.push(fsops::make_entry(Path::new(p)).map_err(err)?);
    }
    decorated(&state, out)
}

#[tauri::command]
async fn folder_meta(state: State<'_, Index>, path: String) -> CmdResult<FolderMeta> {
    let reg = state.0.lock().map_err(err)?;
    let r = reg.get(Path::new(&path));
    Ok(FolderMeta { tags: r.map(|r| r.tags.clone()).unwrap_or_default(), color: r.and_then(|r| r.color.clone()) })
}

#[tauri::command]
async fn libraries(state: State<'_, Index>) -> CmdResult<Vec<LibraryInfo>> {
    Ok(state.0.lock().map_err(err)?.infos())
}

/// Include a folder as a project (creates `<folder>/.brausa/`).
#[tauri::command]
async fn add_library(app: AppHandle, state: State<'_, Index>, root: String, name: Option<String>) -> CmdResult<LibraryInfo> {
    let info = state.0.lock().map_err(err)?.add(Path::new(&root), name.as_deref()).map_err(err)?;
    reconcile_async(app, Some(vec![PathBuf::from(root)]));
    Ok(info)
}

#[tauri::command]
async fn remove_library(state: State<'_, Index>, root: String) -> CmdResult<()> {
    state.0.lock().map_err(err)?.remove(Path::new(&root)).map_err(err)
}

/// Maps may only be stored inside a registered project.
fn project_root(state: &State<'_, Index>, projs: &State<'_, Projs>, root: &str) -> CmdResult<PathBuf> {
    let known = state.0.lock().map_err(err)?.infos().iter().any(|i| i.root.as_deref() == Some(root))
        || projs.0.lock().map_err(err)?.is_root(Path::new(root));
    if known {
        Ok(PathBuf::from(root))
    } else {
        Err(tr!(format!("„{root}“ ist kein Projekt"), format!("“{root}” is not a project")))
    }
}

#[tauri::command]
async fn list_maps(state: State<'_, Index>, projs: State<'_, Projs>, root: String) -> CmdResult<Vec<maps::MapInfo>> {
    Ok(maps::list(&project_root(&state, &projs, &root)?))
}

#[tauri::command]
async fn load_map(state: State<'_, Index>, projs: State<'_, Projs>, root: String, id: String) -> CmdResult<serde_json::Value> {
    maps::load(&project_root(&state, &projs, &root)?, &id).map_err(err)
}

/// Keep index records alive exactly as long as some map card or project points at them.
fn sync_refs(state: &State<'_, Index>, projs: &State<'_, Projs>) -> CmdResult<()> {
    let mut reg = state.0.lock().map_err(err)?;
    let ps = projs.0.lock().map_err(err)?;
    let mut roots: Vec<PathBuf> = reg.infos().into_iter().filter_map(|i| i.root.map(PathBuf::from)).collect();
    for r in ps.roots() {
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    let mut counts = maps::ref_counts(roots.iter().map(PathBuf::as_path));
    for id in ps.member_ids() {
        *counts.entry(id.clone()).or_insert(0) += 1;
    }
    reg.set_refs(&counts).map_err(err)
}

#[tauri::command]
async fn save_map(state: State<'_, Index>, projs: State<'_, Projs>, root: String, map: serde_json::Value) -> CmdResult<()> {
    maps::save(&project_root(&state, &projs, &root)?, &map).map_err(err)?;
    sync_refs(&state, &projs)
}

#[tauri::command]
async fn load_notes(state: State<'_, Index>, projs: State<'_, Projs>, root: String) -> CmdResult<serde_json::Value> {
    Ok(maps::load_notes(&project_root(&state, &projs, &root)?))
}

#[tauri::command]
async fn save_notes(state: State<'_, Index>, projs: State<'_, Projs>, root: String, notes: serde_json::Value) -> CmdResult<()> {
    maps::save_notes(&project_root(&state, &projs, &root)?, &notes).map_err(err)?;
    sync_refs(&state, &projs)
}

#[tauri::command]
async fn delete_map(state: State<'_, Index>, projs: State<'_, Projs>, root: String, id: String) -> CmdResult<()> {
    maps::delete(&project_root(&state, &projs, &root)?, &id).map_err(err)?;
    sync_refs(&state, &projs)
}

#[derive(Serialize)]
struct FileLink {
    path: String,
    id: String,
}

/// Stable ids for files placed on a map; they follow the file when it moves.
#[tauri::command]
async fn link_files(state: State<'_, Index>, paths: Vec<String>) -> CmdResult<Vec<FileLink>> {
    let mut reg = state.0.lock().map_err(err)?;
    paths.into_iter().map(|path| Ok(FileLink { id: reg.link(Path::new(&path)).map_err(err)?, path })).collect()
}

/// Current paths for file ids (null = missing).
#[tauri::command]
async fn locate_files(state: State<'_, Index>, ids: Vec<String>) -> CmdResult<std::collections::HashMap<String, Option<String>>> {
    let reg = state.0.lock().map_err(err)?;
    Ok(ids.into_iter().map(|id| {
        let p = reg.locate(&id).map(|p| p.to_string_lossy().to_string());
        (id, p)
    }).collect())
}

#[tauri::command]
async fn projects(projs: State<'_, Projs>) -> CmdResult<Vec<projects::ProjectInfo>> {
    Ok(projs.0.lock().map_err(err)?.infos())
}

#[tauri::command]
async fn create_project(projs: State<'_, Projs>, name: String) -> CmdResult<projects::Project> {
    projs.0.lock().map_err(err)?.create(&name).map_err(err)
}

#[tauri::command]
async fn update_project(projs: State<'_, Projs>, id: String, name: Option<String>, color: Option<Option<String>>) -> CmdResult<()> {
    projs.0.lock().map_err(err)?.update(&id, name.as_deref(), color).map_err(err)
}

#[tauri::command]
async fn delete_project(state: State<'_, Index>, projs: State<'_, Projs>, id: String) -> CmdResult<()> {
    projs.0.lock().map_err(err)?.delete(&id).map_err(err)?;
    sync_refs(&state, &projs)
}

/// Adds files (by stable index id, so they follow moves) and folders (live) to a project.
#[tauri::command]
async fn project_add(state: State<'_, Index>, projs: State<'_, Projs>, id: String, paths: Vec<String>) -> CmdResult<usize> {
    let (mut files, mut folders) = (vec![], vec![]);
    {
        let mut reg = state.0.lock().map_err(err)?;
        for p in &paths {
            if Path::new(p).is_dir() {
                folders.push(p.clone());
            } else {
                files.push(reg.link(Path::new(p)).map_err(err)?);
            }
        }
    }
    let n = projs.0.lock().map_err(err)?.add(&id, files, folders).map_err(err)?;
    sync_refs(&state, &projs)?;
    Ok(n)
}

/// Takes files and folders out of a project (the files themselves stay where they are).
#[tauri::command]
async fn project_remove(state: State<'_, Index>, projs: State<'_, Projs>, id: String, paths: Vec<String>) -> CmdResult<usize> {
    let file_ids: Vec<String> = {
        let reg = state.0.lock().map_err(err)?;
        paths.iter().filter_map(|p| reg.get(Path::new(p)).map(|r| r.id.clone())).collect()
    };
    let n = projs.0.lock().map_err(err)?.remove(&id, &file_ids, &paths).map_err(err)?;
    sync_refs(&state, &projs)?;
    Ok(n)
}

/// Everything in a project: its single files (where they are now) and the content of its folders.
#[tauri::command]
async fn project_entries(state: State<'_, Index>, projs: State<'_, Projs>, id: String) -> CmdResult<Vec<Entry>> {
    let p = projs.0.lock().map_err(err)?.get(&id).map_err(err)?.clone();
    let mut out: Vec<Entry> = vec![];
    {
        let reg = state.0.lock().map_err(err)?;
        for f in &p.files {
            if let Some(e) = reg.locate(f).and_then(|path| fsops::make_entry(&path).ok()) {
                out.push(e);
            }
        }
    }
    for d in &p.folders {
        out.extend(fsops::walk(Path::new(d), 12, false, 20_000, None));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|e| seen.insert(e.path.clone()));
    decorated(&state, out)
}

#[tauri::command]
async fn web_open(app: AppHandle, web: State<'_, web::Web>, tab: u32, url: String, bounds: web::Bounds, setup: web::Setup) -> CmdResult<()> {
    web.open(&app, tab, &url, bounds, setup)
}

/// Shows an awake tab of the web panel; false when it sleeps.
#[tauri::command]
async fn web_show(app: AppHandle, web: State<'_, web::Web>, tab: u32, bounds: web::Bounds) -> CmdResult<bool> {
    web.show(&app, tab, bounds)
}

/// Lets a tab of the web panel sleep (or closes it): its page leaves memory.
#[tauri::command]
async fn web_sleep(app: AppHandle, web: State<'_, web::Web>, tab: u32) -> CmdResult<()> {
    web.sleep(&app, tab)
}

/// The element picker in the page: a click hides an element on that site for good.
#[tauri::command]
async fn web_pick(app: AppHandle, hint: String) -> CmdResult<()> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<web::Web>().pick(&a, &hint)).await.map_err(err)?
}

/// Saves the pictures of the page shown in the web panel into `dir` (each only once).
#[tauri::command]
async fn web_collect_images(app: AppHandle, dir: String, min: u32, exts: Vec<String>) -> CmdResult<usize> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<web::Web>().collect_images(&a, Path::new(&dir), min, &exts)).await.map_err(err)?
}

/// A picture dragged out of the web panel: downloaded into `dir`, so it can be dropped like a file.
#[tauri::command]
async fn web_fetch_image(url: String, dir: String) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(20)).build();
        web::fetch_image(&agent, &url, Path::new(&dir), &[])
            .map(|p| p.to_string_lossy().to_string())
            .ok_or_else(|| tr!("Das Bild ließ sich nicht laden", "The picture could not be loaded").to_string())
    })
    .await
    .map_err(err)?
}

/// Find in the page of the web panel, with highlighting; returns hits and the current one.
#[tauri::command]
async fn web_find(app: AppHandle, query: String, dir: i32) -> CmdResult<serde_json::Value> {
    let a = app.clone();
    let raw = tauri::async_runtime::spawn_blocking(move || a.state::<web::Web>().find(&a, &query, dir)).await.map_err(err)??;
    serde_json::from_str(&raw).map_err(err)
}

/// The drag in the web panel was handled (dropped or cancelled).
#[tauri::command]
async fn web_drag_done(app: AppHandle) -> CmdResult<()> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<web::Web>().drag_done(&a)).await.map_err(err)?
}

/// Scroll position and marked text of the page in the web panel.
#[tauri::command]
async fn web_peek(app: AppHandle) -> CmdResult<serde_json::Value> {
    let a = app.clone();
    let raw = tauri::async_runtime::spawn_blocking(move || a.state::<web::Web>().peek(&a)).await.map_err(err)??;
    serde_json::from_str(&raw).map_err(err)
}

#[tauri::command]
async fn web_place(app: AppHandle, web: State<'_, web::Web>, bounds: web::Bounds, visible: bool) -> CmdResult<()> {
    web.place(&app, bounds, visible)
}

#[tauri::command]
async fn web_close(app: AppHandle, web: State<'_, web::Web>) -> CmdResult<()> {
    web.close(&app)
}

/// Back, forward, reload: run in the page itself.
#[tauri::command]
async fn web_go(app: AppHandle, web: State<'_, web::Web>, how: String) -> CmdResult<()> {
    let js = match how.as_str() {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        _ => return Err(format!("Unbekannt: {how}")),
    };
    web.eval(&app, js).map(|_| ())
}

/// Text marked in the page, with its address and title (for snippets on the map).
#[tauri::command]
async fn web_selection(app: AppHandle, web: State<'_, web::Web>) -> CmdResult<serde_json::Value> {
    let raw = web.eval(&app, "JSON.stringify({text: String(getSelection()), url: location.href, title: document.title})")?;
    let inner: String = serde_json::from_str(&raw).map_err(err)?;
    serde_json::from_str(&inner).map_err(err)
}

#[tauri::command]
async fn web_save_page(app: AppHandle, web: State<'_, web::Web>, dir: String) -> CmdResult<SavedPage> {
    web.save_page(&app, Path::new(&dir)).map(|(p, wiki)| SavedPage { path: p.to_string_lossy().to_string(), wiki })
}

#[derive(Serialize)]
struct SavedPage {
    path: String,
    /// A TiddlyWiki, saved as a complete wiki file.
    wiki: bool,
}

/// The system's dialog for choosing a folder (None: cancelled).
#[tauri::command]
async fn pick_folder(app: AppHandle, start: Option<String>) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let mut d = app.dialog().file();
    if let Some(s) = start.filter(|s| Path::new(s).is_dir()) {
        d = d.set_directory(s);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || d.blocking_pick_folder()).await.map_err(err)?;
    Ok(picked.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().to_string()))
}

/// Is the file a single-file TiddlyWiki (it then needs its scripts and may save itself)?
#[tauri::command]
async fn is_tiddlywiki(path: String) -> bool {
    let mut head = vec![0u8; 64 * 1024];
    let n = std::fs::File::open(&path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    let s = String::from_utf8_lossy(&head[..n]);
    s.contains("content=\"TiddlyWiki\"") || s.contains("tiddlywiki-tiddler-store")
}

/// Where downloads from the web panel go (null: the system's Downloads folder).
#[tauri::command]
async fn web_target(web: State<'_, web::Web>, dir: Option<String>) -> CmdResult<()> {
    *web.target.lock().map_err(err)? = dir.map(PathBuf::from);
    Ok(())
}

/// Serves a local folder as a website (only on this computer); returns its address.
#[tauri::command]
async fn web_serve(web: State<'_, web::Web>, root: String, scripts: bool) -> CmdResult<String> {
    web.serve(Path::new(&root), scripts)
}

/// The web panel's cookies for a wiki's web address: a login there (MultiWikiServer) reads and writes it.
fn web_cookie(a: &AppHandle, name: &str) -> CmdResult<Option<String>> {
    let url = a.state::<Wikis>().0.lock().map_err(err)?.web_url(name);
    Ok(url
        .and_then(|u| tauri::Url::parse(&u).ok())
        .and_then(|u| a.state::<web::Web>().first_space_view(a)?.cookies_for_url(u).ok())
        .map(|cs| cs.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "))
        .filter(|c| !c.is_empty()))
}

/// Is the wiki linked to a MultiWikiServer wiki (synced both ways through its API)?
#[tauri::command]
async fn tw_mws_linked(w: State<'_, Wikis>, name: String) -> CmdResult<bool> {
    Ok(w.0.lock().map_err(err)?.mws_linked(&name))
}

/// Sync a wiki with its MultiWikiServer wiki, both ways.
#[tauri::command]
async fn tw_mws_sync(app: AppHandle, name: String) -> CmdResult<tw::MwsReport> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cookie = web_cookie(&a, &name)?;
        a.state::<Wikis>().0.lock().map_err(err)?.mws_sync(&name, cookie.as_deref()).map_err(err)
    })
    .await
    .map_err(err)?
}

#[derive(Clone, Serialize)]
struct WikiSaved {
    path: String,
    /// The folder wiki the page belonged to.
    wiki: Option<String>,
    error: Option<String>,
}

/// The wiki as one HTML file to show in the web panel (see tw::Store::view).
#[tauri::command]
async fn tw_view(w: State<'_, Wikis>, name: String) -> CmdResult<String> {
    Ok(w.0.lock().map_err(err)?.view(&name).map_err(err)?.to_string_lossy().to_string())
}

#[tauri::command]
async fn tw_bags(w: State<'_, Wikis>) -> CmdResult<Vec<tw::BagInfo>> {
    Ok(w.0.lock().map_err(err)?.bags())
}

#[tauri::command]
async fn tw_put_bag(w: State<'_, Wikis>, bag: tw::BagInfo) -> CmdResult<()> {
    w.0.lock().map_err(err)?.put_bag(&bag).map_err(err)
}

#[tauri::command]
async fn tw_delete_bag(w: State<'_, Wikis>, name: String) -> CmdResult<()> {
    w.0.lock().map_err(err)?.delete_bag(&name).map_err(err)
}

#[tauri::command]
async fn tw_recipes(w: State<'_, Wikis>) -> CmdResult<Vec<tw::Recipe>> {
    Ok(w.0.lock().map_err(err)?.recipes())
}

#[tauri::command]
async fn tw_put_recipe(w: State<'_, Wikis>, recipe: tw::Recipe) -> CmdResult<tw::Recipe> {
    w.0.lock().map_err(err)?.put_recipe(recipe).map_err(err)
}

#[tauri::command]
async fn tw_delete_recipe(w: State<'_, Wikis>, name: String) -> CmdResult<()> {
    w.0.lock().map_err(err)?.delete_recipe(&name).map_err(err)
}

#[tauri::command]
async fn tw_overlays(w: State<'_, Wikis>) -> CmdResult<Vec<tw::Overlay>> {
    w.0.lock().map_err(err)?.overlays().map_err(err)
}

/// Compare a wiki with its web version (loaded into a temporary bag).
#[tauri::command]
async fn tw_web_fetch(app: AppHandle, name: String) -> CmdResult<tw::WebPreview> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cookie = web_cookie(&a, &name)?;
        a.state::<Wikis>().0.lock().map_err(err)?.web_fetch_as(&name, cookie.as_deref()).map_err(err)
    })
    .await
    .map_err(err)?
}

/// Take chosen tiddlers and plugins from the web version; the temporary bag goes.
#[tauri::command]
async fn tw_web_apply(app: AppHandle, name: String, titles: Vec<String>, plugins: Vec<String>) -> CmdResult<usize> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<Wikis>().0.lock().map_err(err)?.web_apply(&name, &titles, &plugins).map_err(err)).await.map_err(err)?
}

/// The start of a tiddler's text on the web and here (shown on demand in the comparison).
#[tauri::command]
async fn tw_web_texts(w: State<'_, Wikis>, name: String, title: String) -> CmdResult<tw::WebTexts> {
    w.0.lock().map_err(err)?.web_texts(&name, &title).map_err(err)
}

#[tauri::command]
async fn tw_web_discard(w: State<'_, Wikis>, name: String) -> CmdResult<()> {
    w.0.lock().map_err(err)?.web_discard(&name).map_err(err)
}

/// Upload the wiki as a new version of its web file (needs the stored password).
#[tauri::command]
async fn tw_web_upload(app: AppHandle, name: String) -> CmdResult<tw::WebUploadReport> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<Wikis>().0.lock().map_err(err)?.web_upload(&name).map_err(err)).await.map_err(err)?
}

/// Store or forget the upload password of a wiki (never sent back to the interface).
#[tauri::command]
async fn tw_web_password(w: State<'_, Wikis>, name: String, password: Option<String>) -> CmdResult<()> {
    w.0.lock().map_err(err)?.set_web_password(&name, password.as_deref()).map_err(err)
}

#[tauri::command]
async fn tw_web_has_password(w: State<'_, Wikis>, name: String) -> CmdResult<bool> {
    Ok(w.0.lock().map_err(err)?.has_web_password(&name))
}

/// Search titles and texts in all wiki bags.
/// A snippet, note or card dropped onto a wiki; returns the tiddler's title.
#[tauri::command]
async fn tw_add_tiddler(w: State<'_, Wikis>, name: String, fields: tw::Fields) -> CmdResult<String> {
    w.0.lock().map_err(err)?.add_to_wiki(&name, fields).map_err(err)
}

/// The tiddlers of a wiki with a tag (the to-do list), each with its bag.
#[tauri::command]
async fn tw_tagged(w: State<'_, Wikis>, name: String, tag: String) -> CmdResult<Vec<serde_json::Value>> {
    let list = w.0.lock().map_err(err)?.tagged(&name, &tag).map_err(err)?;
    Ok(list.into_iter().map(|(fields, bag)| serde_json::json!({ "fields": fields, "bag": bag })).collect())
}

#[tauri::command]
async fn tw_update_tiddler(w: State<'_, Wikis>, name: String, fields: tw::Fields) -> CmdResult<()> {
    w.0.lock().map_err(err)?.update_in_wiki(&name, fields).map_err(err)
}

#[tauri::command]
async fn tw_delete_tiddler(w: State<'_, Wikis>, name: String, title: String) -> CmdResult<bool> {
    w.0.lock().map_err(err)?.delete_from_wiki(&name, &title).map_err(err)
}

#[tauri::command]
async fn tw_search(w: State<'_, Wikis>, query: String) -> CmdResult<Vec<tw::Hit>> {
    Ok(w.0.lock().map_err(err)?.search(&query, 200))
}

/// A wiki's layers in load order with their tiddler titles.
#[tauri::command]
async fn tw_layers(w: State<'_, Wikis>, recipe: String) -> CmdResult<Vec<serde_json::Value>> {
    let layers = w.0.lock().map_err(err)?.layers(&recipe).map_err(err)?;
    Ok(layers.into_iter().map(|(bag, titles)| serde_json::json!({ "bag": bag, "titles": titles })).collect())
}

#[tauri::command]
async fn tw_resolve_overlay(w: State<'_, Wikis>, title: String, bag: String, how: tw::Resolve) -> CmdResult<()> {
    w.0.lock().map_err(err)?.resolve_overlay(&title, &bag, how).map_err(err)
}

/// Name and version of the plugins brausa puts into its wikis.
#[tauri::command]
fn tw_plugins() -> Vec<(String, String)> {
    tw::bundled_plugins()
}

/// Every plugin brausa has, and the plugins each wiki uses.
#[tauri::command]
async fn tw_plugin_overview(w: State<'_, Wikis>) -> CmdResult<tw::PluginOverview> {
    w.0.lock().map_err(err)?.plugin_overview().map_err(err)
}

/// Switch a plugin on or off for a wiki.
#[tauri::command]
async fn tw_set_wiki_plugin(w: State<'_, Wikis>, name: String, title: String, on: bool) -> CmdResult<Vec<String>> {
    w.0.lock().map_err(err)?.set_wiki_plugin(&name, &title, on).map_err(err)
}

/// Add a plugin from a JSON file (chosen in the system's dialog); returns its title, none when cancelled.
#[tauri::command]
async fn tw_add_plugin_file(app: AppHandle) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(p) = a.dialog().file().add_filter("TiddlyWiki-Plugin", &["json"]).blocking_pick_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
        a.state::<Wikis>().0.lock().map_err(err)?.add_plugin_file(&p).map(Some).map_err(err)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn tw_remove_own_plugin(w: State<'_, Wikis>, title: String) -> CmdResult<()> {
    w.0.lock().map_err(err)?.remove_own_plugin(&title).map_err(err)
}

/// Two-way sync of one wiki; maps changed from the wiki are refreshed in the index too.
#[tauri::command]
async fn tw_sync(state: State<'_, Index>, projs: State<'_, Projs>, w: State<'_, Wikis>, name: String) -> CmdResult<tw::SyncReport> {
    let rep = w.0.lock().map_err(err)?.sync(&name).map_err(err)?;
    if !rep.maps.is_empty() {
        sync_refs(&state, &projs)?;
    }
    Ok(rep)
}

#[tauri::command]
fn reconcile(app: AppHandle) {
    reconcile_async(app, None);
}

#[tauri::command]
async fn mkdir(parent: String, name: String) -> CmdResult<String> {
    if name.contains(['/', '\\']) || name.trim().is_empty() {
        return Err(tr!("Ungültiger Ordnername", "Invalid folder name").into());
    }
    let p = fsops::unique_dest(Path::new(&parent), name.trim());
    std::fs::create_dir(&p).map_err(err)?;
    Ok(p.to_string_lossy().to_string())
}

/// Files inside archives are unpacked here when they need to be real files.
fn archive_cache(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(app.path().app_cache_dir().map_err(err)?.join("archives"))
}

/// The real file for a path: itself, or for a file inside an archive its unpacked copy.
fn real_path(app: &AppHandle, path: &str) -> CmdResult<PathBuf> {
    if archive::split(path).is_some() {
        archive::materialize(path, &archive_cache(app)?).map_err(err)
    } else {
        Ok(PathBuf::from(path))
    }
}

fn read_only(path: &str) -> CmdResult<()> {
    if archive::split(path).is_some() {
        Err(tr!("Archive kann brausa nur lesen. Zum Ändern die Dateien herausziehen.", "brausa can only read archives here. Drag the files out to change them.").into())
    } else {
        Ok(())
    }
}

/// Before brausa changes an archive, a copy of the old version goes to the trash.
fn retire(app: &AppHandle, old: &Path) -> std::io::Result<()> {
    let dir = app.path().app_cache_dir().map_err(std::io::Error::other)?.join("retired").join(format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    std::fs::create_dir_all(&dir)?;
    let copy = dir.join(old.file_name().unwrap_or_default());
    std::fs::copy(old, &copy)?;
    let r = ::trash::delete(&copy).map_err(|e| std::io::Error::other(tr!(format!("Sicherung in den Papierkorb fehlgeschlagen: {e}"), format!("Could not move the backup to the trash: {e}"))));
    let _ = std::fs::remove_dir_all(&dir);
    r
}

/// Packs files and folders into a new ZIP next to the first one; returns its path.
#[tauri::command]
async fn compress(app: AppHandle, paths: Vec<String>) -> CmdResult<String> {
    let first = paths.first().ok_or_else(|| tr!("Nichts ausgewählt", "Nothing selected"))?;
    let dir = match archive::split(first) {
        Some((a, _)) => a.parent().map(Path::to_path_buf).ok_or_else(|| tr!("Kein Ordner", "No folder"))?,
        None => Path::new(first).parent().map(Path::to_path_buf).ok_or_else(|| tr!("Kein Ordner", "No folder"))?,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let sources = paths.iter().map(|p| real_path(&app, p)).collect::<CmdResult<Vec<_>>>()?;
        archive::compress(&sources, &dir).map_err(err)
    })
    .await
    .map_err(err)?
    .map(|p| p.to_string_lossy().to_string())
}

/// Saved smart folders (`null` before the first save).
#[tauri::command]
fn smart_folders(s: State<'_, Smart>) -> serde_json::Value {
    s.0.load()
}

#[tauri::command]
fn save_smart_folders(s: State<'_, Smart>, list: serde_json::Value) -> CmdResult<()> {
    s.0.save(&list).map_err(err)
}

/// Language of the core's messages ("de" or "en").
/// Entries for paths dropped onto brausa from another app.
#[tauri::command]
async fn entries(state: State<'_, Index>, paths: Vec<String>) -> CmdResult<Vec<Entry>> {
    decorated(&state, paths.iter().filter_map(|p| fsops::make_entry(Path::new(p)).ok()).collect())
}

/// Picture shown under the pointer while files are dragged out of brausa.
#[tauri::command]
fn drag_icon(app: AppHandle) -> CmdResult<String> {
    let p = app.path().app_cache_dir().map_err(err)?.join("drag.png");
    if !p.exists() {
        std::fs::create_dir_all(p.parent().unwrap()).map_err(err)?;
        std::fs::write(&p, include_bytes!("../icons/64x64.png")).map_err(err)?;
    }
    Ok(p.to_string_lossy().to_string())
}

/// Heartbeat of the interface, with the view it shows.
#[tauri::command]
fn alive(dog: State<'_, watchdog::Watchdog>, view: String) {
    dog.alive(view);
}

/// The view that hung last time (start in a plain view instead), once.
#[tauri::command]
fn stuck_view(dog: State<'_, watchdog::Watchdog>) -> Option<String> {
    dog.take_stuck()
}

#[tauri::command]
fn set_lang(lang: String) {
    i18n::set(&lang);
}

/// Groups of files with identical content among `paths` (files inside archives are skipped).
#[tauri::command]
async fn find_duplicates(paths: Vec<String>) -> CmdResult<Vec<Vec<String>>> {
    tauri::async_runtime::spawn_blocking(move || {
        let files: Vec<PathBuf> = paths.iter().filter(|p| archive::split(p).is_none()).map(PathBuf::from).collect();
        dupes::find(&files).into_iter().map(|g| g.into_iter().map(|p| p.to_string_lossy().to_string()).collect()).collect()
    })
    .await
    .map_err(err)
}

/// Names in an archive folder that dropping `names` there would replace.
#[tauri::command]
async fn archive_conflicts(dir: String, names: Vec<String>) -> CmdResult<Vec<String>> {
    let (a, inner) = archive::split(&dir).ok_or_else(|| tr!("Kein Archiv", "Not an archive"))?;
    archive::conflicts(&a, &inner, &names).map_err(err)
}

/// Unpacks a file from an archive (cached) and returns the real path, for the preview and reader.
#[tauri::command]
async fn archive_extract(app: AppHandle, path: String) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || real_path(&app, &path)).await.map_err(err)?.map(|p| p.to_string_lossy().to_string())
}

fn thumb_cache(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(app.path().app_cache_dir().map_err(err)?.join("thumbs"))
}

/// Path of a cached thumbnail; the UI turns it into an asset URL.
#[tauri::command]
async fn thumbnail(app: AppHandle, path: String, size: u32) -> CmdResult<String> {
    let cache = thumb_cache(&app)?;
    // Decoding is CPU-bound: keep it off the async workers.
    tauri::async_runtime::spawn_blocking(move || media::thumbnail(&real_path(&app, &path)?, size.clamp(64, 2048), &cache))
        .await
        .map_err(err)?
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn media_info(paths: Vec<String>) -> CmdResult<Vec<MediaInfo>> {
    tauri::async_runtime::spawn_blocking(move || paths.iter().map(|p| media::media_info(Path::new(p))).collect())
        .await
        .map_err(err)
}

#[tauri::command]
async fn rename(state: State<'_, Index>, projs: State<'_, Projs>, path: String, new_name: String) -> CmdResult<Entry> {
    read_only(&path)?;
    let dest = fsops::rename(Path::new(&path), &new_name)?;
    state.0.lock().map_err(err)?.moved(Path::new(&path), &dest).map_err(err)?;
    projs.0.lock().map_err(err)?.moved(Path::new(&path), &dest).map_err(err)?;
    let e = fsops::make_entry(&dest).map_err(err)?;
    Ok(decorated(&state, vec![e])?.remove(0))
}

#[tauri::command]
async fn trash(app: AppHandle, state: State<'_, Index>, paths: Vec<String>) -> CmdResult<TransferResult> {
    // Inside an archive: rewrite each archive once without those entries.
    let (inside, paths): (Vec<String>, Vec<String>) = paths.into_iter().partition(|p| archive::split(p).is_some());
    let mut by_archive: std::collections::BTreeMap<PathBuf, Vec<String>> = Default::default();
    for p in &inside {
        let (a, i) = archive::split(p).unwrap();
        by_archive.entry(a).or_default().push(i);
    }
    let mut res = fsops::trash(&paths);
    for (a, inners) in by_archive {
        let r = if inners.iter().any(String::is_empty) {
            Err(tr!("Das ganze Archiv bitte von außen löschen", "Delete the whole archive from outside it").to_string())
        } else {
            archive::remove(&a, &inners, &|old| retire(&app, old)).map_err(err)
        };
        for i in inners {
            let p = archive::join(&a, &i);
            match &r {
                Ok(()) => {
                    res.moved.insert(p, String::new());
                }
                Err(e) => res.errors.push(fsops::TransferError { path: p, message: e.clone() }),
            }
        }
    }
    let mut reg = state.0.lock().map_err(err)?;
    for p in res.moved.keys() {
        reg.trashed(Path::new(p)).map_err(err)?;
    }
    Ok(res)
}

/// Open with the operating system's default application.
#[tauri::command]
fn open_default(app: AppHandle, path: String) -> CmdResult<()> {
    let real = real_path(&app, &path)?;
    app.opener().open_path(real.to_string_lossy(), None::<&str>).map_err(err)
}

/// Installed programs (sidebar "Programme", "Öffnen mit …").
#[tauri::command]
async fn apps() -> CmdResult<Vec<apps::AppInfo>> {
    Ok(apps::list())
}

/// Files dropped on the Dock icon before the interface was ready.
static DOCK_DROPS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Files dropped on brausa's Dock icon that the interface has not taken yet (they go to the Ablage).
#[tauri::command]
fn dock_drops() -> Vec<String> {
    std::mem::take(&mut *DOCK_DROPS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Files are dragged out of brausa while it covers the screen (opened from the menu-bar icon):
/// it steps aside so they can be dropped where they belong.
#[tauri::command]
fn tray_drag_out(app: AppHandle) {
    #[cfg(desktop)]
    if tray::covering() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            let h = app.clone();
            let _ = app.run_on_main_thread(move || tray::hide(&h));
        });
    }
    #[cfg(not(desktop))]
    let _ = app;
}

/// End covering the screen (the cat at the top of the window): brausa steps aside.
#[tauri::command]
fn tray_hide(app: AppHandle) {
    #[cfg(desktop)]
    {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || tray::hide(&h));
    }
    #[cfg(not(desktop))]
    let _ = app;
}

/// A repaired copy of a PDF next to it.
#[tauri::command]
async fn pdf_repair(app: AppHandle, path: String) -> CmdResult<pdfrepair::Repaired> {
    let p = real_path(&app, &path)?;
    tauri::async_runtime::spawn_blocking(move || pdfrepair::repair(&p)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// The free height at the top of the screen (the notch) while brausa covers it, in CSS pixels.
#[tauri::command]
fn cover_inset(app: AppHandle) -> f64 {
    #[cfg(desktop)]
    return tray::top_inset(&app);
    #[cfg(not(desktop))]
    {
        let _ = app;
        0.0
    }
}

/// The program's own icon as an image file (made once, kept in the cache).
#[tauri::command]
async fn app_icon(app: AppHandle, program: String) -> Option<String> {
    let cache = app.path().app_cache_dir().ok()?.join("app-icons");
    tauri::async_runtime::spawn_blocking(move || apps::icon(Path::new(&program), &cache).map(|p| p.to_string_lossy().to_string())).await.ok().flatten()
}

/// The folders programs live in.
#[tauri::command]
fn app_folders() -> Vec<String> {
    apps::folders().into_iter().map(|p| p.to_string_lossy().to_string()).collect()
}

/// Start a program, optionally with files ("Öffnen mit …").
#[tauri::command]
fn launch_app(app: AppHandle, program: String, paths: Vec<String>) -> CmdResult<()> {
    let files = paths.iter().map(|p| real_path(&app, p).map(|r| r.to_string_lossy().to_string())).collect::<CmdResult<Vec<_>>>()?;
    apps::launch(&program, &files).map_err(err)
}

/// Show the item in Finder / Explorer / the desktop file manager.
#[tauri::command]
fn reveal(app: AppHandle, path: String) -> CmdResult<()> {
    app.opener().reveal_item_in_dir(path).map_err(err)
}

#[derive(Clone, Serialize)]
struct FsChange {
    paths: Vec<String>,
}

#[tauri::command]
async fn watch(app: AppHandle, state: State<'_, Watcher>, path: String, recursive: bool) -> CmdResult<()> {
    let mut guard = state.0.lock().map_err(err)?;
    *guard = None; // drop the previous watcher first
    let emitter = app.clone();
    let root = PathBuf::from(&path);
    let mut deb = new_debouncer(Duration::from_millis(300), move |res: Result<Vec<DebouncedEvent>, _>| {
        let Ok(events) = res else { return };
        let paths: Vec<String> = events
            .into_iter()
            // Our own sidecar writes would otherwise cause refresh loops; caches and
            // program folders change all the time and are not shown anyway.
            .filter(|e| !fsops::in_skipped(&root, &e.path))
            .map(|e| e.path.to_string_lossy().to_string())
            .collect();
        if !paths.is_empty() {
            // Files moved by other apps: let the index find them again.
            reconcile_async(emitter.clone(), Some(paths.iter().map(PathBuf::from).collect()));
            let _ = emitter.emit("fs-change", FsChange { paths });
        }
    })
    .map_err(err)?;
    if recursive && cfg!(target_os = "linux") {
        // inotify watches folder by folder: register only those Stream reads, not caches.
        for d in fsops::walk_dirs(Path::new(&path), 32, 4000) {
            let _ = deb.watcher().watch(&d, RecursiveMode::NonRecursive);
        }
    } else {
        let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
        deb.watcher().watch(Path::new(&path), mode).map_err(err)?;
    }
    *guard = Some(deb);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Watcher::default())
        .manage(web::Web::default())
        .setup(|app| {
            // The main window holds two webviews (brausa and the web panel), so it is
            // built here: a plain window plus brausa's webview filling it.
            let window = tauri::window::WindowBuilder::new(app, "main")
                .title("brausa")
                .inner_size(1360.0, 860.0)
                .min_inner_size(800.0, 500.0)
                // Shown once it stands on the screen with the mouse pointer (see screen.rs).
                .visible(false);
            #[cfg(target_os = "macos")]
            let window = window.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
            let window = window.build()?;
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
            window.add_child(
                tauri::webview::WebviewBuilder::new("main", tauri::WebviewUrl::App("index.html".into())).auto_resize(),
                tauri::LogicalPosition::new(0.0, 0.0),
                size,
            )?;
            #[cfg(target_os = "linux")]
            web::prepare_window(&window)?;
            screen::to_pointer_screen(&window);
            window.show()?;
            // The icon in the menu bar / tray: opens brausa over the screen and puts it away.
            #[cfg(desktop)]
            if let Err(e) = tray::setup(app) {
                eprintln!("brausa: no tray icon: {e}");
            }
            let dir = app.path().app_data_dir()?;
            let reg = Registry::open(&dir)?;
            // Folders that were projects before projects became free collections.
            let legacy = || reg.infos().into_iter().filter_map(|i| Some((i.name, i.root?))).collect();
            app.manage(Projs(Mutex::new(projects::Projects::open(&dir, legacy)?)));
            app.manage(Index(Mutex::new(reg)));
            app.manage(Wikis(Mutex::new(tw::Store::open(&dir)?)));
            // A wiki saved itself in the web panel: a folder wiki's view goes back into its folder.
            let (saved, wdir) = (app.handle().clone(), dir.clone());
            let _ = web::ON_SAVE.set(Box::new(move |file| {
                let name = tw::Store::open(&wdir).and_then(|s| s.saved_view(file));
                let _ = saved.emit("wiki-saved", WikiSaved { path: file.to_string_lossy().to_string(), wiki: name.as_ref().ok().cloned().flatten(), error: name.err().map(|e| e.to_string()) });
            }));
            app.manage(Smart(smart::SmartFolders::open(&dir)?));
            app.manage(sizes::SizeIndex::open(dir.join("dir-sizes.json")));
            app.manage(watchdog::Watchdog::new(&dir));
            watchdog::Watchdog::start(app.handle().clone());
            // Repair on start, then every 10 minutes (catches changes outside the watched folder).
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                reconcile_async(handle.clone(), None);
                std::thread::sleep(Duration::from_secs(600));
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            home_dir,
            dir_sizes,
            forget_dir_sizes,
            places,
            volumes,
            find,
            find_content,
            tw_view,
            is_tiddlywiki,
            pick_folder,
            list_dir,
            walk,
            transfer,
            update_meta,
            folder_meta,
            mkdir,
            thumbnail,
            media_info,
            rename,
            trash,
            watch,
            open_default,
            apps,
            app_folders,
            app_icon,
            dock_drops,
            tray_drag_out,
            tray_hide,
            cover_inset,
            pdf_repair,
            launch_app,
            reveal,
            libraries,
            add_library,
            remove_library,
            reconcile,
            list_maps,
            load_map,
            save_map,
            delete_map,
            load_notes,
            save_notes,
            link_files,
            locate_files,
            projects,
            create_project,
            update_project,
            delete_project,
            project_add,
            project_remove,
            project_entries,
            archive_extract,
            archive_conflicts,
            find_duplicates,
            set_lang,
            alive,
            stuck_view,
            entries,
            drag_icon,
            smart_folders,
            save_smart_folders,
            compress,
            web_open,
            web_show,
            web_sleep,
            web_pick,
            web_place,
            web_close,
            web_go,
            web_selection,
            web_collect_images,
            web_fetch_image,
            web_find,
            web_drag_done,
            web_peek,
            web_save_page,
            web_target,
            web_serve,
            tw_bags,
            tw_put_bag,
            tw_delete_bag,
            tw_recipes,
            tw_put_recipe,
            tw_delete_recipe,
            tw_sync,
            tw_overlays,
            tw_layers,
            tw_add_tiddler,
            tw_tagged,
            tw_update_tiddler,
            tw_delete_tiddler,
            tw_search,
            tw_web_fetch,
            tw_web_apply,
            tw_web_discard,
            tw_web_texts,
            tw_mws_linked,
            tw_plugin_overview,
            tw_set_wiki_plugin,
            tw_add_plugin_file,
            tw_remove_own_plugin,
            tw_mws_sync,
            tw_web_upload,
            tw_web_password,
            tw_web_has_password,
            tw_resolve_overlay,
            tw_plugins
        ])
        .build(tauri::generate_context!())
        .expect("error while running brausa")
        .run(|_app, _ev| {
            // A click on the Dock icon while brausa runs: brausa comes to the screen of that Dock.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _ev {
                if !tray::covering() {
                    if let Some(w) = _app.get_window("main") {
                        screen::to_pointer_screen(&w);
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            }
            // Files dropped on the Dock icon (or opened with brausa from Finder): into the Ablage.
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = _ev {
                let paths: Vec<String> = urls.iter().filter_map(|u| u.to_file_path().ok()).map(|p| p.to_string_lossy().to_string()).collect();
                if !paths.is_empty() {
                    DOCK_DROPS.lock().unwrap_or_else(|e| e.into_inner()).extend(paths.iter().cloned());
                    let _ = _app.emit("dock-drop", ());
                }
            }
        });
}
