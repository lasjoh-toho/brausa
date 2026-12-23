//! TiddlyWiki connection: bags, recipes and two-way sync with wikis.
//!
//! The model follows TiddlyWiki's MultiWikiServer: a *bag* is a named set of
//! tiddlers, a *recipe* an ordered list of bags that make up one wiki (later
//! bags win). brausa stores real bags as folders of `.tid` files in its app
//! data; a project map can be used as a bag too (its cards become tiddlers).
//! A recipe is synced with a target wiki that TiddlyDesktop-RS (or any other
//! TiddlyWiki setup) opens: a wiki folder or a single-file wiki.
//!
//! See docs/PLAN-PROJEKTE.md, section 3, for the rules of the sync.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::maps;

pub type Fields = BTreeMap<String, String>;

const MAP_BAG: &str = "@map:";
/// The empty TiddlyWiki folder wikis are shown in (scripts/build-tw-empty.sh).
const EMPTY_WIKI: &str = include_str!("../resources/tw-empty.html");
/// Bags mirrored from a MultiWikiServer wiki: `mws-<its bag>`.
const MWS_BAG: &str = "mws-";
/// The brausa bag mirroring a MultiWikiServer bag (MWS names may hold `/`, e.g. `editions/docs`).
fn mws_bag(name: &str) -> String {
    let safe: String = name.chars().map(|c| if "/\\:|\0".contains(c) { '_' } else { c }).collect();
    let s = format!("{MWS_BAG}{}", safe.trim_start_matches(['.', '@']));
    s.chars().take(80).collect()
}

/// MultiWikiServer tells its client which bag each tiddler of the page comes from.
const MWS_BAG_INFO: &str = "$:/state/multiwikiclient/tiddlers/bag";
/// Where those views are kept, one folder per wiki.
const VIEWS: &str = "views";
/// Built-in, read-only bag with the plugins every brausa wiki needs.
pub const PLUGINS: &str = "@plugins";
/// Shared bag for what stays on this computer: links to local files (generated from
/// the maps' file cards) and notes tagged `lokal` or `privat`. Wikis include it
/// right below their own bag unless switched off (`Recipe::local`).
pub const LOCAL: &str = "lokal";
/// Tags that send a tiddler edited in a wiki to the bag `lokal`.
const LOCAL_TAGS: [&str; 2] = ["lokal", "privat"];
/// brausa's own layer in every wiki: which bag each tiddler comes from (also when it is
/// in several), the bags a tiddler can be saved to, and the edit-mode line showing both.
const INFO: &str = "@brausa";
/// The wiki's own setting of where it saves (control panel → Saving → brausa), see `Recipe::save_mode`.
const SAVE_MODE: &str = "$:/config/brausa/save-to";
/// Field set in the wiki's edit mode: the bag a changed tiddler goes to on the next sync.
const SAVE_TO: &str = "brausa-bag";
/// Marks tiddlers brausa generates in `lokal` for linked files.
const GENERATED: &str = "brausa-generated";

/// Plugin tiddlers bundled into brausa (rebuild with scripts/build-tw-plugins.sh).
const BUNDLED_PLUGINS: [&str; 7] = [
    include_str!("../resources/tw-plugins/markdown.json"),
    include_str!("../resources/tw-plugins/graph.json"),
    include_str!("../resources/tw-plugins/vis-network.json"),
    include_str!("../resources/tw-plugins/pinboard.json"),
    include_str!("../resources/tw-plugins/kanban.json"),
    // Renames follow into lists, story fields and Pinboard boards.
    include_str!("../resources/tw-plugins/relink.json"),
    // Saves single-file wikis on PHP hosting through store.php, in pieces (lasjoh-toho/store_TW).
    include_str!("../resources/tw-plugins/chunked-upload.json"),
];

fn plugin_tiddlers() -> Vec<Fields> {
    let mut out: Vec<Fields> =
        BUNDLED_PLUGINS.iter().filter_map(|s| serde_json::from_str::<Value>(s).ok()).filter_map(|v| fields_from_json(&v)).collect();
    // Map cards are written in Markdown by default.
    let mut cfg = Fields::new();
    cfg.insert("title".into(), "$:/config/markdown/renderWikiText".into());
    cfg.insert("text".into(), "true".into());
    out.push(cfg);
    out
}

/// Plugin name and version, for the UI.
pub fn bundled_plugins() -> Vec<(String, String)> {
    plugin_tiddlers()
        .into_iter()
        .filter(|f| f.contains_key("plugin-type"))
        .map(|f| (f.get("name").cloned().unwrap_or_else(|| f["title"].clone()), f.get("version").cloned().unwrap_or_default()))
        .collect()
}

fn err(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.into())
}

// ---------------------------------------------------------------- tiddler formats

/// Parse a `.tid` file: `field: value` lines, a blank line, then the text.
pub fn parse_tid(s: &str) -> Option<Fields> {
    let s = s.strip_prefix('\u{feff}').unwrap_or(s).replace("\r\n", "\n");
    let (head, text) = match s.find("\n\n") {
        Some(i) => (&s[..i], Some(&s[i + 2..])),
        None => (s.as_str(), None),
    };
    let mut f = Fields::new();
    for line in head.lines() {
        let (k, v) = line.split_once(':')?;
        f.insert(k.trim().to_string(), v.trim().to_string());
    }
    if let Some(t) = text {
        f.insert("text".into(), t.to_string());
    }
    f.contains_key("title").then_some(f)
}

/// `.tid` text, or None if a field other than `text` spans lines (then JSON is used).
pub fn to_tid(f: &Fields) -> Option<String> {
    let mut out = String::new();
    for (k, v) in f {
        if k == "text" {
            continue;
        }
        if v.contains('\n') || k.contains(':') || k.contains('\n') {
            return None;
        }
        out.push_str(&format!("{k}: {v}\n"));
    }
    out.push('\n');
    out.push_str(f.get("text").map(String::as_str).unwrap_or(""));
    Some(out)
}

fn fields_from_json(v: &Value) -> Option<Fields> {
    let obj = v.as_object()?;
    let f: Fields = obj
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())))
        .collect();
    f.contains_key("title").then_some(f)
}

/// A file name TiddlyWiki itself would accept for a title.
pub fn filename(title: &str) -> String {
    let t = title.replace("$:/", "$__");
    let mut s: String = t
        .chars()
        .map(|c| if "<>:\"/\\|?*^".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    if s.chars().count() > 160 {
        s = s.chars().take(160).collect();
    }
    if s.trim().is_empty() || s.starts_with('.') {
        s = format!("_{s}");
    }
    s
}

/// TiddlyWiki list syntax: `a [[b c]] d`.
pub fn stringify_list(items: &[String]) -> String {
    items.iter().map(|t| if t.contains(' ') { format!("[[{t}]]") } else { t.clone() }).collect::<Vec<_>>().join(" ")
}

pub fn parse_list(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s.trim();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("[[") {
            let end = r.find("]]").unwrap_or(r.len());
            out.push(r[..end].to_string());
            rest = r.get(end + 2..).unwrap_or("").trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            out.push(rest[..end].to_string());
            rest = rest[end..].trim_start();
        }
    }
    out
}

fn hash(f: &Fields) -> String {
    format!("{:016x}", xxhash_rust::xxh3::xxh3_64(serde_json::to_string(f).unwrap_or_default().as_bytes()))
}

/// State and temporary tiddlers of a running wiki, never synced.
fn ignored(f: &Fields) -> bool {
    let t = f.get("title").map(String::as_str).unwrap_or("");
    f.contains_key("plugin-type")
        || t == "$:/StoryList"
        || t == "$:/HistoryList"
        || t == "$:/Import"
        || t == "$:/isEncrypted"
        || t == "$:/core"
        || ["$:/state/", "$:/temp/", "$:/status/", "$:/themes/", "$:/languages/", "$:/plugins/", "$:/boot/", "$:/library/"]
            .iter()
            .any(|p| t.starts_with(p))
}

// ---------------------------------------------------------------- map → tiddlers

/// The tiddlers of a project map: one per card, one for the map, edge config for tw5-graph.
/// No `created`/`modified`: a map has no per-card dates, and the projection must
/// stay identical as long as the card does (that is how changes are detected).
pub fn map_tiddlers(map: &Value) -> Vec<Fields> {
    let map_id = map.get("id").and_then(Value::as_str).unwrap_or("");
    let map_title = map.get("title").and_then(Value::as_str).unwrap_or("Map").to_string();
    let empty = serde_json::Map::new();
    let cards = map.get("cards").and_then(Value::as_object).unwrap_or(&empty);
    let s = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();

    // Unique, readable titles; ids stay in `brausa-id`.
    let mut ids: Vec<&String> = cards.keys().collect();
    ids.sort();
    let mut title_of: HashMap<String, String> = HashMap::new();
    let mut used: BTreeSet<String> = BTreeSet::from([map_title.clone()]);
    for id in &ids {
        let c = &cards[*id];
        let base = match s(c, "title").trim() {
            "" if c.get("kind").and_then(Value::as_str) == Some("stack") => "Stapel".to_string(),
            "" => format!("Karte {}", id.trim_start_matches("c_")),
            t => t.to_string(),
        };
        let mut t = base.clone();
        let mut n = 2;
        while used.contains(&t) {
            t = format!("{base} ({n})");
            n += 1;
        }
        used.insert(t.clone());
        title_of.insert((*id).clone(), t);
    }

    let mut links: HashMap<String, Vec<String>> = HashMap::new();
    for l in map.get("links").and_then(Value::as_array).into_iter().flatten() {
        if let (Some(a), Some(b)) = (l.get("from").and_then(Value::as_str), l.get("to").and_then(Value::as_str)) {
            if let Some(t) = title_of.get(b) {
                links.entry(a.to_string()).or_default().push(t.clone());
            }
        }
    }

    let mut out = vec![];
    for id in &ids {
        let c = &cards[*id];
        let kind = s(c, "kind");
        let mut f = Fields::new();
        f.insert("title".into(), title_of[*id].clone());
        f.insert("brausa-id".into(), (*id).clone());
        f.insert("brausa-map".into(), map_id.into());
        let mut tags = vec!["brausa-karte".to_string()];
        match kind.as_str() {
            "snippet" => tags.push("brausa-snippet".into()),
            "stack" => tags.push("brausa-stapel".into()),
            _ => {}
        }
        f.insert("tags".into(), stringify_list(&tags));
        f.insert("type".into(), if kind == "snippet" { "text/plain" } else { "text/markdown" }.into());
        f.insert("text".into(), s(c, "text"));
        if let Some(p) = c.get("parent").and_then(Value::as_str).and_then(|p| title_of.get(p)) {
            f.insert("brausa-parent".into(), p.clone());
        }
        let kids: Vec<String> =
            c.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(|k| title_of.get(k.as_str()?).cloned()).collect();
        if !kids.is_empty() {
            f.insert("list".into(), stringify_list(&kids));
            // TiddlyVisuals' Pinboard dives from this card into its own board.
            f.insert("pinboard-dive".into(), format!("$:/graph/{map_title}/{}", title_of[*id]));
        }
        if let Some(l) = links.get(*id) {
            f.insert("brausa-links".into(), stringify_list(l));
        }
        for k in ["color", "status"] {
            if !s(c, k).is_empty() {
                f.insert(k.into(), s(c, k));
            }
        }
        // Kept in a wiki bag (Kanban lanes by bag); the edit mode's "save to" shows and changes it.
        if !s(c, "bag").is_empty() {
            f.insert(SAVE_TO.into(), s(c, "bag"));
        }
        if let Some(r) = c.get("refs").and_then(Value::as_array).and_then(|r| r.iter().find(|r| r.get("kind").and_then(Value::as_str) == Some("file"))) {
            if let Some(p) = r.get("path").and_then(Value::as_str) {
                f.insert("brausa-file".into(), p.into());
            }
            if let Some(n) = r.get("page").and_then(Value::as_u64) {
                f.insert("brausa-page".into(), n.to_string());
            }
        }
        out.push(f);
    }

    // The map as tw5-graph boards (bundled plugins): a Pinboard per level and a Kanban.
    let kids_of = |parent: Option<&str>| -> Vec<&str> {
        match parent {
            None => map.get("roots").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect(),
            Some(p) => cards.get(p).and_then(|c| c.get("children")).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect(),
        }
    };
    // Stories (presentation paths) in the Pinboard's format: card stops refer to tiddler titles.
    let story_title = |s: &Value| format!("{map_title} · {}", s.get("title").and_then(Value::as_str).unwrap_or("Story"));
    let stories: Vec<&Value> = map.get("stories").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
    let card_steps = |s: &Value, on: Option<&[&str]>| -> Vec<(String, u64)> {
        s.get("steps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|st| st.get("kind").and_then(Value::as_str) == Some("card"))
            .filter_map(|st| {
                let r = st.get("ref").and_then(Value::as_str)?;
                if on.is_some_and(|ids| !ids.contains(&r)) {
                    return None;
                }
                Some((title_of.get(r)?.clone(), st.get("level").and_then(Value::as_u64).unwrap_or(0)))
            })
            .collect()
    };
    let board = |title: String, filter: String, ids: &[&str]| -> Fields {
        let mut pos = serde_json::Map::new();
        let mut sizes = serde_json::Map::new();
        for id in ids {
            if let (Some(c), Some(t)) = (cards.get(*id), title_of.get(*id)) {
                let n = |k: &str| c.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                // Pinboard keeps card centres; brausa keeps top-left corners.
                pos.insert(t.clone(), Value::String(format!("{},{}", (n("x") + n("w") / 2.0).round(), (n("y") + n("h") / 2.0).round())));
                sizes.insert(t.clone(), serde_json::json!({"w": n("w").round(), "h": n("h").round()}));
            }
        }
        let mut g = Fields::new();
        g.insert("title".into(), title);
        g.insert("type".into(), "application/json".into());
        g.insert("template".into(), "$:/plugins/lasjoh-toho/pinboard/templates/pinboard".into());
        g.insert("filter".into(), filter);
        g.insert("brausa-map-id".into(), map_id.into());
        let mut pin = serde_json::json!({"version": 1, "cards": sizes});
        if !stories.is_empty() {
            let list: Vec<Value> = stories
                .iter()
                .map(|s| {
                    let steps: Vec<Value> = card_steps(s, Some(ids))
                        .into_iter()
                        .enumerate()
                        .map(|(i, (t, level))| serde_json::json!({"id": format!("s{i}"), "kind": "card", "ref": t, "level": level}))
                        .collect();
                    serde_json::json!({
                        "id": s.get("id").cloned().unwrap_or(Value::Null),
                        "title": s.get("title").cloned().unwrap_or(Value::Null),
                        "color": s.get("color").cloned().unwrap_or(Value::Null),
                        "tiddler": story_title(s),
                        "steps": steps
                    })
                })
                .collect();
            pin["stories"] = Value::Array(list);
            pin["story"] = map.get("story").cloned().unwrap_or(Value::Null);
        }
        g.insert("pinboard".into(), pin.to_string());
        g.insert("text".into(), serde_json::to_string_pretty(&pos).unwrap_or_default());
        g
    };
    out.push(board(format!("$:/graph/{map_title}"), format!("[field:brausa-map[{map_id}]!has[brausa-parent]]"), &kids_of(None)));
    for id in &ids {
        let kids = kids_of(Some(id.as_str()));
        if !kids.is_empty() {
            let t = &title_of[*id];
            out.push(board(format!("$:/graph/{map_title}/{t}"), format!("[field:brausa-map[{map_id}]field:brausa-parent[{t}]]"), &kids));
        }
    }
    // A story tiddler per story: its cards in order, with their outline levels.
    for s in &stories {
        let steps = card_steps(s, None);
        let mut st = Fields::new();
        st.insert("title".into(), story_title(s));
        st.insert("tags".into(), "brausa-story".into());
        st.insert("pinboard-board".into(), format!("$:/graph/{map_title}"));
        st.insert("story".into(), stringify_list(&steps.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>()));
        if steps.iter().any(|(_, l)| *l > 0) {
            st.insert("pinboard-levels".into(), steps.iter().map(|(_, l)| l.to_string()).collect::<Vec<_>>().join(" "));
        }
        st.insert("brausa-story-map".into(), map_id.into());
        st.insert("text".into(), String::new());
        out.push(st);
    }
    let statuses: Vec<String> = map
        .get("statuses")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_else(|| ["Offen", "In Arbeit", "Erledigt"].map(String::from).to_vec());
    let mut k = Fields::new();
    k.insert("title".into(), format!("$:/graph/{map_title} · Kanban"));
    k.insert("template".into(), "$:/plugins/lasjoh-toho/kanban/templates/kanban".into());
    k.insert("filter".into(), format!("[field:brausa-map[{map_id}]has[status]]"));
    k.insert("brausa-map-id".into(), map_id.into());
    k.insert("graph.graph".into(), serde_json::json!({"columns": stringify_list(&statuses), "fields": "title text"}).to_string());
    k.insert("text".into(), String::new());
    out.push(k);

    let mut e = Fields::new();
    e.insert("title".into(), "$:/config/flibbles/graph/edges/fields/brausa-links".into());
    e.insert("type".into(), "application/json".into());
    e.insert("text".into(), r#"{"label":"verweist auf"}"#.into());
    out.push(e);
    out
}

// ---------------------------------------------------------------- store: bags and recipes

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct BagInfo {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub readonly: bool,
    /// Not offered when a new wiki is put together.
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, skip_deserializing)]
    pub tiddlers: usize,
}

/// A tiddler found by the search across bags.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub bag: String,
    pub title: String,
    /// Text around the first match (empty when only the title matched).
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// "folder" (wiki folder with tiddlywiki.info) or "file" (single-file wiki).
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Bottom to top; the last bag receives new tiddlers. `@map:<root>|<id>` is a project map.
    pub bags: Vec<String>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<String>,
    /// Put brausa's bundled plugins (Markdown, tw5-graph with Pinboard and Kanban) into the wiki.
    #[serde(default = "yes")]
    pub plugins: bool,
    /// Include the bag `lokal` (file links, private notes) below the wiki's own bag.
    #[serde(default = "yes")]
    pub local: bool,
    /// Overlays the user decided to keep as this wiki's own variant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<String>,
    /// The same wiki as a single file on the web (compared and uploaded on request).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<WebLink>,
    /// The bags uploaded to the web; `None`: all but the maps (cards, snippets) and `lokal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_bags: Option<Vec<String>>,
    /// The plugins in this wiki, chosen in the plugin overview (bundled ones and those taken
    /// from web wikis). Unset: all bundled ones (if `plugins`) and, if the wiki has the bag
    /// `plugins`, those in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_set: Option<Vec<String>>,
    /// Where the wiki saves: "local" (here only), "both" (here and on to its web address), "url"
    /// (opened at its web address, it saves itself there). Unset: "both" for a wiki linked to a
    /// MultiWikiServer, else "local". Also chosen in the wiki's own control panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_mode: Option<String>,
}

impl Recipe {
    /// Does this layer go to the web wiki on upload?
    pub fn to_web(&self, bag: &str) -> bool {
        if bag == INFO {
            return false;
        }
        match &self.web_bags {
            Some(list) => bag == PLUGINS || list.iter().any(|b| b == bag),
            None => bag != LOCAL && !bag.starts_with(MAP_BAG),
        }
    }
}

/// Address of a wiki on the web; the password is kept apart (`web-secrets.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebLink {
    pub url: String,
    #[serde(default)]
    pub user: String,
}

/// A tiddler that is new or different on the web.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebChange {
    pub title: String,
    pub web_modified: Option<String>,
    pub local_modified: Option<String>,
    /// The web version is the newer one (or new): taken over unless unticked.
    pub newer: bool,
}

/// Start of a tiddler's text on the web and here (fetched only when shown).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebTexts {
    pub web_text: String,
    pub local_text: String,
}

/// A plugin of the web wiki that brausa does not bring.
#[derive(Debug, Clone, Serialize)]
pub struct WebPlugin {
    pub title: String,
    pub version: String,
    /// Already in the bag `plugins` (same version).
    pub have: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPreview {
    pub new: Vec<WebChange>,
    pub changed: Vec<WebChange>,
    pub plugins: Vec<WebPlugin>,
    pub has_password: bool,
}

/// The link of a wiki to a MultiWikiServer wiki: where its API is, the last change seen there,
/// and what each synced tiddler looked like then (to tell changes here from changes there).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MwsState {
    /// `…/recipe/<slug>`.
    pub api: String,
    /// `…/wiki/<slug>` (sent as referer, as the wiki page itself does).
    pub page: String,
    pub last_seq: String,
    /// Title → (bag here, hash at the last sync).
    pub synced: BTreeMap<String, (String, String)>,
    /// Changed on both sides, waiting for the server copy to be resolved.
    #[serde(default)]
    pub conflicts: BTreeSet<String>,
}

impl MwsState {
    /// Remember the tiddlers as they are in their bags now.
    fn record(&mut self, store: &Store, titles: &[(String, String)]) -> io::Result<()> {
        let mut by_bag: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
        for (t, b) in titles {
            by_bag.entry(b).or_default().push(t);
        }
        for (bag, ts) in by_bag {
            let have = store.bag_tiddlers(bag)?;
            for t in ts {
                if let Some((f, _)) = have.get(t) {
                    self.synced.insert(t.clone(), (bag.clone(), hash(f)));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MwsReport {
    pub pulled: Vec<String>,
    pub pushed: Vec<String>,
    pub deleted_here: Vec<String>,
    pub deleted_there: Vec<String>,
    pub conflicts: Vec<String>,
}

/// `…/wiki/<slug>` → `…/recipe/<slug>` (MultiWikiServer's default routes).
fn mws_api(page: &str) -> Option<String> {
    let (head, slug) = page.trim_end_matches('/').rsplit_once('/')?;
    Some(format!("{}/recipe/{slug}", head.rsplit_once('/')?.0))
}

/// The last change of the MultiWikiServer wiki the page was made at.
const MWS_LAST_SEQ: &str = "$:/state/multiwikiclient/recipe/last_revision_id";

/// A plugin brausa has, for the plugin overview.
#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    pub title: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// plugin, theme or language.
    pub kind: String,
    /// "bundled" (comes with brausa) or "own" (taken from a web wiki or added).
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginOverview {
    pub plugins: Vec<PluginInfo>,
    /// Wiki → the plugins it uses.
    pub wikis: BTreeMap<String, Vec<String>>,
}

/// Where store.php keeps a wiki: the upload settings TiddlyWiki stores in the wiki itself.
struct StoreTarget {
    url: String,
    /// base64 of `user:password`.
    auth: String,
    file: String,
    dir: String,
    backup_dir: String,
}

/// A `multipart/form-data` body: text fields, and optionally the file part `data`.
fn multipart(fields: &[(&str, String)], data: Option<&[u8]>) -> (String, Vec<u8>) {
    let boundary = format!("----brausa{:016x}", xxhash_rust::xxh3::xxh3_64(format!("{:?}", std::time::SystemTime::now()).as_bytes()));
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    if let Some(d) = data {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"data\"; filename=\"chunk.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
        body.extend_from_slice(d);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

/// One request to store.php's chunked upload; its JSON answer, or the error it gives.
fn store_php(t: &StoreTarget, action: &str, fields: &[(&str, String)], data: Option<&[u8]>) -> Result<Value, (u16, String)> {
    let (ctype, body) = multipart(fields, data);
    let url = format!("{}{}chunk={action}", t.url, if t.url.contains('?') { "&" } else { "?" });
    let res = ureq::post(&url).timeout(std::time::Duration::from_secs(120)).set("X-Store-Auth", &t.auth).set("Content-Type", &ctype).send_bytes(&body);
    let (status, text) = match res {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(s, r)) => (s, r.into_string().unwrap_or_default()),
        Err(e) => return Err((0, e.to_string())),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(v) if v.get("ok").and_then(Value::as_bool) == Some(true) => Ok(v),
        Ok(v) => Err((status, v.get("error").and_then(Value::as_str).unwrap_or("?").to_string())),
        Err(_) => Err((status, format!("{status} {}", text.chars().take(200).collect::<String>()))),
    }
}

fn store_php_error((status, msg): (u16, String)) -> io::Error {
    err(match status {
        404 => crate::tr!(format!("store.php nicht gefunden ({msg}) – stimmt die Upload-URL im Wiki? store.php 2.1 nötig"), format!("store.php not found ({msg}) – is the wiki's upload URL right? store.php 2.1 needed")),
        _ => crate::tr!(format!("Speichern über store.php fehlgeschlagen: {msg}"), format!("Saving through store.php failed: {msg}")),
    })
}

/// Send `data` through store.php's chunked upload the way the Chunked Upload plugin does:
/// gzip-compressed, in pieces of at most 1 MB (smaller ones if the host rejects a piece), checked
/// by SHA-256. `mode`: "full" (the whole wiki) or "merge" (changed tiddlers, store.php 2.2).
/// Returns the answer to `finish`.
fn store_php_send(t: &StoreTarget, data: &[u8], mode: &str) -> Result<Value, (u16, String)> {
    use sha2::Digest;
    let zip = || -> io::Result<Vec<u8>> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        io::Write::write_all(&mut gz, data)?;
        gz.finish()
    };
    let payload = zip().map_err(|e| (0, e.to_string()))?;
    let digest: String = sha2::Sha256::digest(&payload).iter().map(|b| format!("{b:02x}")).collect();
    let begin = store_php(
        t,
        "begin",
        &[
            ("file", t.file.clone()),
            ("dir", t.dir.clone()),
            ("backupDir", t.backup_dir.clone()),
            ("total", payload.len().to_string()),
            ("encoding", "gzip".into()),
            ("mode", mode.into()),
        ],
        None,
    )?;
    let id = begin.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let mut size = begin.get("chunkSize").and_then(Value::as_u64).unwrap_or(1 << 20).clamp(16 << 10, 1 << 20) as usize;
    let (mut offset, mut index) = (0usize, 0usize);
    while offset < payload.len() {
        let end = (offset + size).min(payload.len());
        match store_php(t, "part", &[("id", id.clone()), ("index", index.to_string())], Some(&payload[offset..end])) {
            Ok(_) => {
                offset = end;
                index += 1;
            }
            // Too large for the host: smaller pieces.
            Err((413, _)) if size > 16 << 10 => size /= 2,
            Err(e) => return Err(e),
        }
    }
    store_php(t, "finish", &[("id", id), ("sha256", digest)], None)
}

const STORE_OPEN: &str = "<script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">[";

/// A wiki file as TiddlyWiki writes it: head, one tiddler per line, rest (like store.php's
/// split_store). None for any other layout.
fn split_store(html: &str) -> Option<(&str, Vec<&str>, &str)> {
    let i = html.find(STORE_OPEN)?;
    if html[i + 1..].contains(STORE_OPEN) {
        return None;
    }
    let b = i + STORE_OPEN.len();
    let j = b + html[b..].find("]</script>")?;
    let body = &html[b..j];
    if body.len() < 2 || !body.starts_with('\n') || !body.ends_with('\n') {
        return None;
    }
    let lines: Vec<&str> = if body == "\n\n" { vec![] } else { body[1..body.len() - 1].split(",\n").collect() };
    Some((&html[..b], lines, &html[j..]))
}

/// store.php's checksum of a tiddler line: the first 16 hex digits of its SHA-256.
fn line_hash(line: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(line.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn line_title(line: &str) -> Option<String> {
    serde_json::from_str::<Value>(line).ok()?.get("title")?.as_str().map(str::to_string)
}

/// One tiddler line as brausa writes it (as `webwiki::with_tiddlers` does).
fn tiddler_line(f: &Fields) -> String {
    serde_json::to_string(f).unwrap_or_default().replace('<', "\\u003C")
}

/// What an upload did.
#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WebUploadReport {
    /// Tiddlers sent (all of them when the whole wiki went up).
    pub sent: usize,
    /// Only the changes went up; what others saved meanwhile stayed.
    pub merged: bool,
    /// Tiddlers others saved on the web in the meantime (now in the web copy, not yet here).
    pub pulled: Vec<String>,
    /// Changed on the web and here at the same time: the web keeps its version, ours lies next to it under this title.
    pub conflicts: Vec<String>,
}

/// Writable bag for plugins of one's own (from web wikis), right above `@plugins`.
pub const OWN_PLUGINS: &str = "plugins";

fn yes() -> bool {
    true
}

/// A tiddler of a shared bag (or map) that one or more wikis cover with their own version.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overlay {
    pub title: String,
    pub bag: String,
    pub base: Fields,
    pub variants: Vec<Variant>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    pub recipe: String,
    pub fields: Fields,
    /// Same as the base apart from dates: can be dropped without losing anything.
    pub identical: bool,
    pub kept: bool,
}

/// What to do with an overlay.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum Resolve {
    /// The wiki's version becomes the shared one; with `all`, other wikis' overlays go too.
    Promote { recipe: String, all: bool },
    /// Write merged text into the shared tiddler and drop all overlays of it.
    Merge { text: String },
    /// Drop the wiki's version; the wiki gets the shared one again.
    Discard { recipe: String },
    /// Keep (or stop keeping) the wiki's version as a deliberate variant.
    Keep { recipe: String, keep: bool },
}

/// What the last sync left behind: where each pushed tiddler came from, and the wiki as it was.
#[derive(Debug, Default, Serialize, Deserialize)]
struct SyncState {
    /// title → (bag, hash pushed)
    pushed: BTreeMap<String, (String, String)>,
    /// title → hash of every non-ignored tiddler in the wiki after the sync
    wiki: BTreeMap<String, String>,
    /// file mtime of a single-file wiki after the sync
    #[serde(default)]
    file_mtime: Option<u64>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub pulled: Vec<String>,
    pub conflicts: Vec<String>,
    pub deleted: Vec<String>,
    pub pushed: usize,
    /// (project root, map id) whose cards were changed from the wiki
    pub maps: Vec<(String, String)>,
    pub warnings: Vec<String>,
    /// Chosen anew in the wiki's control panel (where it saves).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_mode: Option<String>,
}

pub struct Store {
    dir: PathBuf,
}

fn valid_bag(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 80
        && !name.starts_with('@')
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':', '|', '\0'])
        && name != ".."
}

impl Store {
    pub fn open(app_dir: &Path) -> io::Result<Store> {
        let dir = app_dir.join("tw");
        fs::create_dir_all(dir.join("bags"))?;
        fs::create_dir_all(dir.join("state"))?;
        Ok(Store { dir })
    }

    fn bag_dir(&self, name: &str) -> io::Result<PathBuf> {
        if !valid_bag(name) {
            return Err(err(crate::tr!(format!("Ungültiger Bag-Name „{name}“"), format!("Invalid bag name “{name}”"))));
        }
        Ok(self.dir.join("bags").join(name))
    }

    pub fn bags(&self) -> Vec<BagInfo> {
        let mut out: Vec<BagInfo> = fs::read_dir(self.dir.join("bags"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let mut info: BagInfo =
                    fs::read(e.path().join("bag.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                info.name = name.clone();
                info.tiddlers = self.bag_tiddlers(&name).map(|t| t.len()).unwrap_or(0);
                info
            })
            .collect();
        out.sort_by_key(|b| b.name.to_lowercase());
        out
    }

    /// Tiddlers whose title, text or tags contain every word of `query` (case-insensitive), in all bags
    /// except the bundled plugins; at most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
        if words.is_empty() {
            return vec![];
        }
        let mut out = vec![];
        for b in self.bags().into_iter().filter(|b| !b.name.starts_with('@')) {
            for (title, (f, _)) in self.bag_tiddlers(&b.name).unwrap_or_default() {
                let text = f.get("text").map(String::as_str).unwrap_or("");
                let (lt, lx) = (title.to_lowercase(), text.to_lowercase());
                let tags = f.get("tags").map(|t| t.to_lowercase()).unwrap_or_default();
                if !words.iter().all(|w| lt.contains(w) || lx.contains(w) || tags.contains(w)) {
                    continue;
                }
                let snippet = lx
                    .find(&words[0])
                    .map(|i| {
                        let chars: Vec<char> = text.chars().collect();
                        let at = lx[..i].chars().count();
                        let from = at.saturating_sub(40);
                        let to = (at + 80).min(chars.len());
                        chars[from..to].iter().collect::<String>().replace('\n', " ")
                    })
                    .unwrap_or_default();
                out.push(Hit { bag: b.name.clone(), title, snippet });
                if out.len() >= limit {
                    return out;
                }
            }
        }
        out
    }

    pub fn put_bag(&self, info: &BagInfo) -> io::Result<()> {
        let d = self.bag_dir(&info.name)?;
        fs::create_dir_all(d.join("tiddlers"))?;
        fs::write(d.join("bag.json"), serde_json::to_vec_pretty(info)?)
    }

    pub fn delete_bag(&self, name: &str) -> io::Result<()> {
        if self.recipes().iter().any(|r| r.bags.iter().any(|b| b == name)) {
            return Err(err(crate::tr!(format!("Bag „{name}“ wird noch von einem Wiki benutzt"), format!("Bag “{name}” is still used by a wiki"))));
        }
        let d = self.bag_dir(name)?;
        if d.exists() {
            trash::delete(&d).map_err(|e| err(e.to_string()))?;
        }
        Ok(())
    }

    fn bag_readonly(&self, name: &str) -> bool {
        if name.starts_with('@') {
            return true;
        }
        self.bags().iter().find(|b| b.name == name).map(|b| b.readonly).unwrap_or(true)
    }

    /// title → (fields, file) of a real bag.
    pub fn bag_tiddlers(&self, name: &str) -> io::Result<BTreeMap<String, (Fields, PathBuf)>> {
        let d = self.bag_dir(name)?.join("tiddlers");
        Ok(read_tiddler_dir(&d))
    }

    pub fn put_tiddler(&self, bag: &str, f: &Fields) -> io::Result<()> {
        let title = f.get("title").ok_or_else(|| err("Tiddler ohne Titel"))?;
        let existing = self.bag_tiddlers(bag)?.remove(title).map(|(_, p)| p);
        let dir = self.bag_dir(bag)?.join("tiddlers");
        fs::create_dir_all(&dir)?;
        write_tiddler(&dir, existing, f)?;
        Ok(())
    }

    pub fn delete_tiddler(&self, bag: &str, title: &str) -> io::Result<()> {
        if let Some((_, p)) = self.bag_tiddlers(bag)?.remove(title) {
            fs::remove_file(p)?;
        }
        Ok(())
    }

    fn recipes_file(&self) -> PathBuf {
        self.dir.join("recipes.json")
    }

    pub fn recipes(&self) -> Vec<Recipe> {
        fs::read(self.recipes_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save_recipes(&self, list: &[Recipe]) -> io::Result<()> {
        let tmp = self.recipes_file().with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(list)?)?;
        fs::rename(tmp, self.recipes_file())
    }

    /// Create or replace a recipe. A new recipe gets its own writable top bag.
    pub fn put_recipe(&self, mut r: Recipe) -> io::Result<Recipe> {
        if !valid_bag(&r.name) {
            return Err(err(crate::tr!(format!("Ungültiger Name „{}“", r.name), format!("Invalid name “{}”", r.name))));
        }
        if r.target.kind != "folder" && r.target.kind != "file" {
            return Err(err("Ziel muss ein Wiki-Ordner oder eine Wiki-Datei sein"));
        }
        let own = format!("wiki-{}", r.name);
        if r.bags.last().map(|b| b.starts_with(MAP_BAG) || self.bag_readonly(b)).unwrap_or(true) && !r.bags.contains(&own) {
            r.bags.push(own.clone());
        }
        if r.local {
            self.ensure_local()?;
        }
        for b in &r.bags {
            if !b.starts_with(MAP_BAG) && !self.bag_dir(b)?.exists() {
                self.put_bag(&BagInfo { name: b.clone(), description: crate::tr!(format!("Eigener Bag von „{}“", r.name), format!("Own bag of “{}”", r.name)), ..Default::default() })?;
            }
        }
        let mut list = self.recipes();
        list.retain(|x| x.name != r.name);
        list.push(r.clone());
        list.sort_by_key(|x| x.name.to_lowercase());
        self.save_recipes(&list)?;
        Ok(r)
    }

    pub fn delete_recipe(&self, name: &str) -> io::Result<()> {
        let mut list = self.recipes();
        list.retain(|x| x.name != name);
        self.save_recipes(&list)?;
        let _ = fs::remove_file(self.state_file(name));
        Ok(())
    }

    fn state_file(&self, recipe: &str) -> PathBuf {
        self.dir.join("state").join(format!("{}.json", filename(recipe)))
    }

    // ------------------------------------------------------------ layers

    /// Tiddlers of one bag; map bags are generated from the map file.
    fn layer(&self, bag: &str) -> io::Result<BTreeMap<String, Fields>> {
        if bag == PLUGINS {
            return Ok(plugin_tiddlers().into_iter().map(|f| (f["title"].clone(), f)).collect());
        }
        if let Some(spec) = bag.strip_prefix(MAP_BAG) {
            let (root, id) = spec.split_once('|').ok_or_else(|| err(crate::tr!("Ungültiger Map-Bag", "Invalid map bag")))?;
            let m = maps::load(Path::new(root), id)?;
            return Ok(map_tiddlers(&m).into_iter().map(|f| (f["title"].clone(), f)).collect());
        }
        Ok(self.bag_tiddlers(bag)?.into_iter().map(|(t, (f, _))| (t, f)).collect())
    }

    /// The recipe's layers in load order (later ones win): the plugins, the recipe's
    /// bags, `lokal` right below the wiki's own bag, then the own bag.
    pub fn layer_names(r: &Recipe) -> Vec<String> {
        let mut out = vec![];
        if r.plugins {
            out.push(PLUGINS.to_string());
        }
        let (top, lower) = match r.bags.split_last() {
            Some((t, l)) => (Some(t), l),
            None => (None, &r.bags[..]),
        };
        // What came from the web version lies above `lokal`, below the wiki's own bag.
        let web = Self::web_bag(&r.name);
        let from_web = |b: &String| *b == web || b.starts_with(MWS_BAG);
        out.extend(lower.iter().filter(|b| !from_web(b)).cloned());
        if r.local && !r.bags.iter().any(|b| b == LOCAL) {
            out.push(LOCAL.to_string());
        }
        out.extend(lower.iter().filter(|b| from_web(b)).cloned());
        out.extend(top.cloned());
        out
    }

    /// The recipe's view: title → (fields, bag); later bags win. brausa's info layer
    /// (bag of each tiddler, bags to save to, edit-mode line) comes last.
    fn merged(&self, r: &Recipe) -> io::Result<BTreeMap<String, (Fields, String)>> {
        let mut out = BTreeMap::new();
        let mut bags_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut names = Self::layer_names(r);
        // A map that is gone adds nothing (`sync` warns about it).
        names.retain(|b| !self.missing_map(b));
        // Plugins chosen for this wiki: the bundled and the own ones at the bottom, only those.
        if r.plugin_set.is_some() {
            names.retain(|b| b != PLUGINS && b != OWN_PLUGINS);
            let own = self.bag_dir(OWN_PLUGINS)?.exists();
            names.splice(0..0, [PLUGINS.to_string()].into_iter().chain(own.then(|| OWN_PLUGINS.to_string())));
        }
        let mut layers: Vec<(String, BTreeMap<String, Fields>)> = names.iter().map(|b| Ok((b.clone(), self.layer(b)?))).collect::<io::Result<_>>()?;
        if let Some(set) = &r.plugin_set {
            for (_, l) in layers.iter_mut().filter(|(b, _)| b == PLUGINS || b == OWN_PLUGINS) {
                l.retain(|t, f| !f.contains_key("plugin-type") || set.contains(t));
            }
        }
        // Map cards kept in one of the wiki's bags appear in that bag's layer.
        let mut moved: Vec<(String, Fields)> = vec![];
        for (b, l) in layers.iter_mut().filter(|(b, _)| b.starts_with(MAP_BAG)) {
            let away: Vec<String> =
                l.iter().filter(|(_, f)| f.get(SAVE_TO).map(|x| x != b && !x.starts_with('@') && names.contains(x)).unwrap_or(false)).map(|(t, _)| t.clone()).collect();
            moved.extend(away.into_iter().filter_map(|t| l.remove(&t)).map(|f| (f[SAVE_TO].clone(), f)));
        }
        for (bag, f) in moved {
            if let Some((_, l)) = layers.iter_mut().find(|(b, _)| *b == bag) {
                l.entry(f["title"].clone()).or_insert(f);
            }
        }
        for (b, layer) in layers {
            let label = self.bag_label(&b);
            for (t, f) in layer {
                if b != PLUGINS {
                    bags_of.entry(t.clone()).or_default().push(label.clone());
                }
                out.insert(t, (f, b.clone()));
            }
        }
        let writable: Vec<String> = r.bags.iter().filter(|b| !self.bag_readonly(b)).cloned().chain(r.local.then(|| LOCAL.to_string())).collect();
        let mode = r.save_mode.clone().unwrap_or_else(|| if self.mws_linked(&r.name) { "both".into() } else { "local".into() });
        for f in info_tiddlers(&bags_of, &writable, r.bags.last().map(String::as_str).unwrap_or(""), &mode, r.web.is_some()) {
            out.insert(f["title"].clone(), (f, INFO.to_string()));
        }
        Ok(out)
    }

    /// A bag's name as the wiki shows it (a map bag by its map's title).
    fn bag_label(&self, bag: &str) -> String {
        if let Some(spec) = bag.strip_prefix(MAP_BAG) {
            if let Some((root, id)) = spec.split_once('|') {
                if let Ok(m) = maps::load(Path::new(root), id) {
                    return format!("Map {}", m.get("title").and_then(Value::as_str).unwrap_or(id));
                }
            }
        }
        bag.to_string()
    }

    /// Each layer of a wiki with its tiddler titles, bottom first (for the layer view).
    pub fn layers(&self, name: &str) -> io::Result<Vec<(String, Vec<String>)>> {
        let r = self.recipes().into_iter().find(|x| x.name == name).ok_or_else(|| err(crate::tr!(format!("Wiki „{name}“ gibt es nicht"), format!("There is no wiki “{name}”"))))?;
        Self::layer_names(&r).into_iter().map(|b| Ok((b.clone(), self.layer(&b).map(|l| l.into_keys().collect()).unwrap_or_default()))).collect()
    }

    // ------------------------------------------------------------ wikis on the web

    // ------------------------------------------------------------ the wiki in brausa's web panel

    /// The wiki as one HTML file for the web panel: a single-file wiki is that file; a folder
    /// wiki is put into the bundled empty TiddlyWiki (saving it goes back into the folder).
    pub fn view(&self, name: &str) -> io::Result<PathBuf> {
        let r = self.recipe(name)?;
        if r.target.kind == "file" {
            return Ok(PathBuf::from(&r.target.path));
        }
        let mut tiddlers: Vec<Fields> = read_wiki(&r.target)?.into_values().map(|(f, _)| f).collect();
        if !tiddlers.iter().any(|f| f["title"] == "$:/language") && !crate::i18n::en() {
            tiddlers.push([("title", "$:/language"), ("text", "$:/languages/de-DE")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        }
        let dir = self.dir.join(VIEWS).join(filename(name));
        fs::create_dir_all(&dir)?;
        let p = dir.join("index.html");
        fs::write(&p, with_store(EMPTY_WIKI, &tiddlers)?)?;
        // What the view shows, to tell the user's changes from changes made in the folder meanwhile.
        let shown: BTreeMap<&String, String> = tiddlers.iter().map(|f| (&f["title"], hash(f))).collect();
        fs::write(dir.join("shown.json"), serde_json::to_vec(&shown)?)?;
        Ok(p)
    }

    /// A wiki saved itself in the web panel. A folder wiki's view goes back into its folder:
    /// changed tiddlers are written, deleted ones removed. Returns the wiki's name.
    pub fn saved_view(&self, file: &Path) -> io::Result<Option<String>> {
        let views = self.dir.join(VIEWS);
        let (Ok(file), Ok(views)) = (file.canonicalize(), views.canonicalize()) else { return Ok(None) };
        let Some(folder) = file.parent().filter(|d| d.parent() == Some(views.as_path())).and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()) else {
            return Ok(None);
        };
        let Some(r) = self.recipes().into_iter().find(|r| filename(&r.name) == folder && r.target.kind == "folder") else { return Ok(None) };
        let html = fs::read_to_string(&file)?;
        let saved = tiddlers_in(&html)?;
        let shown_file = file.with_file_name("shown.json");
        let shown: BTreeMap<String, String> = fs::read(&shown_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let dir = Path::new(&r.target.path).join("tiddlers");
        fs::create_dir_all(&dir)?;
        let keep = |f: &Fields| !ignored(f) && !f.contains_key("draft.of");
        let before = read_tiddler_dir(&dir);
        // Written: what was changed or added in the view (untouched tiddlers keep the folder's version).
        for f in saved.values().filter(|f| keep(f)) {
            if shown.get(&f["title"]) == Some(&hash(f)) {
                continue;
            }
            let old = before.get(&f["title"]);
            if old.map(|(o, _)| o != f).unwrap_or(true) {
                write_tiddler(&dir, old.map(|(_, p)| p.clone()), f)?;
            }
        }
        // Deleted: what the view showed and no longer has, unless it changed in the folder since.
        for (title, (f, path)) in &before {
            if !saved.contains_key(title) && shown.get(title) == Some(&hash(f)) && keep(f) && !path.as_os_str().is_empty() {
                fs::remove_file(path)?;
            }
        }
        let now: BTreeMap<&String, String> = saved.iter().map(|(t, f)| (t, hash(f))).collect();
        fs::write(&shown_file, serde_json::to_vec(&now)?)?;
        Ok(Some(r.name))
    }

    fn recipe(&self, name: &str) -> io::Result<Recipe> {
        self.recipes().into_iter().find(|x| x.name == name).ok_or_else(|| err(crate::tr!(format!("Wiki „{name}“ gibt es nicht"), format!("There is no wiki “{name}”"))))
    }

    fn secrets_file(&self) -> PathBuf {
        self.dir.join("web-secrets.json")
    }

    fn secrets(&self) -> BTreeMap<String, String> {
        fs::read(self.secrets_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Store (or with `None` forget) the password for uploading a wiki to the web.
    pub fn set_web_password(&self, name: &str, password: Option<&str>) -> io::Result<()> {
        let mut s = self.secrets();
        match password.filter(|p| !p.is_empty()) {
            Some(p) => s.insert(name.to_string(), p.to_string()),
            None => s.remove(name),
        };
        let f = self.secrets_file();
        fs::write(&f, serde_json::to_vec(&s)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&f, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn has_web_password(&self, name: &str) -> bool {
        self.secrets().contains_key(name)
    }

    fn web_cache(&self, name: &str) -> PathBuf {
        self.dir.join("web").join(format!("{}.html", filename(name)))
    }

    fn tmp_bag(name: &str) -> String {
        format!("web-tmp-{name}")
    }

    /// `cookie`: the session of the web panel (a MultiWikiServer wiki needs one to be read).
    fn download_as(url: &str, cookie: Option<&str>) -> io::Result<String> {
        Self::download_auth(url, cookie, None)
    }

    /// `auth`: a Basic login (the wiki's stored password), e.g. for index.php's full version.
    /// Always fresh: hosts and proxies must not answer with a copy from before the last save.
    fn download_auth(url: &str, cookie: Option<&str>, auth: Option<&str>) -> io::Result<String> {
        let mut req = ureq::get(url).timeout(std::time::Duration::from_secs(60)).set("Cache-Control", "no-cache").set("Pragma", "no-cache");
        if let Some(c) = cookie {
            req = req.set("Cookie", c);
        }
        if let Some(a) = auth {
            req = req.set("Authorization", a);
        }
        let resp = req.call().map_err(|e| match e {
            ureq::Error::Status(401 | 403, _) => err(crate::tr!(
                "Das Web-Wiki verlangt eine Anmeldung: im Web-Fenster von brausa dort anmelden, dann erneut abgleichen",
                "The web wiki needs a login: log in there in brausa's web panel, then compare again"
            )),
            e => err(crate::tr!(format!("Web-Wiki nicht erreichbar: {e}"), format!("Web wiki not reachable: {e}"))),
        })?;
        let mut s = String::new();
        resp.into_reader().take(200 << 20).read_to_string(&mut s)?;
        Ok(s)
    }

    /// A web wiki's page and all its tiddlers. A MultiWikiServer page loads its plugins (and on some
    /// setups its tiddlers) from scripts before booting: those are fetched too and added to the
    /// page's store, so the page alone holds the whole wiki.
    /// index.php's read-only version (most texts left out, loaded on demand) leads to its full one.
    fn download_wiki(url: &str, cookie: Option<&str>, auth: Option<&str>) -> io::Result<(String, BTreeMap<String, Fields>)> {
        let mut html = Self::download_as(url, cookie)?;
        let mut web = crate::webwiki::tiddlers(&html);
        let mut base = tauri::Url::parse(url).map_err(|e| err(e.to_string()))?;
        if let Some(full) = crate::webwiki::lite_full(&web) {
            let u = base.join(&full).map_err(|e| err(e.to_string()))?;
            html = Self::download_auth(u.as_str(), cookie, auth).map_err(|e| {
                err(crate::tr!(
                    format!("Die Webadresse zeigt die Lese-Fassung (index.php); ihre volle Fassung war nicht ladbar: {e}"),
                    format!("The web address shows the reading version (index.php); its full version could not be loaded: {e}")
                ))
            })?;
            web = crate::webwiki::tiddlers(&html);
            base = u;
        }
        // Never a stand-in for a text the page would load later.
        web.retain(|_, f| !crate::webwiki::skinny(f));
        let mut extra: BTreeMap<String, Fields> = BTreeMap::new();
        let mut found = crate::webwiki::preloaded(&html, crate::webwiki::PRELOAD);
        for (src, func) in crate::webwiki::preload_scripts(&html) {
            let Ok(u) = base.join(&src) else { continue };
            match Self::download_as(u.as_str(), cookie) {
                Ok(js) => found.extend(crate::webwiki::preloaded(&js, &func)),
                Err(e) => return Err(err(crate::tr!(format!("Teil des Web-Wikis nicht ladbar ({u}): {e}"), format!("Part of the web wiki could not be loaded ({u}): {e}")))),
            }
        }
        // The page's own store wins (it boots after the preloaded tiddlers).
        for f in found {
            if !web.contains_key(&f["title"]) && !crate::webwiki::skinny(&f) {
                extra.insert(f["title"].clone(), f);
            }
        }
        if extra.is_empty() {
            return Ok((html, web));
        }
        let list: Vec<Fields> = extra.values().cloned().collect();
        let html = match with_store(&html, &list) {
            Ok(h) => h,
            // A page without a store of its own (everything preloaded): one at the end.
            Err(_) => format!("{html}\n<script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">{}</script>", serde_json::to_string(&list)?.replace('<', "\\u003C")),
        };
        web.extend(extra);
        Ok((html, web))
    }

    /// A MultiWikiServer wiki's bags, bottom first: from the server's recipe status, else in the
    /// order the page lists its tiddlers (MWS writes the top bag's first). Empty for other wikis.
    fn mws_bag_order(url: &str, web: &BTreeMap<String, Fields>, cookie: Option<&str>) -> Vec<String> {
        let Some(info) = web.get(MWS_BAG_INFO).and_then(|f| serde_json::from_str::<serde_json::Map<String, Value>>(f.get("text")?).ok()) else { return vec![] };
        // `…/wiki/<slug>` → `…/recipe/<slug>/status` (the default routes).
        let status = mws_api(url).map(|a| format!("{a}/status"));
        let from_status = status.and_then(|u| {
            let mut req = ureq::get(&u);
            if let Some(c) = cookie {
                req = req.set("Cookie", c);
            }
            let v: Value = req.set("Referer", url).set("X-Requested-With", "TiddlyWiki").timeout(std::time::Duration::from_secs(15)).call().ok()?.into_string().ok().and_then(|s| serde_json::from_str(&s).ok())?;
            let mut bags: Vec<(i64, String)> = v.get("bags")?.as_array()?.iter().filter_map(|b| Some((b.get("priority")?.as_i64()?, b.get("bag_name")?.as_str()?.to_string()))).collect();
            // Lowest priority number = top of the stack.
            bags.sort_by(|a, b| b.0.cmp(&a.0));
            Some(bags.into_iter().map(|(_, n)| n).collect::<Vec<_>>())
        });
        from_status.filter(|b| !b.is_empty()).unwrap_or_else(|| {
            let mut seen: Vec<String> = vec![];
            for b in info.values().filter_map(Value::as_str) {
                if !seen.iter().any(|s| s == b) {
                    seen.push(b.to_string());
                }
            }
            seen.reverse();
            seen
        })
    }

    /// The bag tiddlers taken over from the web version go into; it lies above `lokal`.
    pub fn web_bag(name: &str) -> String {
        format!("web-{name}")
    }

    /// The address of a wiki's web version.
    pub fn web_url(&self, name: &str) -> Option<String> {
        self.recipe(name).ok()?.web.map(|w| w.url)
    }

    /// Load the web version (kept as a file until the next comparison) and list what is new or
    /// different there; nothing is written into bags yet. `cookie`: the web panel's cookies for the
    /// wiki's address (its login session).
    pub fn web_fetch_as(&self, name: &str, cookie: Option<&str>) -> io::Result<WebPreview> {
        let r = self.recipe(name)?;
        let link = r.web.clone().ok_or_else(|| err(crate::tr!("Für dieses Wiki ist keine Webadresse eingetragen", "No web address is set for this wiki")))?;
        let auth = self.secrets().get(name).map(|p| crate::webwiki::basic_auth(&link.user, p));
        let (html, web) = Self::download_wiki(&link.url, cookie, auth.as_deref())?;
        if web.is_empty() {
            return Err(err(crate::tr!("Unter der Adresse liegt kein TiddlyWiki", "There is no TiddlyWiki at that address")));
        }
        let cache = self.web_cache(name);
        fs::create_dir_all(cache.parent().unwrap())?;
        fs::write(&cache, &html)?;
        fs::write(cache.with_extension("bags.json"), serde_json::to_vec(&Self::mws_bag_order(&link.url, &web, cookie))?)?;
        self.web_discard(name)?;
        let here = self.merged(&r)?;
        let bundled = self.layer(PLUGINS)?;
        let own_plugins = self.bag_tiddlers(OWN_PLUGINS).unwrap_or_default();
        let mut preview = WebPreview { new: vec![], changed: vec![], plugins: vec![], has_password: self.has_web_password(name) };
        for (title, f) in &web {
            if crate::webwiki::ephemeral(title) {
                continue;
            }
            if f.contains_key("plugin-type") {
                if bundled.contains_key(title) {
                    continue;
                }
                let version = f.get("version").cloned().unwrap_or_default();
                let have = own_plugins.get(title).is_some_and(|(o, _)| o.get("version") == f.get("version"));
                preview.plugins.push(WebPlugin { title: title.clone(), version, have });
                continue;
            }
            let change = |local: Option<&Fields>| {
                let (web_m, local_m) = (f.get("modified").cloned(), local.and_then(|l| l.get("modified").cloned()));
                // TiddlyWiki dates (YYYYMMDDhhmmssmmm) compare as text.
                let newer = local.is_none() || matches!((&web_m, &local_m), (Some(w), Some(l)) if w > l) || (web_m.is_some() && local_m.is_none());
                WebChange { title: title.clone(), web_modified: web_m, local_modified: local_m, newer }
            };
            match here.get(title) {
                None => preview.new.push(change(None)),
                Some((l, _)) if ["text", "tags", "type", "caption"].iter().any(|k| l.get(*k).map(String::as_str).unwrap_or("") != f.get(*k).map(String::as_str).unwrap_or("")) => {
                    preview.changed.push(change(Some(l)))
                }
                _ => {}
            }
        }
        // A MultiWikiServer wiki is linked from now on: what is here already in the same version
        // counts as synced (a wiki imported before brausa 0.21 included).
        if web.contains_key(MWS_BAG_INFO) && self.mws_state(name).is_none() {
            let mut st = MwsState {
                api: mws_api(&link.url).unwrap_or_default(),
                page: link.url.clone(),
                last_seq: web.get(MWS_LAST_SEQ).and_then(|f| f.get("text")).cloned().unwrap_or_default(),
                ..Default::default()
            };
            for (title, (f, bag)) in &here {
                if web.get(title).map(|w| strip_wiki_fields(w) == strip_wiki_fields(f)).unwrap_or(false) {
                    st.synced.insert(title.clone(), (bag.clone(), hash(f)));
                }
            }
            self.put_mws_state(name, &st)?;
        }
        Ok(preview)
    }

    /// The start of a tiddler's text on the web and here, for the comparison dialog.
    pub fn web_texts(&self, name: &str, title: &str) -> io::Result<WebTexts> {
        let short = |f: Option<&Fields>| f.and_then(|f| f.get("text")).map(|s| s.chars().take(2000).collect::<String>()).unwrap_or_default();
        let web = crate::webwiki::tiddlers(&fs::read_to_string(self.web_cache(name))?);
        let here = self.merged(&self.recipe(name)?)?;
        Ok(WebTexts { web_text: short(web.get(title)), local_text: short(here.get(title).map(|(f, _)| f)) })
    }

    /// Take the chosen tiddlers into the wiki's web bag (above `lokal`; an older copy in the
    /// wiki's own bag goes, so the web version shows) and the chosen plugins into `plugins`.
    /// Returns how many tiddlers came over.
    pub fn web_apply(&self, name: &str, titles: &[String], plugins: &[String]) -> io::Result<usize> {
        let mut r = self.recipe(name)?;
        let web = crate::webwiki::tiddlers(&fs::read_to_string(self.web_cache(name)).map_err(|_| err(crate::tr!("Erst mit dem Web vergleichen", "Compare with the web first")))?);
        let own = r.bags.last().cloned().ok_or_else(|| err("Wiki ohne Bag"))?;
        let mut n = 0;
        let chosen: Vec<&Fields> = titles.iter().filter_map(|t| web.get(t)).filter(|f| !f.contains_key("plugin-type")).collect();
        // A MultiWikiServer wiki: each tiddler into (a mirror of) its bag there, in the server's order.
        let bag_of: BTreeMap<String, String> = web
            .get(MWS_BAG_INFO)
            .and_then(|f| serde_json::from_str::<serde_json::Map<String, Value>>(f.get("text")?).ok())
            .map(|m| m.into_iter().filter_map(|(t, b)| Some((t, mws_bag(b.as_str()?)))).collect())
            .unwrap_or_default();
        let order: Vec<String> = fs::read(self.web_cache(name).with_extension("bags.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|b| mws_bag(&b))
            .collect();
        let mut by_bag: BTreeMap<String, Vec<&Fields>> = BTreeMap::new();
        for f in chosen {
            by_bag.entry(bag_of.get(&f["title"]).cloned().unwrap_or_else(|| Self::web_bag(name))).or_default().push(f);
        }
        // New bags sit right below the wiki's own bag, bottom first as on the server.
        let mut bags: Vec<&String> = by_bag.keys().collect();
        bags.sort_by_key(|b| order.iter().position(|o| o == *b).unwrap_or(usize::MAX));
        let older = self.bag_tiddlers(&own)?;
        let mut synced: Vec<(String, String)> = vec![];
        for bag in bags {
            self.ensure_web_bag(&mut r, bag, name)?;
            // Each bag read once: thousands of tiddlers must not mean thousands of folder scans.
            let have = self.bag_tiddlers(bag)?;
            let dir = self.bag_dir(bag)?.join("tiddlers");
            fs::create_dir_all(&dir)?;
            for f in &by_bag[bag] {
                let title = &f["title"];
                write_tiddler(&dir, have.get(title).map(|(_, p)| p.clone()), f)?;
                if let Some((_, p)) = older.get(title).filter(|(_, p)| !p.as_os_str().is_empty()) {
                    fs::remove_file(p)?;
                }
                n += 1;
                synced.push((title.clone(), bag.clone()));
            }
        }
        // A MultiWikiServer wiki stays linked: later syncs go through its API (see mws_sync).
        if !bag_of.is_empty() {
            let link = r.web.clone().ok_or_else(|| err("Wiki ohne Webadresse"))?;
            let mut st = self.mws_state(name).unwrap_or_else(|| MwsState {
                api: mws_api(&link.url).unwrap_or_default(),
                page: link.url.clone(),
                last_seq: web.get(MWS_LAST_SEQ).and_then(|f| f.get("text")).cloned().unwrap_or_default(),
                ..Default::default()
            });
            st.record(self, &synced)?;
            self.put_mws_state(name, &st)?;
        }
        if !plugins.is_empty() {
            if !self.bag_dir(OWN_PLUGINS)?.exists() {
                self.put_bag(&BagInfo { name: OWN_PLUGINS.into(), description: crate::tr!("Eigene Plugins (aus Web-Wikis), über den mitgelieferten", "Own plugins (from web wikis), above the bundled ones").into(), ..Default::default() })?;
            }
            for t in plugins {
                if let Some(f) = web.get(t) {
                    self.put_tiddler(OWN_PLUGINS, f)?;
                }
            }
        }
        // Every plugin and theme the web wiki uses that brausa has (bundled, just taken, or taken
        // from another wiki before) is switched on for this wiki. Without this a plugin already
        // in brausa never reached a second wiki, and one taken into a wiki with its own plugin
        // list stayed off: the wiki then lacked its look.
        let used: Vec<String> = web.iter().filter(|(t, f)| f.contains_key("plugin-type") && !crate::webwiki::ephemeral(t)).map(|(t, _)| t.clone()).collect();
        if !used.is_empty() {
            let all = self.plugin_overview()?.plugins;
            let mut set = self.wiki_plugins(&r, &all);
            let before = set.clone();
            for t in used.into_iter().filter(|t| all.iter().any(|p| &p.title == t)) {
                if !set.contains(&t) {
                    set.push(t);
                }
            }
            let own_missing = self.bag_dir(OWN_PLUGINS)?.exists() && !r.bags.iter().any(|b| b == OWN_PLUGINS) && set.iter().any(|t| all.iter().any(|p| &p.title == t && p.source == "own"));
            if set != before || own_missing {
                if own_missing {
                    r.bags.insert(0, OWN_PLUGINS.into());
                }
                r.plugin_set = Some(set);
                self.put_recipe(r)?;
            }
        }
        Ok(n)
    }

    /// A bag for tiddlers from the web version (a MultiWikiServer bag's mirror, or `web-<wiki>`),
    /// made if missing and put right below the wiki's own bag.
    fn ensure_web_bag(&self, r: &mut Recipe, bag: &str, name: &str) -> io::Result<()> {
        if !self.bag_dir(bag)?.exists() {
            let what = match bag.strip_prefix(MWS_BAG) {
                Some(b) => crate::tr!(format!("Bag „{b}“ des MultiWikiServer-Wikis „{name}“"), format!("Bag “{b}” of the MultiWikiServer wiki “{name}”")),
                None => crate::tr!(format!("Aus dem Web-Wiki „{name}“ übernommen"), format!("Taken over from the web wiki “{name}”")),
            };
            self.put_bag(&BagInfo { name: bag.to_string(), description: what.into(), ..Default::default() })?;
        }
        if !r.bags.iter().any(|b| b == bag) {
            let at = r.bags.len().saturating_sub(1);
            r.bags.insert(at, bag.to_string());
            *r = self.put_recipe(r.clone())?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ MultiWikiServer: sync both ways

    fn mws_state_file(&self, name: &str) -> PathBuf {
        self.web_cache(name).with_extension("mws.json")
    }

    fn mws_state(&self, name: &str) -> Option<MwsState> {
        fs::read(self.mws_state_file(name)).ok().and_then(|b| serde_json::from_slice(&b).ok())
    }

    fn put_mws_state(&self, name: &str, st: &MwsState) -> io::Result<()> {
        fs::create_dir_all(self.dir.join("web"))?;
        fs::write(self.mws_state_file(name), serde_json::to_vec(st)?)
    }

    /// Is the wiki linked to a MultiWikiServer wiki (after its first import)?
    pub fn mws_linked(&self, name: &str) -> bool {
        self.mws_state(name).is_some()
    }

    /// Sync with the MultiWikiServer wiki: what changed there since the last time comes into its
    /// mirror bags (deleted there: deleted here, unless changed here); what changed here in the
    /// mirror bags or the wiki's own bag goes there (the server picks the bag), and moves into the
    /// mirror of that bag. Changed on both sides: the local version stays, the server's is kept
    /// beside it as "<title> (Server …)" and the title waits until that copy is gone.
    pub fn mws_sync(&self, name: &str, cookie: Option<&str>) -> io::Result<MwsReport> {
        let mut r = self.recipe(name)?;
        let mut st = self.mws_state(name).ok_or_else(|| err(crate::tr!("Das Wiki ist mit keinem MultiWikiServer verbunden", "The wiki is not linked to a MultiWikiServer")))?;
        let own = r.bags.last().cloned().ok_or_else(|| err("Wiki ohne Bag"))?;
        let mut rep = MwsReport::default();
        let (api, page) = (st.api.clone(), st.page.clone());
        let call = |method: &str, path: &str, body: Option<Value>| -> io::Result<Value> {
            let mut req = ureq::request(method, &format!("{api}{path}")).timeout(std::time::Duration::from_secs(60)).set("Referer", &page).set("X-Requested-With", "fetch");
            if let Some(c) = cookie {
                req = req.set("Cookie", c);
            }
            let res = match body {
                Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
                None => req.call(),
            };
            let res = res.map_err(|e| match e {
                ureq::Error::Status(401 | 403, _) => err(crate::tr!(
                    "Der MultiWikiServer verlangt eine Anmeldung: im Web-Fenster von brausa dort anmelden, dann erneut abgleichen",
                    "The MultiWikiServer needs a login: log in there in brausa's web panel, then sync again"
                )),
                e => err(crate::tr!(format!("MultiWikiServer nicht erreichbar: {e}"), format!("MultiWikiServer not reachable: {e}"))),
            })?;
            serde_json::from_str(&res.into_string()?).map_err(|e| err(e.to_string()))
        };
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();

        // 1. From the server.
        let up = call("GET", &format!("/updates?since={}", st.last_seq), None)?;
        let list = |k: &str| -> Vec<String> { up.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default() };
        let (modified, deleted) = (list("modifications"), list("deletions"));
        let here = self.merged(&r)?;
        let changed_here = |title: &str, st: &MwsState| match (here.get(title), st.synced.get(title)) {
            (Some((f, _)), Some((_, h))) => hash(f) != *h,
            (Some(_), None) => true,
            _ => false,
        };
        let mut pulled: Vec<(String, String)> = vec![];
        if !modified.is_empty() {
            let read = call("PUT", "/batch/read", Some(serde_json::json!({ "titles": modified })))?;
            // One list per bag on the server.
            let items: Vec<&Value> = read.as_array().into_iter().flatten().flat_map(|v| v.as_array().map(|a| a.iter().collect::<Vec<_>>()).unwrap_or_else(|| vec![v])).collect();
            for it in items {
                let Some(mut f) = it.get("fields").and_then(crate::webwiki::fields) else { continue };
                // Fields the server keeps for itself.
                f.remove("bag");
                f.remove("revision");
                let title = f["title"].clone();
                let Some(from) = it.pointer("/info/readFrom").and_then(Value::as_str) else { continue };
                let bag = mws_bag(from);
                if here.get(&title).map(|(l, _)| strip_wiki_fields(l) == strip_wiki_fields(&f)).unwrap_or(false) {
                    pulled.push((title, here[&f["title"]].1.clone()));
                    continue;
                }
                if changed_here(&title, &st) && here.contains_key(&title) {
                    let mut c = f.clone();
                    c.insert("title".into(), format!("{title} (Server {stamp})"));
                    self.put_tiddler(&own, &c)?;
                    st.conflicts.insert(title.clone());
                    rep.conflicts.push(title);
                    continue;
                }
                self.ensure_web_bag(&mut r, &bag, name)?;
                self.put_tiddler(&bag, &f)?;
                // An older copy in another bag of the wiki would cover it.
                if let Some((_, b)) = here.get(&title).filter(|(_, b)| *b != bag && (*b == own || b.starts_with(MWS_BAG))) {
                    self.delete_tiddler(b, &title)?;
                }
                pulled.push((title.clone(), bag));
                rep.pulled.push(title);
            }
        }
        for title in &deleted {
            if let Some((_, b)) = here.get(title) {
                if !changed_here(title, &st) && (b.starts_with(MWS_BAG) || *b == own) {
                    self.delete_tiddler(b, title)?;
                    rep.deleted_here.push(title.clone());
                }
            }
            st.synced.remove(title);
        }
        st.record(self, &pulled)?;
        if let Some(seq) = up.get("lastSeq").and_then(Value::as_str) {
            st.last_seq = seq.to_string();
        }

        // 2. To the server.
        let now = self.merged(&r)?;
        // A conflict waits until its server copy is gone (resolved by hand).
        st.conflicts.retain(|t| now.keys().any(|k| k.starts_with(&format!("{t} (Server "))));
        let goes_up = |title: &str, f: &Fields, bag: &str| {
            (bag == own || bag.starts_with(MWS_BAG))
                && !ignored(f)
                && !crate::webwiki::ephemeral(title)
                && !title.starts_with("$:/brausa/")
                && !f.contains_key(GENERATED)
                && !f.contains_key("draft.of")
                && !parse_list(f.get("tags").map(String::as_str).unwrap_or("")).iter().any(|t| LOCAL_TAGS.contains(&t.to_lowercase().as_str()))
                && !title.contains(" (Server ")
                && !title.contains(" (Konflikt ")
        };
        let mut send: Vec<Fields> = vec![];
        for (title, (f, bag)) in &now {
            if goes_up(title, f, bag) && !st.conflicts.contains(title) && st.synced.get(title).map(|(_, h)| *h != hash(f)).unwrap_or(true) {
                let mut f = f.clone();
                f.remove(SAVE_TO);
                send.push(f);
            }
        }
        let gone: Vec<String> = st.synced.keys().filter(|t| !now.contains_key(*t) && !st.conflicts.contains(*t)).cloned().collect();
        let mut moved: Vec<(String, String)> = vec![];
        for chunk in send.chunks(200) {
            let saved = call("PUT", "/batch/save", Some(serde_json::json!({ "tiddlers": chunk })))?;
            for (f, res) in chunk.iter().zip(saved.as_array().into_iter().flatten()) {
                let title = &f["title"];
                let Some(to) = res.pointer("/info/writeTo").and_then(Value::as_str) else { continue };
                let bag = mws_bag(to);
                // Lands in the mirror of the bag the server chose.
                let from = &now[title].1;
                if *from != bag {
                    self.ensure_web_bag(&mut r, &bag, name)?;
                    self.put_tiddler(&bag, f)?;
                    self.delete_tiddler(from, title)?;
                }
                moved.push((title.clone(), bag));
                rep.pushed.push(title.clone());
            }
        }
        if !gone.is_empty() {
            call("PUT", "/batch/delete", Some(serde_json::json!({ "titles": gone })))?;
            for t in gone {
                st.synced.remove(&t);
                rep.deleted_there.push(t);
            }
        }
        st.record(self, &moved)?;
        self.put_mws_state(name, &st)?;
        Ok(rep)
    }

    // ------------------------------------------------------------ plugins

    /// Every plugin brausa has (bundled, and own ones taken from web wikis or added), and the
    /// plugins each wiki uses.
    pub fn plugin_overview(&self) -> io::Result<PluginOverview> {
        let info = |f: &Fields, source: &str| PluginInfo {
            title: f["title"].clone(),
            name: f.get("name").cloned().unwrap_or_else(|| f["title"].rsplit('/').next().unwrap_or("").to_string()),
            version: f.get("version").cloned().unwrap_or_default(),
            description: f.get("description").cloned().unwrap_or_default(),
            kind: f.get("plugin-type").cloned().unwrap_or_default(),
            source: source.to_string(),
        };
        let mut plugins: Vec<PluginInfo> = plugin_tiddlers().iter().filter(|f| f.contains_key("plugin-type")).map(|f| info(f, "bundled")).collect();
        for (_, (f, _)) in self.bag_tiddlers(OWN_PLUGINS).unwrap_or_default() {
            if f.contains_key("plugin-type") {
                plugins.retain(|p| p.title != f["title"]);
                plugins.push(info(&f, "own"));
            }
        }
        let wikis = self.recipes().into_iter().map(|r| (r.name.clone(), self.wiki_plugins(&r, &plugins))).collect();
        Ok(PluginOverview { plugins, wikis })
    }

    /// The plugins a wiki uses.
    fn wiki_plugins(&self, r: &Recipe, all: &[PluginInfo]) -> Vec<String> {
        match &r.plugin_set {
            Some(set) => all.iter().filter(|p| set.contains(&p.title)).map(|p| p.title.clone()).collect(),
            None => all
                .iter()
                .filter(|p| if p.source == "bundled" { r.plugins } else { r.bags.iter().any(|b| b == OWN_PLUGINS) })
                .map(|p| p.title.clone())
                .collect(),
        }
    }

    /// Switch a plugin on or off for a wiki (from then on the wiki has its own plugin list).
    pub fn set_wiki_plugin(&self, name: &str, title: &str, on: bool) -> io::Result<Vec<String>> {
        let mut r = self.recipe(name)?;
        let all = self.plugin_overview()?.plugins;
        let mut set = self.wiki_plugins(&r, &all);
        set.retain(|t| t != title);
        if on {
            set.push(title.to_string());
        }
        r.plugin_set = Some(set.clone());
        self.put_recipe(r)?;
        Ok(set)
    }

    /// A plugin file (TiddlyWiki's JSON, e.g. dragged out of a wiki) joins the own plugins.
    pub fn add_plugin_file(&self, path: &Path) -> io::Result<String> {
        let v: Value = serde_json::from_str(&fs::read_to_string(path)?).map_err(|e| err(e.to_string()))?;
        let f = match &v {
            Value::Array(a) => a.iter().filter_map(fields_from_json).find(|f| f.contains_key("plugin-type")),
            v => fields_from_json(v).filter(|f| f.contains_key("plugin-type")),
        }
        .ok_or_else(|| err(crate::tr!("Die Datei enthält kein TiddlyWiki-Plugin", "The file holds no TiddlyWiki plugin")))?;
        if !self.bag_dir(OWN_PLUGINS)?.exists() {
            self.put_bag(&BagInfo { name: OWN_PLUGINS.into(), description: crate::tr!("Eigene Plugins (aus Web-Wikis), über den mitgelieferten", "Own plugins (from web wikis), above the bundled ones").into(), ..Default::default() })?;
        }
        self.put_tiddler(OWN_PLUGINS, &f)?;
        Ok(f["title"].clone())
    }

    /// Remove an own plugin from brausa (and so from every wiki).
    pub fn remove_own_plugin(&self, title: &str) -> io::Result<()> {
        self.delete_tiddler(OWN_PLUGINS, title)
    }

    /// A snippet, note or card dropped onto a wiki: a tiddler in the wiki's own bag, under a free title.
    pub fn add_to_wiki(&self, name: &str, mut f: Fields) -> io::Result<String> {
        let r = self.recipe(name)?;
        let own = r.bags.last().cloned().ok_or_else(|| err("Wiki ohne Bag"))?;
        let have = self.bag_tiddlers(&own)?;
        let base = f.get("title").map(|t| t.trim().replace(['[', ']', '|', '{', '}'], "")).filter(|t| !t.is_empty()).unwrap_or_else(|| "Snippet".into());
        let mut title = base.clone();
        let mut n = 2;
        while have.contains_key(&title) {
            title = format!("{base} {n}");
            n += 1;
        }
        let now = chrono::Utc::now().format("%Y%m%d%H%M%S%3f").to_string();
        f.insert("title".into(), title.clone());
        f.entry("created".into()).or_insert_with(|| now.clone());
        f.insert("modified".into(), now);
        self.put_tiddler(&own, &f)?;
        Ok(title)
    }

    /// The tiddlers of a wiki (as it shows them, later bags winning) that carry `tag`, each with the
    /// bag it lives in. The plugins and brausa's info layer are left out.
    pub fn tagged(&self, name: &str, tag: &str) -> io::Result<Vec<(Fields, String)>> {
        let r = self.recipe(name)?;
        Ok(self
            .merged(&r)?
            .into_values()
            .filter(|(f, b)| b != INFO && b != PLUGINS && b != OWN_PLUGINS && parse_list(f.get("tags").map(String::as_str).unwrap_or("")).iter().any(|t| t == tag))
            .collect())
    }

    /// A tiddler of the wiki changed in brausa (a to-do ticked off): written into the bag it lives
    /// in if that bag can be written (the own bag, a MultiWikiServer or web bag), else into the own bag.
    pub fn update_in_wiki(&self, name: &str, mut f: Fields) -> io::Result<()> {
        let r = self.recipe(name)?;
        let title = f.get("title").cloned().ok_or_else(|| err("Tiddler ohne Titel"))?;
        let own = r.bags.last().cloned().ok_or_else(|| err("Wiki ohne Bag"))?;
        let bag = self
            .merged(&r)?
            .remove(&title)
            .map(|(_, b)| b)
            .filter(|b| r.bags.contains(b) && !b.starts_with(MAP_BAG) && !self.bag_readonly(b))
            .unwrap_or(own);
        let now = chrono::Utc::now().format("%Y%m%d%H%M%S%3f").to_string();
        f.entry("created".into()).or_insert_with(|| now.clone());
        f.insert("modified".into(), now);
        self.put_tiddler(&bag, &f)
    }

    /// A tiddler deleted in brausa: gone from every bag of the wiki that can be written. Returns
    /// false when a copy in a read-only shared bag still shows it.
    pub fn delete_from_wiki(&self, name: &str, title: &str) -> io::Result<bool> {
        let r = self.recipe(name)?;
        for b in r.bags.iter().filter(|b| !b.starts_with(MAP_BAG) && !self.bag_readonly(b)) {
            self.delete_tiddler(b, title)?;
        }
        Ok(!self.merged(&r)?.contains_key(title))
    }

    /// Throw the temporary bag of a web comparison away (brausa ≤ 0.16 kept the web version in one).
    pub fn web_discard(&self, name: &str) -> io::Result<()> {
        let d = self.bag_dir(&Self::tmp_bag(name))?;
        if d.exists() {
            fs::remove_dir_all(d)?;
        }
        Ok(())
    }

    /// Upload the wiki to the web with the stored password: through store.php (the wiki's upload
    /// settings) only the changed tiddlers, merged into what is there now (store.php 2.2; older
    /// ones get the whole wiki), else as a new version of the file (HTTP PUT, e.g. WebDAV).
    /// Notes of the bag `lokal` and tiddlers tagged lokal/privat stay on this computer.
    pub fn web_upload(&self, name: &str) -> io::Result<WebUploadReport> {
        let r = self.recipe(name)?;
        let link = r.web.clone().ok_or_else(|| err(crate::tr!("Für dieses Wiki ist keine Webadresse eingetragen", "No web address is set for this wiki")))?;
        let password = self.secrets().get(name).cloned().ok_or_else(|| err(crate::tr!("Kein Passwort gespeichert: nur abgleichen, nicht hochladen", "No password stored: compare only, no upload")))?;
        let cache = self.web_cache(name);
        let html = match fs::read_to_string(&cache) {
            Ok(h) => h,
            Err(_) => Self::download_wiki(&link.url, None, Some(&crate::webwiki::basic_auth(&link.user, &password)))?.0,
        };
        let mut all = crate::webwiki::tiddlers(&html);
        for (title, (f, bag)) in self.merged(&r)? {
            let private = !r.to_web(&bag) || parse_list(f.get("tags").map(String::as_str).unwrap_or("")).iter().any(|t| LOCAL_TAGS.contains(&t.to_lowercase().as_str()));
            if !private {
                all.insert(title, f);
            }
        }
        let out = crate::webwiki::with_tiddlers(&html, &all).ok_or_else(|| err(crate::tr!("Das Web-Wiki hat ein unbekanntes Format", "The web wiki has an unknown format")))?;
        // Saved through store.php (the wiki's upload settings): in pieces, as its Chunked Upload plugin does.
        let text = |t: &str| all.get(t).and_then(|f| f.get("text")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(url) = text("$:/UploadURL") {
            let user = text("$:/UploadName").unwrap_or_else(|| link.user.clone());
            let target = StoreTarget {
                url,
                auth: crate::webwiki::basic_auth(&user, &password).trim_start_matches("Basic ").to_string(),
                file: text("$:/UploadFilename").unwrap_or_else(|| "index.html".into()),
                dir: text("$:/UploadDir").unwrap_or_else(|| ".".into()),
                backup_dir: text("$:/UploadBackupDir").unwrap_or_else(|| ".".into()),
            };
            return self.store_php_save(name, &target, &html, &all, &out);
        }
        ureq::put(&link.url)
            .timeout(std::time::Duration::from_secs(120))
            .set("Authorization", &crate::webwiki::basic_auth(&link.user, &password))
            .set("Content-Type", "text/html;charset=utf-8")
            .send_string(&out)
            .map_err(|e| err(crate::tr!(format!("Hochladen fehlgeschlagen: {e}"), format!("Upload failed: {e}"))))?;
        fs::write(cache, out)?;
        Ok(WebUploadReport { sent: all.len(), ..Default::default() })
    }

    /// The version of the web file the web copy shows (store.php's sha256 of the file), kept
    /// next to it with a checksum of the copy; a copy downloaded since is the file itself.
    fn web_version(&self, name: &str, cache_html: &str) -> String {
        use sha2::Digest;
        let sum: String = sha2::Sha256::digest(cache_html.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let kept = fs::read_to_string(self.web_cache(name).with_extension("version")).unwrap_or_default();
        match kept.split_once(' ') {
            Some((copy, version)) if copy == sum => version.trim().to_string(),
            _ => sum,
        }
    }

    fn put_web_version(&self, name: &str, cache_html: &str, version: &str) -> io::Result<()> {
        use sha2::Digest;
        let sum: String = sha2::Sha256::digest(cache_html.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        fs::write(self.web_cache(name).with_extension("version"), format!("{sum} {version}"))
    }

    /// Save through store.php. With 2.2: only the tiddlers that differ from the web copy, each
    /// with the checksum of the version it replaces, so store.php keeps what others saved
    /// meanwhile (and writes a conflict copy where both changed the same tiddler); then what
    /// others saved comes into the web copy. Older store.php: the whole wiki, as before.
    fn store_php_save(&self, name: &str, t: &StoreTarget, cache_html: &str, all: &BTreeMap<String, Fields>, out: &str) -> io::Result<WebUploadReport> {
        let cache = self.web_cache(name);
        let full = || -> io::Result<WebUploadReport> {
            let v = store_php_send(t, out.as_bytes(), "full").map_err(store_php_error)?;
            fs::write(&cache, out)?;
            if let Some(version) = v.get("version").and_then(Value::as_str).filter(|v| !v.is_empty()) {
                self.put_web_version(name, out, version)?;
            }
            Ok(WebUploadReport { sent: all.len(), ..Default::default() })
        };
        let Some((head, lines, tail)) = split_store(cache_html) else { return full() };
        let known: BTreeMap<String, String> = lines.iter().filter_map(|l| Some((line_title(l)?, l.to_string()))).collect();
        let web = crate::webwiki::tiddlers(cache_html);
        let mut set = vec![];
        let mut sent: BTreeMap<String, String> = BTreeMap::new();
        for (title, f) in all {
            if web.get(title) == Some(f) || crate::webwiki::ephemeral(title) {
                continue;
            }
            let line = tiddler_line(f);
            set.push(serde_json::json!({ "title": title, "line": line, "prev": known.get(title).map(|l| line_hash(l)).unwrap_or_default() }));
            sent.insert(title.clone(), line);
        }
        if set.is_empty() {
            return Ok(WebUploadReport { merged: true, ..Default::default() });
        }
        let seen = self.web_version(name, cache_html);
        let payload = serde_json::json!({ "set": set, "del": [] }).to_string();
        let res = match store_php_send(t, payload.as_bytes(), "merge") {
            Ok(v) => v,
            // store.php before 2.2 does not know the mode (nor the actions, "Upload-ID").
            Err((400, m)) if ["Modus", "mode", "Aktion", "Upload-ID"].iter().any(|k| m.contains(k)) => return full(),
            // Nothing on the server yet.
            Err((409, m)) if m.contains("noch kein Wiki") => return full(),
            Err(e) => return Err(store_php_error(e)),
        };
        let list = |k: &str, f: &str| -> Vec<String> { res.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.get(f)?.as_str().map(str::to_string)).collect()).unwrap_or_default() };
        let conflicts = list("conflicts", "copy");
        let clashed = list("conflicts", "title");
        let mut version = res.get("version").and_then(Value::as_str).unwrap_or("").to_string();
        // The web copy as the server has it now: what it knew, plus what went up.
        let mut now = known;
        for (title, line) in sent.iter().filter(|(t, _)| !clashed.contains(t)) {
            now.insert(title.clone(), line.clone());
        }
        let mut pulled = vec![];
        if res.get("before").and_then(Value::as_str) != Some(seen.as_str()) || !conflicts.is_empty() {
            // Someone else saved in between: their tiddlers come into the web copy.
            let where_ = [("file", t.file.clone()), ("dir", t.dir.clone())];
            let index = store_php(t, "index", &where_, None).map_err(store_php_error)?;
            let server: BTreeMap<String, String> = index.get("tiddlers").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
            now.retain(|title, _| server.contains_key(title));
            let want: Vec<&String> = server.iter().filter(|(title, h)| now.get(*title).map(|l| line_hash(l) != **h).unwrap_or(true)).map(|(title, _)| title).collect();
            version = index.get("version").and_then(Value::as_str).unwrap_or(&version).to_string();
            if !want.is_empty() {
                let mut fields = where_.to_vec();
                fields.push(("titles", serde_json::to_string(&want)?));
                let got = store_php(t, "fetch", &fields, None).map_err(store_php_error)?;
                version = got.get("version").and_then(Value::as_str).unwrap_or(&version).to_string();
                for (title, line) in got.get("lines").and_then(Value::as_object).into_iter().flatten() {
                    if let Some(l) = line.as_str() {
                        now.insert(title.clone(), l.to_string());
                        pulled.push(title.clone());
                    }
                }
            }
        }
        let lines: Vec<&str> = now.values().map(String::as_str).collect();
        let copy = format!("{head}\n{}\n{tail}", lines.join(",\n"));
        fs::write(&cache, &copy)?;
        self.put_web_version(name, &copy, &version)?;
        Ok(WebUploadReport { sent: sent.len().saturating_sub(clashed.len()), merged: true, pulled, conflicts })
    }

    // ------------------------------------------------------------ bag „lokal“

    fn ensure_local(&self) -> io::Result<()> {
        if !self.bag_dir(LOCAL)?.exists() {
            self.put_bag(&BagInfo {
                name: LOCAL.into(),
                description: crate::tr!("Bleibt auf diesem Rechner: Verweise auf lokale Dateien und Notizen mit dem Tag lokal oder privat", "Stays on this computer: links to local files and notes tagged lokal or privat").into(),
                ..Default::default()
            })?;
        }
        Ok(())
    }

    /// Keep one tiddler per file linked from a map card in `lokal`: title = file name,
    /// `_canonical_uri` = the file. Text and tags added in the wiki are kept; tiddlers of
    /// files no map links any more go, unless someone wrote text into them.
    fn refresh_local_files(&self) -> io::Result<()> {
        self.ensure_local()?;
        let mut files: BTreeSet<String> = BTreeSet::new();
        let map_bags: BTreeSet<String> = self.recipes().iter().flat_map(|r| r.bags.iter().filter(|b| b.starts_with(MAP_BAG)).cloned()).collect();
        for b in map_bags {
            for (_, f) in self.layer(&b).unwrap_or_default() {
                if let Some(p) = f.get("brausa-file").filter(|p| !p.is_empty()) {
                    files.insert(p.clone());
                }
            }
        }
        let have = self.bag_tiddlers(LOCAL)?;
        let generated: HashMap<String, Fields> =
            have.values().filter(|(f, _)| f.contains_key(GENERATED)).filter_map(|(f, _)| Some((f.get("brausa-file")?.clone(), f.clone()))).collect();
        let mut titles: BTreeSet<String> = have.keys().cloned().collect();
        for path in &files {
            let uri = tauri::Url::from_file_path(path).map(|u| u.to_string()).unwrap_or_else(|_| format!("file://{path}"));
            let mime = mime_guess::from_path(path).first_raw().unwrap_or("application/octet-stream").to_string();
            let mut f = match generated.get(path) {
                Some(f) => f.clone(),
                None => {
                    let p = Path::new(path);
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
                    let mut title = name.clone();
                    if titles.contains(&title) {
                        let parent = p.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                        title = format!("{name} ({parent})");
                        let mut n = 2;
                        while titles.contains(&title) {
                            title = format!("{name} ({parent} {n})");
                            n += 1;
                        }
                    }
                    titles.insert(title.clone());
                    let mut f = Fields::new();
                    f.insert("title".into(), title);
                    f.insert("tags".into(), stringify_list(&[LOCAL.to_string(), "brausa-datei".to_string()]));
                    f.insert("text".into(), String::new());
                    f
                }
            };
            let before = f.clone();
            f.insert("_canonical_uri".into(), uri);
            f.insert("type".into(), mime);
            f.insert("brausa-file".into(), path.clone());
            f.insert(GENERATED.into(), "datei".into());
            if f != before {
                self.put_tiddler(LOCAL, &f)?;
            }
        }
        for (path, f) in &generated {
            if !files.contains(path) && f.get("text").map(|t| t.trim().is_empty()).unwrap_or(true) {
                self.delete_tiddler(LOCAL, &f["title"])?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ overlays

    /// Every tiddler that a wiki's own bag holds over a lower bag of its recipe.
    pub fn overlays(&self) -> io::Result<Vec<Overlay>> {
        let mut by_key: BTreeMap<(String, String), Overlay> = BTreeMap::new();
        for r in self.recipes() {
            let Some((top, lower)) = r.bags.split_last() else { continue };
            if top.starts_with('@') {
                continue;
            }
            let _ = lower;
            let own = self.layer(top)?;
            let mut layers = vec![];
            for b in Self::layer_names(&r).iter().filter(|b| *b != top) {
                layers.push((b.clone(), self.layer(b)?));
            }
            for (title, f) in own {
                // The highest lower bag that has the title is the one being covered.
                let Some((bag, base)) = layers.iter().rev().find_map(|(b, l)| l.get(&title).map(|f| (b.clone(), f.clone()))) else {
                    continue;
                };
                let identical = strip_wiki_fields(&f) == strip_wiki_fields(&base);
                let o = by_key.entry((bag.clone(), title.clone())).or_insert_with(|| Overlay { title: title.clone(), bag, base, variants: vec![] });
                o.variants.push(Variant { recipe: r.name.clone(), fields: f, identical, kept: r.kept.contains(&title) });
            }
        }
        Ok(by_key.into_values().collect())
    }

    /// Resolve the overlay of `title` over `bag`. Changes reach the wikis with their next sync.
    pub fn resolve_overlay(&self, title: &str, bag: &str, how: Resolve) -> io::Result<()> {
        let o = self
            .overlays()?
            .into_iter()
            .find(|o| o.title == title && o.bag == bag)
            .ok_or_else(|| err(crate::tr!(format!("„{title}“ wird nicht mehr überdeckt"), format!("“{title}” is no longer overlaid"))))?;
        let recipes = self.recipes();
        let own_bag = |recipe: &str| recipes.iter().find(|r| r.name == recipe).and_then(|r| r.bags.last().cloned());
        let shared_writable = !bag.starts_with('@') && !self.bag_readonly(bag);
        let drop = |recipe: &str| -> io::Result<()> {
            match own_bag(recipe) {
                Some(b) => self.delete_tiddler(&b, title),
                None => Ok(()),
            }
        };
        match how {
            Resolve::Promote { recipe, all } => {
                if !shared_writable {
                    return Err(err(crate::tr!(format!("„{bag}“ ist schreibgeschützt; nur Verwerfen oder Behalten ist möglich"), format!("“{bag}” is read-only; you can only discard or keep"))));
                }
                let v = o.variants.iter().find(|v| v.recipe == recipe).ok_or_else(|| err("Diese Fassung gibt es nicht"))?;
                self.put_tiddler(bag, &strip_wiki_fields(&v.fields))?;
                for v in &o.variants {
                    if v.recipe == recipe || all {
                        drop(&v.recipe)?;
                    }
                }
            }
            Resolve::Merge { text } => {
                if !shared_writable {
                    return Err(err(crate::tr!(format!("„{bag}“ ist schreibgeschützt"), format!("“{bag}” is read-only"))));
                }
                let mut f = o.base.clone();
                f.insert("text".into(), text);
                self.put_tiddler(bag, &f)?;
                for v in &o.variants {
                    drop(&v.recipe)?;
                }
            }
            Resolve::Discard { recipe } => drop(&recipe)?,
            Resolve::Keep { recipe, keep } => {
                let mut r = recipes.iter().find(|r| r.name == recipe).cloned().ok_or_else(|| err("Wiki nicht gefunden"))?;
                r.kept.retain(|t| t != title);
                if keep {
                    r.kept.push(title.to_string());
                }
                self.put_recipe(r)?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ sync

    /// Two-way sync: changes made in the wiki go back to bags and maps, then
    /// the recipe is written to the wiki.
    pub fn sync(&self, name: &str) -> io::Result<SyncReport> {
        let mut r = self.recipes().into_iter().find(|x| x.name == name).ok_or_else(|| err(crate::tr!(format!("Wiki „{name}“ gibt es nicht"), format!("There is no wiki “{name}”"))))?;
        let mut rep = SyncReport::default();
        let state: SyncState =
            fs::read(self.state_file(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let target = Path::new(&r.target.path);
        if r.local {
            self.refresh_local_files()?;
        }
        let wiki = read_wiki(&r.target)?;
        let first = state.wiki.is_empty() && state.pushed.is_empty();

        // Maps whose file is gone (map deleted, project folder moved or renamed) are left out of this
        // sync instead of failing it; their cards stay in the wiki untouched until the map is back.
        let missing: Vec<String> = r.bags.iter().filter(|b| self.missing_map(b)).cloned().collect();
        for b in &missing {
            let (root, id) = b[MAP_BAG.len()..].split_once('|').unwrap_or(("", ""));
            rep.warnings.push(crate::tr!(
                format!("Map „{id}“ nicht gefunden in „{root}“ (gelöscht oder Projektordner verschoben?) – ihre Karten bleiben im Wiki unverändert. In den Wiki-Einstellungen den Bag entfernen, wenn es die Map nicht mehr gibt."),
                format!("Map “{id}” not found in “{root}” (deleted, or project folder moved?) – its cards stay in the wiki unchanged. Remove the bag in the wiki settings if the map is gone.")
            ));
        }
        let full = r.clone();
        r.bags.retain(|b| !missing.contains(b));

        if r.target.kind == "file" {
            if let (Some(before), Some(now)) = (state.file_mtime, mtime(target)) {
                if now != before && !first {
                    rep.warnings.push(crate::tr!("Die Wiki-Datei wurde seit dem letzten Abgleich gespeichert; ihre Änderungen werden übernommen.", "The wiki file was saved since the last sync; its changes are taken over.").into());
                }
            }
        }

        // 1. Wiki → bags and maps. The first sync only writes; an existing wiki's content stays where it is.
        if !first {
            let top = r.bags.last().cloned().unwrap_or_default();
            let before = self.merged(&r)?;
            let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            let mut map_edits: HashMap<String, Vec<Fields>> = HashMap::new();
            let mut new_mode: Option<String> = None;
            for (title, (f, _)) in &wiki {
                if ignored(f) || state.wiki.get(title) == Some(&hash(f)) {
                    continue;
                }
                // Chosen in the wiki's control panel: brausa's setting, not a tiddler of a bag.
                if title == SAVE_MODE {
                    new_mode = f.get("text").map(|t| t.trim().to_string()).filter(|t| ["local", "both", "url"].contains(&t.as_str()));
                    continue;
                }
                // Cards go back into their map (by id, so a rename in the wiki renames the card).
                if let (Some(map_id), Some(_)) = (f.get("brausa-map"), f.get("brausa-id")) {
                    if missing.iter().any(|b| b.ends_with(&format!("|{map_id}"))) {
                        continue;
                    }
                    if let Some(bag) = r.bags.iter().find(|b| b.starts_with(MAP_BAG) && b.ends_with(&format!("|{map_id}"))) {
                        map_edits.entry(bag.clone()).or_default().push(f.clone());
                        continue;
                    }
                }
                // Like the MultiWikiServer: everything else lands in the wiki's own bag. A tiddler
                // from a shared bag is overlaid there; `overlays()` finds these for later resolution.
                // Private notes and everything that already lives in `lokal` stay there.
                let private = r.local
                    && (parse_list(f.get("tags").map(String::as_str).unwrap_or("")).iter().any(|t| LOCAL_TAGS.contains(&t.to_lowercase().as_str()))
                        || before.get(title).map(|(_, b)| b == LOCAL).unwrap_or(false));
                // Chosen in the wiki's edit mode ("save to"): that bag, if it may be written.
                let chosen = f.get(SAVE_TO).filter(|b| (r.bags.contains(b) && !self.bag_readonly(b)) || (r.local && *b == LOCAL)).cloned();
                let bag = chosen.unwrap_or_else(|| if private { LOCAL.to_string() } else { top.clone() });
                let mut f = f.clone();
                f.remove(SAVE_TO);
                let f = &f;
                // Changed in the own bag as well since the last sync? The bag wins, the wiki's version is kept aside.
                let bag_now = before.get(title).filter(|(_, b)| *b == bag).map(|(f, _)| hash(f));
                let bag_then = state.pushed.get(title).filter(|(b, _)| *b == bag).map(|(_, h)| h.clone());
                if bag_now.is_some() && bag_now != bag_then {
                    let mut c = f.clone();
                    let t = format!("{title} (Konflikt {stamp})");
                    c.insert("title".into(), t.clone());
                    self.put_tiddler(&top, &c)?;
                    rep.conflicts.push(t);
                } else {
                    self.put_tiddler(&bag, f)?;
                    rep.pulled.push(title.clone());
                }
            }
            // Deleted in the wiki: delete in the own bag if unchanged; shared tiddlers come back.
            for (title, (bag, h)) in &state.pushed {
                let card = before.get(title).map(|(f, _)| f.contains_key("brausa-map")).unwrap_or(false);
                if wiki.contains_key(title) || bag == PLUGINS || bag == INFO || bag.starts_with(MAP_BAG) || card {
                    continue;
                }
                let generated = before.get(title).map(|(f, _)| f.contains_key(GENERATED)).unwrap_or(false);
                if (*bag != top && *bag != LOCAL) || generated {
                    rep.warnings.push(crate::tr!(format!("„{title}“ kommt aus dem Bag „{bag}“ und erscheint beim nächsten Abgleich wieder"), format!("“{title}” comes from the bag “{bag}” and will reappear on the next sync")));
                    continue;
                }
                if before.get(title).map(|(f, b)| b == bag && hash(f) == *h).unwrap_or(false) {
                    self.delete_tiddler(bag, title)?;
                    rep.deleted.push(title.clone());
                }
            }
            for (bag, edits) in map_edits {
                let spec = &bag[MAP_BAG.len()..];
                let (root, id) = spec.split_once('|').unwrap();
                if apply_card_edits(Path::new(root), id, &edits, &state, &mut rep)? {
                    rep.maps.push((root.to_string(), id.to_string()));
                }
            }
            if let Some(m) = new_mode {
                r.save_mode = Some(m);
                rep.save_mode = r.save_mode.clone();
            }
        }

        // 2. Bags and maps → wiki.
        let merged = self.merged(&r)?;
        let kept = |t: &String| state.pushed.get(t).map(|(b, _)| missing.contains(b)).unwrap_or(false);
        let stale: Vec<String> = state.pushed.keys().filter(|t| !merged.contains_key(*t) && !kept(t)).cloned().collect();
        rep.pushed = write_wiki(&r.target, &wiki, &merged, &stale)?;

        // 3. Remember what the wiki looks like now (and what a missing map had pushed, for when it is back).
        let after = read_wiki(&r.target)?;
        let mut pushed: BTreeMap<String, (String, String)> =
            state.pushed.iter().filter(|(t, _)| !merged.contains_key(*t) && kept(t)).map(|(t, v)| (t.clone(), v.clone())).collect();
        pushed.extend(merged.iter().map(|(t, (f, b))| (t.clone(), (b.clone(), hash(f)))));
        let new_state = SyncState {
            pushed,
            wiki: after.iter().filter(|(_, (f, _))| !ignored(f)).map(|(t, (f, _))| (t.clone(), hash(f))).collect(),
            file_mtime: if r.target.kind == "file" { mtime(target) } else { None },
        };
        fs::write(self.state_file(name), serde_json::to_vec(&new_state)?)?;
        // Saved with all its bags: a missing map stays part of the wiki.
        let mut r = Recipe { bags: full.bags, ..r };
        r.last_sync = Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        self.put_recipe(r)?;
        Ok(rep)
    }

    /// A map bag whose map file does not exist (any more).
    fn missing_map(&self, bag: &str) -> bool {
        let Some((root, id)) = bag.strip_prefix(MAP_BAG).and_then(|s| s.split_once('|')) else { return false };
        maps::file(Path::new(root), id).map(|p| !p.exists()).unwrap_or(false)
    }
}

/// Card tiddlers edited in the wiki → title, text, color, status of the cards.
fn apply_card_edits(root: &Path, map_id: &str, edits: &[Fields], state: &SyncState, rep: &mut SyncReport) -> io::Result<bool> {
    let mut m = maps::load(root, map_id)?;
    let current: HashMap<String, Fields> =
        map_tiddlers(&m).into_iter().filter_map(|f| Some((f.get("brausa-id")?.clone(), f))).collect();
    let mut changed = false;
    for f in edits {
        let id = &f["brausa-id"];
        let Some(card) = m.get_mut("cards").and_then(|c| c.get_mut(id.as_str())).and_then(Value::as_object_mut) else {
            rep.warnings.push(crate::tr!(format!("Karte zu „{}“ gibt es nicht mehr", f["title"]), format!("The card for “{}” no longer exists", f["title"])));
            continue;
        };
        // Changed in brausa too since the last sync? Then brausa wins (the wiki copy is in the report).
        if let Some(now) = current.get(id) {
            let then = state.pushed.get(&now["title"]).map(|(_, h)| h.clone());
            if then.as_deref() != Some(hash(now).as_str()) && then.is_some() {
                rep.conflicts.push(crate::tr!(format!("{} (Karte in brausa geändert, Wiki-Fassung nicht übernommen)", f["title"]), format!("{} (card changed in brausa, wiki version not taken over)", f["title"])));
                continue;
            }
        }
        for (k, field) in [("title", "title"), ("text", "text"), ("color", "color"), ("status", "status"), ("bag", SAVE_TO)] {
            let v = f.get(field).cloned().unwrap_or_default();
            let old = card.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            if v != old && !(k == "title" && v.starts_with("Karte ")) {
                card.insert(k.into(), if v.is_empty() && k != "text" && k != "title" { Value::Null } else { Value::String(v) });
                changed = true;
            }
        }
        rep.pulled.push(f["title"].clone());
    }
    if changed {
        m["updated"] = Value::String(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        maps::save(root, &m)?;
    }
    Ok(changed)
}

fn mtime(p: &Path) -> Option<u64> {
    fs::metadata(p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

// ---------------------------------------------------------------- tiddler folders

fn read_tiddler_dir(dir: &Path) -> BTreeMap<String, (Fields, PathBuf)> {
    let mut out = BTreeMap::new();
    for e in walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        let Ok(s) = fs::read_to_string(p) else { continue };
        let found: Vec<Fields> = match ext {
            "tid" => parse_tid(&s).into_iter().collect(),
            "json" => match serde_json::from_str::<Value>(&s) {
                Ok(Value::Array(a)) => a.iter().filter_map(fields_from_json).collect(),
                Ok(v) => fields_from_json(&v).into_iter().collect(),
                Err(_) => vec![],
            },
            _ => vec![],
        };
        // Multi-tiddler JSON files are read but never rewritten tiddler by tiddler.
        let single = found.len() == 1;
        for f in found {
            out.insert(f["title"].clone(), (f, if single { p.to_path_buf() } else { PathBuf::new() }));
        }
    }
    out
}

/// Write one tiddler as `.tid` (or `.json` if a field has line breaks), into `existing` if given.
fn write_tiddler(dir: &Path, existing: Option<PathBuf>, f: &Fields) -> io::Result<PathBuf> {
    let tid = to_tid(f);
    let ext = if tid.is_some() { "tid" } else { "json" };
    let path = match existing.filter(|p| !p.as_os_str().is_empty() && p.extension().and_then(|x| x.to_str()) == Some(ext)) {
        Some(p) => p,
        None => {
            let base = filename(&f["title"]);
            let mut p = dir.join(format!("{base}.{ext}"));
            let mut n = 1;
            while p.exists() {
                p = dir.join(format!("{base} {n}.{ext}"));
                n += 1;
            }
            p
        }
    };
    let body = match tid {
        Some(t) => t,
        None => serde_json::to_string_pretty(&vec![f])?,
    };
    if fs::read_to_string(&path).ok().as_deref() != Some(body.as_str()) {
        fs::write(&path, body)?;
    }
    Ok(path)
}

// ---------------------------------------------------------------- wikis

type WikiTiddlers = BTreeMap<String, (Fields, PathBuf)>;

fn read_wiki(t: &Target) -> io::Result<WikiTiddlers> {
    let p = Path::new(&t.path);
    match t.kind.as_str() {
        "folder" => Ok(read_tiddler_dir(&p.join("tiddlers"))),
        _ => {
            if !p.exists() {
                return Err(err(crate::tr!(format!("Wiki-Datei „{}“ nicht gefunden", t.path), format!("Wiki file “{}” not found", t.path))));
            }
            let html = fs::read_to_string(p)?;
            let mut out = BTreeMap::new();
            for (start, end) in store_blocks(&html) {
                let v: Value = serde_json::from_str(&html[start..end]).map_err(|e| err(format!("Tiddler-Speicher unlesbar: {e}")))?;
                for f in v.as_array().into_iter().flatten().filter_map(fields_from_json) {
                    out.insert(f["title"].clone(), (f, PathBuf::new()));
                }
            }
            if out.is_empty() {
                return Err(err(crate::tr!("Keine TiddlyWiki-Datei ab Version 5.2 (kein Tiddler-Speicher gefunden)", "Not a TiddlyWiki 5.2+ file (no tiddler store found)")));
            }
            Ok(out)
        }
    }
}

/// The tiddlers of a single-file wiki's HTML (later stores win, as in TiddlyWiki).
fn tiddlers_in(html: &str) -> io::Result<BTreeMap<String, Fields>> {
    let mut out = BTreeMap::new();
    for (start, end) in store_blocks(html) {
        let v: Value = serde_json::from_str(&html[start..end]).map_err(|e| err(format!("Tiddler-Speicher unlesbar: {e}")))?;
        for f in v.as_array().into_iter().flatten().filter_map(fields_from_json) {
            out.insert(f["title"].clone(), f);
        }
    }
    Ok(out)
}

/// `html` (a TiddlyWiki) with one more tiddler store after its last one.
fn with_store(html: &str, tiddlers: &[Fields]) -> io::Result<String> {
    let end = store_blocks(html).last().map(|(_, e)| *e).ok_or_else(|| err("Kein Tiddler-Speicher in der Vorlage"))?;
    let close = end + "</script>".len();
    // As TiddlyWiki writes it: "<" escaped, so the JSON can not end the script element.
    let json = serde_json::to_string(tiddlers)?.replace('<', "\\u003C");
    Ok(format!("{}\n<script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">{json}</script>{}", &html[..close], &html[close..]))
}

/// Byte ranges of the JSON inside `<script class="tiddlywiki-tiddler-store" …>` blocks.
fn store_blocks(html: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut from = 0;
    while let Some(i) = html[from..].find("<script") {
        let tag_start = from + i;
        let Some(tag_end) = html[tag_start..].find('>').map(|j| tag_start + j + 1) else { break };
        let close = html[tag_end..].find("</script>").map(|j| tag_end + j).unwrap_or(html.len());
        if html[tag_start..tag_end].contains("tiddlywiki-tiddler-store") {
            out.push((tag_end, close));
        }
        from = close;
    }
    out
}

/// Fields only the wiki maintains; kept when brausa rewrites a tiddler.
const WIKI_FIELDS: [&str; 4] = ["created", "modified", "creator", "modifier"];

fn strip_wiki_fields(f: &Fields) -> Fields {
    f.iter().filter(|(k, _)| !WIKI_FIELDS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// `f` as it should look in the wiki: plus the wiki's own date/author fields of the existing copy.
fn with_wiki_fields(f: &Fields, existing: Option<&Fields>) -> Fields {
    let mut out = f.clone();
    for k in WIKI_FIELDS {
        if let Some(v) = existing.and_then(|e| e.get(k)) {
            out.entry(k.to_string()).or_insert_with(|| v.clone());
        }
    }
    out
}

/// Write the recipe's tiddlers into the wiki. `stale` = titles brausa wrote before that are gone now.
fn write_wiki(t: &Target, wiki: &WikiTiddlers, merged: &BTreeMap<String, (Fields, String)>, stale: &[String]) -> io::Result<usize> {
    let p = Path::new(&t.path);
    let mut n = 0;
    if t.kind == "folder" {
        let dir = p.join("tiddlers");
        fs::create_dir_all(&dir)?;
        if !p.join("tiddlywiki.info").exists() {
            let info = serde_json::json!({
                "description": "Von brausa angelegt",
                "plugins": [],
                "themes": ["tiddlywiki/vanilla", "tiddlywiki/snowwhite"]
            });
            fs::write(p.join("tiddlywiki.info"), serde_json::to_vec_pretty(&info)?)?;
        }
        for (title, (f, _)) in merged {
            let existing = wiki.get(title);
            let f = with_wiki_fields(f, existing.map(|(w, _)| w));
            if existing.map(|(w, _)| *w == f).unwrap_or(false) {
                continue;
            }
            write_tiddler(&dir, existing.map(|(_, p)| p.clone()), &f)?;
            n += 1;
        }
        for title in stale {
            if let Some((_, path)) = wiki.get(title) {
                if !path.as_os_str().is_empty() {
                    fs::remove_file(path)?;
                }
            }
        }
        return Ok(n);
    }

    // Single-file wiki: replace the tiddler store, after a backup like TiddlyDesktop-RS makes.
    let html = fs::read_to_string(p)?;
    let blocks = store_blocks(&html);
    let mut all: BTreeMap<String, Fields> = wiki.iter().map(|(t, (f, _))| (t.clone(), f.clone())).collect();
    for t in stale {
        all.remove(t);
    }
    for (title, (f, _)) in merged {
        let f = with_wiki_fields(f, all.get(title));
        if all.get(title) != Some(&f) {
            all.insert(title.clone(), f);
            n += 1;
        }
    }
    if n == 0 && stale.iter().all(|t| !wiki.contains_key(t)) {
        return Ok(0);
    }
    let backups = p.parent().unwrap_or(Path::new(".")).join(".backups");
    fs::create_dir_all(&backups)?;
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("wiki");
    fs::copy(p, backups.join(format!("{stem}-{}.html", chrono::Local::now().format("%Y%m%d-%H%M%S"))))?;

    // `<` is escaped like TiddlyWiki does, so no `</script>` can end the block early.
    let list: Vec<&Fields> = all.values().collect();
    let json = serde_json::to_string(&list)?.replace('<', "\\u003C");
    let mut out = String::with_capacity(html.len() + json.len());
    let mut last = 0;
    for (i, (s, e)) in blocks.iter().enumerate() {
        out.push_str(&html[last..*s]);
        out.push_str(if i == 0 { &json } else { "[]" });
        last = *e;
    }
    out.push_str(&html[last..]);
    let tmp = p.with_extension("html.brausa-tmp");
    fs::write(&tmp, out)?;
    fs::rename(tmp, p)?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn f(pairs: &[(&str, &str)]) -> Fields {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn tid_round_trip_and_names() {
        let t = f(&[("title", "$:/Hallo Welt"), ("tags", "a [[b c]]"), ("text", "Zeile 1\n\nZeile 2")]);
        let s = to_tid(&t).unwrap();
        assert_eq!(parse_tid(&s).unwrap(), t);
        assert_eq!(filename("$:/a/b?c"), "$__a_b_c");
        assert!(to_tid(&f(&[("title", "x"), ("caption", "a\nb")])).is_none());
        assert_eq!(parse_list("a [[b c]]  d"), ["a", "b c", "d"]);
        assert_eq!(stringify_list(&["a".into(), "b c".into()]), "a [[b c]]");
    }

    #[test]
    fn map_becomes_tiddlers_for_tw5_graph() {
        let m = json!({"id": "m_1", "title": "Roadmap", "roots": ["c_a", "c_b"],
            "cards": {
                "c_a": {"id": "c_a", "title": "Idee", "text": "**x**", "x": 1.4, "y": 2, "parent": null, "children": ["c_c"], "status": "Offen"},
                "c_b": {"id": "c_b", "title": "Idee", "text": "", "x": 0, "y": 0, "parent": null, "children": []},
                "c_c": {"id": "c_c", "title": "", "kind": "snippet", "text": "Zitat", "x": 0, "y": 0, "parent": "c_a", "children": [],
                        "refs": [{"kind": "file", "path": "/p/a.pdf", "page": 3}]}
            },
            "links": [{"id": "l", "from": "c_a", "to": "c_b", "directed": true}]});
        let ts = map_tiddlers(&m);
        let get = |id: &str| ts.iter().find(|t| t.get("brausa-id").map(String::as_str) == Some(id)).unwrap();
        assert_eq!(get("c_a")["title"], "Idee");
        assert_eq!(get("c_b")["title"], "Idee (2)");
        assert_eq!(get("c_a")["brausa-links"], "[[Idee (2)]]");
        assert_eq!(get("c_a")["list"], "[[Karte c]]");
        assert_eq!(get("c_c")["brausa-parent"], "Idee");
        assert_eq!(get("c_c")["brausa-page"], "3");
        assert_eq!(get("c_a")["status"], "Offen");
        // Boards for the bundled tw5-graph plugins: Pinboard per level (card centres), Kanban by status.
        let board = ts.iter().find(|t| t["title"] == "$:/graph/Roadmap").unwrap();
        assert_eq!(board["template"], "$:/plugins/lasjoh-toho/pinboard/templates/pinboard");
        let pos: Value = serde_json::from_str(&board["text"]).unwrap();
        assert_eq!(pos["Idee"], "1,2");
        assert!(ts.iter().any(|t| t["title"] == "$:/graph/Roadmap/Idee" && t["filter"].contains("brausa-parent[Idee]")));
        let kanban = ts.iter().find(|t| t["title"] == "$:/graph/Roadmap · Kanban").unwrap();
        assert!(kanban["graph.graph"].contains("[[In Arbeit]]"));
        assert!(ts.iter().any(|t| t["title"] == "$:/config/flibbles/graph/edges/fields/brausa-links"));
    }

    #[test]
    fn stories_become_pinboard_stories_and_story_tiddlers() {
        let m = json!({"id": "m_1", "title": "Plan", "roots": ["c_a", "c_b"],
            "cards": {
                "c_a": {"id": "c_a", "title": "Start", "text": "", "x": 0, "y": 0, "w": 100, "h": 50, "parent": null, "children": ["c_c"]},
                "c_b": {"id": "c_b", "title": "Ende", "text": "", "x": 0, "y": 0, "w": 100, "h": 50, "parent": null, "children": []},
                "c_c": {"id": "c_c", "title": "Detail", "text": "", "x": 0, "y": 0, "w": 100, "h": 50, "parent": "c_a", "children": []}
            },
            "links": [],
            "stories": [{"id": "s1", "title": "Vortrag", "color": "#e0503f", "steps": [
                {"id": "t1", "kind": "card", "ref": "c_a"}, {"id": "t2", "kind": "card", "ref": "c_c", "level": 1},
                {"id": "t3", "kind": "view", "cam": {"x": 0, "y": 0, "z": 1}}, {"id": "t4", "kind": "card", "ref": "c_b"}]}],
            "story": "s1"});
        let ts = map_tiddlers(&m);
        let story = ts.iter().find(|t| t["title"] == "Plan · Vortrag").unwrap();
        assert_eq!(story["story"], "Start Detail Ende");
        assert_eq!(story["pinboard-levels"], "0 1 0");
        assert_eq!(story["pinboard-board"], "$:/graph/Plan");
        assert!(!story.contains_key("brausa-map"), "the story tiddler is no card of the board");
        let board = ts.iter().find(|t| t["title"] == "$:/graph/Plan").unwrap();
        let pin: Value = serde_json::from_str(&board["pinboard"]).unwrap();
        let refs: Vec<&str> = pin["stories"][0]["steps"].as_array().unwrap().iter().map(|s| s["ref"].as_str().unwrap()).collect();
        assert_eq!(refs, ["Start", "Ende"], "the root board only stops at its own cards");
        assert_eq!(pin["stories"][0]["tiddler"], "Plan · Vortrag");
        let start = ts.iter().find(|t| t["title"] == "Start").unwrap();
        assert_eq!(start["pinboard-dive"], "$:/graph/Plan/Start", "a card with cards inside dives into its board");
    }

    fn setup() -> (tempfile::TempDir, Store, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let store = Store::open(&t.path().join("app")).unwrap();
        let proj = t.path().join("proj");
        fs::create_dir_all(&proj).unwrap();
        maps::save(&proj, &json!({"id": "m_1", "title": "Plan", "roots": ["c_a"], "links": [],
            "cards": {"c_a": {"id": "c_a", "title": "Idee", "text": "alt", "x": 0, "y": 0, "parent": null, "children": []}}}))
        .unwrap();
        store.put_bag(&BagInfo { name: "glossar".into(), ..Default::default() }).unwrap();
        store.put_tiddler("glossar", &f(&[("title", "ZUI"), ("text", "Zoomable UI")])).unwrap();
        (t, store, proj)
    }

    #[test]
    fn tiddler_lines_like_store_php() {
        assert_eq!(line_hash("abc"), "ba7816bf8f01cfea");
        let html = format!("<html>{STORE_OPEN}\n{{\"title\":\"A\"}},\n{{\"title\":\"B\",\"text\":\"x,\\ny\"}}\n]</script></html>");
        let (head, lines, tail) = split_store(&html).unwrap();
        assert!(head.ends_with('['));
        assert_eq!(lines.len(), 2);
        assert_eq!(line_title(lines[1]).as_deref(), Some("B"));
        assert_eq!(tail, "]</script></html>");
        assert!(split_store(&format!("<html>{STORE_OPEN}{{\"title\":\"A\"}}]</script>")).is_none(), "not one tiddler per line");
        // What with_tiddlers writes splits again.
        let t = crate::webwiki::tiddlers(&html);
        assert_eq!(split_store(&crate::webwiki::with_tiddlers(&html, &t).unwrap()).unwrap().1.len(), 2);
    }

    /// Against the real store.php (2.2, and optionally 2.1): `BRAUSA_STORE_PHP=…/store.php`
    /// (`BRAUSA_STORE_PHP_OLD` for the old one) and `php` on the path; skipped otherwise.
    #[test]
    fn saves_through_store_php_without_overwriting_others() {
        let Ok(script) = std::env::var("BRAUSA_STORE_PHP") else { return };
        let old = std::env::var("BRAUSA_STORE_PHP_OLD").ok();
        let (t, store, proj) = setup();
        let www = t.path().join("www");
        fs::create_dir_all(www.join("old")).unwrap();
        fs::copy(&script, www.join("store.php")).unwrap();
        let hash = std::process::Command::new("php").args(["-r", "echo password_hash(\"pw\", PASSWORD_DEFAULT);"]).output().unwrap().stdout;
        let auth = format!("<?php\n$USERS = ['jo' => '{}'];\n", String::from_utf8(hash).unwrap());
        fs::write(www.join("auth.php"), &auth).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let php = std::process::Command::new("php").args(["-S", &format!("127.0.0.1:{port}"), "-t"]).arg(&www).stderr(std::process::Stdio::null()).stdout(std::process::Stdio::null()).spawn().unwrap();
        struct Kill(std::process::Child);
        impl Drop for Kill {
            fn drop(&mut self) {
                let _ = self.0.kill();
            }
        }
        let wiki = |dir: &str, extra: &str| {
            let url = format!("http://127.0.0.1:{port}/{dir}store.php");
            format!(
                "<!doctype html><html><head><meta name=\"application-name\" content=\"TiddlyWiki\"><title>T</title></head><body>{STORE_OPEN}\n{}\n]</script><script>$tw.boot</script></body></html>",
                [
                    r#"{"title":"$:/core","text":"{}","plugin-type":"plugin","type":"application/json","version":"5.4.1"}"#.to_string(),
                    format!(r#"{{"title":"$:/UploadURL","text":"{url}"}}"#),
                    r#"{"title":"$:/UploadName","text":"jo"}"#.to_string(),
                    r#"{"title":"$:/UploadFilename","text":"wiki.html"}"#.to_string(),
                    r#"{"text":"aus dem Web","title":"Start"}"#.to_string(),
                    extra.to_string(),
                ]
                .iter()
                .filter(|l| !l.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(",\n")
            )
        };
        fs::write(www.join("wiki.html"), wiki("", "")).unwrap();
        let _php = Kill(php);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let server = || crate::webwiki::tiddlers(&fs::read_to_string(www.join("wiki.html")).unwrap());

        let mut r = recipe(&store, "W", &proj, Target { kind: "folder".into(), path: proj.join("wiki").display().to_string() });
        r.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/wiki.html"), user: "jo".into() });
        let r = store.put_recipe(r).unwrap();
        store.set_web_password("W", Some("pw")).unwrap();
        store.web_fetch_as("W", None).unwrap();
        let own = r.bags.last().unwrap().clone();
        store.put_tiddler(&own, &f(&[("title", "Hier"), ("text", "von brausa")])).unwrap();
        let rep = store.web_upload("W").unwrap();
        assert!(rep.merged && rep.sent >= 1, "{rep:?}");
        let html = fs::read_to_string(www.join("wiki.html")).unwrap();
        assert!(html.contains(r#"{"text":"aus dem Web","title":"Start"}"#), "untouched lines stay as they were");
        assert_eq!(server()["Hier"]["text"], "von brausa");

        // Someone else saves in between: a new tiddler, and a change to "Hier".
        let target = StoreTarget { url: format!("http://127.0.0.1:{port}/store.php"), auth: crate::webwiki::basic_auth("jo", "pw")[6..].to_string(), file: "wiki.html".into(), dir: ".".into(), backup_dir: String::new() };
        let lines = split_store(&html).unwrap().1.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let hier = lines.iter().find(|l| line_title(l).as_deref() == Some("Hier")).unwrap();
        let other = json!({"set": [
            {"title": "Anderer", "line": r#"{"title":"Anderer","text":"von woanders"}"#, "prev": ""},
            {"title": "Hier", "line": r#"{"title":"Hier","text":"woanders geändert"}"#, "prev": line_hash(hier)}
        ], "del": []});
        store_php_send(&target, other.to_string().as_bytes(), "merge").unwrap();
        // brausa changes "Hier" too and a new one, then saves.
        store.put_tiddler(&own, &f(&[("title", "Hier"), ("text", "in brausa geändert")])).unwrap();
        store.put_tiddler(&own, &f(&[("title", "Noch"), ("text", "neu")])).unwrap();
        let rep = store.web_upload("W").unwrap();
        let s = server();
        assert_eq!(s["Anderer"]["text"], "von woanders", "what others saved stays");
        assert_eq!(s["Hier"]["text"], "woanders geändert", "their version stays");
        assert_eq!(rep.conflicts.len(), 1);
        assert_eq!(s[&rep.conflicts[0]]["text"], "in brausa geändert", "ours lies next to it");
        assert_eq!(s["Noch"]["text"], "neu");
        assert!(rep.pulled.contains(&"Anderer".to_string()) && rep.pulled.contains(&"Hier".to_string()), "{rep:?}");
        // Taken into the wiki, the next save sends nothing.
        store.web_apply("W", &rep.pulled, &[]).unwrap();
        assert_eq!(store.merged(&store.recipe("W").unwrap()).unwrap()["Hier"].0["text"], "woanders geändert");
        let rep = store.web_upload("W").unwrap();
        assert_eq!(rep.sent, 0, "{rep:?}");

        // store.php 2.1: the whole wiki, as before.
        if let Some(old) = old {
            fs::copy(old, www.join("old/store.php")).unwrap();
            fs::write(www.join("old/auth.php"), &auth).unwrap();
            fs::write(www.join("old/wiki.html"), wiki("old/", "")).unwrap();
            let mut r2 = recipe(&store, "Alt", &proj, Target { kind: "folder".into(), path: proj.join("alt").display().to_string() });
            r2.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/old/wiki.html"), user: "jo".into() });
            let r2 = store.put_recipe(r2).unwrap();
            store.set_web_password("Alt", Some("pw")).unwrap();
            store.web_fetch_as("Alt", None).unwrap();
            store.put_tiddler(r2.bags.last().unwrap(), &f(&[("title", "Hier2"), ("text", "x")])).unwrap();
            let rep = store.web_upload("Alt").unwrap();
            assert!(!rep.merged, "{rep:?}");
            assert_eq!(crate::webwiki::tiddlers(&fs::read_to_string(www.join("old/wiki.html")).unwrap())["Hier2"]["text"], "x");
        }
    }

    #[test]
    fn compares_with_the_web_version_and_uploads() {
        let (_t, store, proj) = setup();
        // A tiny web server: serves the wiki file and takes the upload.
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let store_tag = "<script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">";
        let html = format!(
            "<html>{store_tag}[{{\"title\":\"ZUI\",\"text\":\"Zoomable UI, im Web ergänzt\"}},{{\"title\":\"Neu\",\"text\":\"aus dem Web\"}},{{\"title\":\"$:/StoryList\",\"list\":\"Neu\"}},{{\"title\":\"$:/plugins/x/y\",\"plugin-type\":\"plugin\",\"version\":\"1.0\",\"text\":\"{{}}\"}}]</script></html>"
        );
        let uploaded = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let up = uploaded.clone();
        let h = html.clone();
        std::thread::spawn(move || {
            for mut req in server.incoming_requests() {
                if req.method() == &tiny_http::Method::Put {
                    let auth = req.headers().iter().find(|x| x.field.equiv("Authorization")).map(|x| x.value.to_string()).unwrap_or_default();
                    let mut body = String::new();
                    req.as_reader().read_to_string(&mut body).unwrap();
                    *up.lock().unwrap() = format!("{auth}\n{body}");
                    let _ = req.respond(tiny_http::Response::empty(204));
                } else {
                    let _ = req.respond(tiny_http::Response::from_string(h.clone()));
                }
            }
        });
        let mut r = recipe(&store, "W", &proj, Target { kind: "folder".into(), path: proj.join("wiki").display().to_string() });
        r.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/wiki.html"), user: "ich".into() });
        store.put_recipe(r.clone()).unwrap();

        let p = store.web_fetch_as("W", None).unwrap();
        assert_eq!(p.new.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Neu"]);
        assert_eq!(p.changed.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["ZUI"]);
        assert_eq!(p.plugins.len(), 1);
        assert!(!p.has_password);
        assert!(p.new[0].newer, "new tiddlers are taken");
        assert!(!store.bag_dir("web-tmp-W").unwrap().exists(), "no temporary bag");
        assert!(store.web_texts("W", "ZUI").unwrap().web_text.contains("im Web ergänzt"));

        assert_eq!(store.web_apply("W", &["Neu".into()], &["$:/plugins/x/y".into()]).unwrap(), 1);
        let own = store.recipe("W").unwrap();
        assert_eq!(own.bags[0], OWN_PLUGINS, "plugins bag sits right above @plugins");
        assert!(store.bag_tiddlers("web-W").unwrap().contains_key("Neu"));
        assert!(!store.bag_tiddlers(own.bags.last().unwrap()).unwrap().contains_key("Neu"));
        assert!(store.bag_tiddlers(OWN_PLUGINS).unwrap().contains_key("$:/plugins/x/y"));
        assert!(own.plugin_set.as_ref().unwrap().contains(&"$:/plugins/x/y".to_string()), "the plugin is on for this wiki");
        assert!(store.merged(&own).unwrap().contains_key("$:/plugins/x/y"));
        // A second wiki from the same address: the plugin is in brausa already (not offered
        // again) and still comes on for it.
        let mut r2 = recipe(&store, "W2", &proj, Target { kind: "folder".into(), path: proj.join("wiki2").display().to_string() });
        r2.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/wiki.html"), user: "ich".into() });
        store.put_recipe(r2).unwrap();
        let p2 = store.web_fetch_as("W2", None).unwrap();
        assert!(p2.plugins.iter().all(|p| p.have));
        store.web_apply("W2", &["Neu".into()], &[]).unwrap();
        let w2 = store.recipe("W2").unwrap();
        assert!(store.merged(&w2).unwrap().contains_key("$:/plugins/x/y"), "a plugin brausa has reaches a second wiki");
        // The web bag lies above lokal, below the wiki's own bag.
        let mut r = store.recipe("W").unwrap();
        r.local = true;
        let r = store.put_recipe(r).unwrap();
        let names = Store::layer_names(&r);
        assert_eq!(&names[names.len() - 3..], [LOCAL.to_string(), "web-W".to_string(), r.bags.last().unwrap().clone()]);
        // A newer web version replaces the older copy in the own bag.
        let top = r.bags.last().unwrap().clone();
        store.put_tiddler(&top, &f(&[("title", "Alt"), ("text", "alt"), ("modified", "20200101000000000")])).unwrap();
        fs::write(store.web_cache("W"), format!("<html>{store_tag}[{{\"title\":\"Alt\",\"text\":\"neu\",\"modified\":\"20260101000000000\"}}]</script></html>")).unwrap();
        store.web_apply("W", &["Alt".into()], &[]).unwrap();
        assert!(!store.bag_tiddlers(&top).unwrap().contains_key("Alt"));
        assert_eq!(store.merged(&r).unwrap()["Alt"].0["text"], "neu");

        assert!(store.web_upload("W").is_err(), "no password, no upload");
        store.set_web_password("W", Some("geheim")).unwrap();
        store.put_tiddler(LOCAL, &f(&[("title", "Privat"), ("text", "bleibt hier")])).unwrap();
        store.web_upload("W").unwrap();
        let sent = uploaded.lock().unwrap().clone();
        assert!(sent.starts_with(&crate::webwiki::basic_auth("ich", "geheim")));
        let t = crate::webwiki::tiddlers(&sent);
        assert!(t.contains_key("Neu"));
        assert_eq!(t["ZUI"]["text"], "Zoomable UI", "the wiki's version goes up");
        assert!(!t.contains_key("Privat"), "lokal stays on this computer");
    }

    #[test]
    fn multiwikiserver_pages_bring_their_plugins_but_not_the_sync_client() {
        let (_t, store, proj) = setup();
        // Like MultiWikiServer: content in the page's store, plugins loaded as scripts before boot.
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let page = format!(
            "<html><head><script>window.$tw = window.$tw || Object.create(null); $tw.preloadTiddlers = []; $tw.preloadTiddler = function(fields) {{ $tw.preloadTiddlers.push(fields); }};</script>\n\
             <script src=\"/$cache/tiddlywiki/5.3.8/plugins/tiddlywiki/menubar/plugin.js?cb=%24tw.preloadTiddler\" integrity=\"sha384-x\" crossorigin=\"anonymous\"></script>\n\
             <script src=\"/$cache/mws/client/plugin.js?cb=%24tw.preloadTiddler\" crossorigin=\"anonymous\"></script></head><body>\n\
             <script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">[{}]</script></body></html>",
            [
                r#"{"title":"Startseite","text":"Hallo aus MWS"}"#,
                r#"{"title":"$:/DefaultTiddlers","text":"Startseite"}"#,
                r#"{"title":"$:/config/multiwikiclient/recipe","text":"meinwiki"}"#,
                r#"{"title":"$:/state/multiwikiclient/tiddlers/bag","text":"{\"Startseite\":\"inhalt\",\"$:/DefaultTiddlers\":\"basis\"}","type":"application/json"}"#,
            ]
            .join(",\n")
        );
        let menubar = r#"$tw.preloadTiddler({"title":"$:/plugins/tiddlywiki/menubar","plugin-type":"plugin","version":"5.3.8","text":"{\"tiddlers\":{}}"});"#;
        let client = r#"$tw.preloadTiddler({"title":"$:/plugins/mws/client","plugin-type":"plugin","version":"0.1","text":"{\"tiddlers\":{}}"});"#;
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let status = r#"{"bags":[{"bag_name":"inhalt","priority":1},{"bag_name":"basis","priority":2}]}"#;
                let body = if req.url().contains("menubar") {
                    menubar.to_string()
                } else if req.url().contains("client") {
                    client.to_string()
                } else if req.url() == "/recipe/meinwiki/status" {
                    status.to_string()
                } else {
                    page.clone()
                };
                let _ = req.respond(tiny_http::Response::from_string(body));
            }
        });
        let mut r = recipe(&store, "M", &proj, Target { kind: "folder".into(), path: proj.join("mwiki").display().to_string() });
        r.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/wiki/meinwiki"), user: String::new() });
        store.put_recipe(r).unwrap();

        let p = store.web_fetch_as("M", None).unwrap();
        let new: Vec<&str> = p.new.iter().map(|c| c.title.as_str()).collect();
        assert!(new.contains(&"Startseite") && new.contains(&"$:/DefaultTiddlers"), "{new:?}");
        assert!(!new.iter().any(|t| t.contains("multiwikiclient")), "the client's state and config stay out: {new:?}");
        assert_eq!(p.plugins.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["$:/plugins/tiddlywiki/menubar"], "the sync client stays out");
        // Taken over: the preloaded plugin comes from the cached page too.
        store.web_apply("M", &["Startseite".into(), "$:/DefaultTiddlers".into()], &["$:/plugins/tiddlywiki/menubar".into()]).unwrap();
        assert!(store.bag_tiddlers(OWN_PLUGINS).unwrap().contains_key("$:/plugins/tiddlywiki/menubar"));
        // Each tiddler into a mirror of its bag on the server, stacked as there, above lokal.
        assert!(store.bag_tiddlers("mws-inhalt").unwrap().contains_key("Startseite"));
        // MWS bag names may hold "/": the mirror gets a name brausa accepts.
        assert_eq!(mws_bag("editions/mws-docs"), "mws-editions_mws-docs");
        assert!(valid_bag(&mws_bag("a/b\\c:d|e")));
        assert!(store.bag_tiddlers("mws-basis").unwrap().contains_key("$:/DefaultTiddlers"));
        let mut r = store.recipe("M").unwrap();
        r.local = true;
        let r = store.put_recipe(r).unwrap();
        let names = Store::layer_names(&r);
        assert_eq!(&names[names.len() - 4..], [LOCAL.to_string(), "mws-basis".into(), "mws-inhalt".into(), r.bags.last().unwrap().clone()]);
    }

    /// A tiny MultiWikiServer: bag "basis" (read only) below "inhalt" (all writes), an event log.
    #[derive(Default)]
    struct FakeMws {
        seq: u64,
        events: Vec<(u64, String, bool)>,
        tiddlers: BTreeMap<String, (String, Value)>,
    }

    impl FakeMws {
        fn save(&mut self, bag: &str, f: Value) {
            self.seq += 1;
            let t = f["title"].as_str().unwrap().to_string();
            self.events.push((self.seq, t.clone(), true));
            self.tiddlers.insert(t, (bag.into(), f));
        }
        fn delete(&mut self, t: &str) {
            self.seq += 1;
            self.events.push((self.seq, t.into(), false));
            self.tiddlers.remove(t);
        }
    }

    fn fake_mws() -> (u16, std::sync::Arc<std::sync::Mutex<FakeMws>>) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let state = std::sync::Arc::new(std::sync::Mutex::new(FakeMws::default()));
        let st = state.clone();
        std::thread::spawn(move || {
            for mut req in server.incoming_requests() {
                let mut body = String::new();
                let _ = req.as_reader().read_to_string(&mut body);
                let input: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let url = req.url().to_string();
                let mut s = st.lock().unwrap();
                let out = if url == "/wiki/w" {
                    let mut list: Vec<Value> = s.tiddlers.values().map(|(_, f)| f.clone()).collect();
                    let bags: serde_json::Map<String, Value> = s.tiddlers.iter().map(|(t, (b, _))| (t.clone(), json!(b))).collect();
                    list.push(json!({"title": MWS_BAG_INFO, "type": "application/json", "text": Value::Object(bags).to_string()}));
                    list.push(json!({"title": MWS_LAST_SEQ, "text": s.seq.to_string()}));
                    format!("<html><script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">{}</script></html>", serde_json::to_string(&list).unwrap().replace('<', "\\u003C"))
                } else if url == "/recipe/w/status" {
                    json!({"bags": [{"bag_name": "inhalt", "priority": 1}, {"bag_name": "basis", "priority": 2}]}).to_string()
                } else if let Some(since) = url.strip_prefix("/recipe/w/updates?since=") {
                    assert!(req.headers().iter().any(|h| h.field.equiv("Referer")), "referer like the wiki page");
                    let since: u64 = since.parse().unwrap_or(0);
                    let mut last: BTreeMap<String, bool> = BTreeMap::new();
                    for (q, t, save) in &s.events {
                        if *q > since {
                            last.insert(t.clone(), *save);
                        }
                    }
                    json!({"modifications": last.iter().filter(|(_, v)| **v).map(|(k, _)| k).collect::<Vec<_>>(),
                           "deletions": last.iter().filter(|(_, v)| !**v).map(|(k, _)| k).collect::<Vec<_>>(),
                           "lastSeq": s.seq.to_string()}).to_string()
                } else if url == "/recipe/w/batch/read" {
                    let items: Vec<Value> = input["titles"].as_array().unwrap().iter().filter_map(|t| s.tiddlers.get(t.as_str()?)).map(|(b, f)| {
                        let mut f = f.clone();
                        f["revision"] = json!("7");
                        json!({"fields": f, "info": {"readFrom": b}})
                    }).collect();
                    json!([items]).to_string()
                } else if url == "/recipe/w/batch/save" {
                    assert!(req.headers().iter().any(|h| h.field.equiv("X-Requested-With")), "CSRF header");
                    let mut res = vec![];
                    for f in input["tiddlers"].as_array().unwrap() {
                        s.save("inhalt", f.clone());
                        res.push(json!({"title": f["title"], "info": {"writeTo": "inhalt"}, "revision": "9"}));
                    }
                    Value::Array(res).to_string()
                } else if url == "/recipe/w/batch/delete" {
                    for t in input["titles"].as_array().unwrap() {
                        s.delete(t.as_str().unwrap());
                    }
                    "[]".into()
                } else {
                    "?".into()
                };
                drop(s);
                let _ = req.respond(tiny_http::Response::from_string(out));
            }
        });
        (port, state)
    }

    #[test]
    fn syncs_with_a_multiwikiserver_both_ways() {
        let (_t, store, proj) = setup();
        let (port, mws) = fake_mws();
        {
            let mut m = mws.lock().unwrap();
            m.save("basis", json!({"title": "$:/DefaultTiddlers", "text": "Startseite"}));
            m.save("inhalt", json!({"title": "Startseite", "text": "Hallo"}));
            m.save("inhalt", json!({"title": "Notiz", "text": "alt"}));
            m.save("inhalt", json!({"title": "Alt", "text": "kommt weg"}));
        }
        let mut r = recipe(&store, "M", &proj, Target { kind: "folder".into(), path: proj.join("mwiki").display().to_string() });
        r.web = Some(WebLink { url: format!("http://127.0.0.1:{port}/wiki/w"), user: String::new() });
        store.put_recipe(r).unwrap();
        // The first import links the wiki.
        let p = store.web_fetch_as("M", None).unwrap();
        let titles: Vec<String> = p.new.iter().map(|c| c.title.clone()).collect();
        store.web_apply("M", &titles, &[]).unwrap();
        assert!(store.mws_linked("M"));
        let own = store.recipe("M").unwrap().bags.last().unwrap().clone();
        // Nothing changed anywhere: nothing goes either way.
        let rep = store.mws_sync("M", None).unwrap();
        assert!(rep.pulled.is_empty() && rep.pushed.is_empty(), "{rep:?}");

        // Another computer: changed, new, deleted on the server.
        {
            let mut m = mws.lock().unwrap();
            m.save("inhalt", json!({"title": "Startseite", "text": "Hallo von unterwegs"}));
            m.save("inhalt", json!({"title": "Unterwegs", "text": "neu"}));
            m.delete("Alt");
        }
        // Here: a new tiddler in the wiki's own bag, a changed one in the mirror bag, a private one.
        store.put_tiddler(&own, &f(&[("title", "Von brausa"), ("text", "hier geschrieben")])).unwrap();
        store.put_tiddler("mws-inhalt", &f(&[("title", "Notiz"), ("text", "neu hier")])).unwrap();
        store.put_tiddler(&own, &f(&[("title", "Geheim"), ("text", "x"), ("tags", "privat")])).unwrap();
        let rep = store.mws_sync("M", None).unwrap();
        assert_eq!(rep.pulled, ["Startseite", "Unterwegs"]);
        assert_eq!(rep.deleted_here, ["Alt"]);
        assert_eq!(rep.pushed, ["Notiz", "Von brausa"]);
        let inhalt = store.bag_tiddlers("mws-inhalt").unwrap();
        assert_eq!(inhalt["Startseite"].0["text"], "Hallo von unterwegs");
        assert!(inhalt.contains_key("Unterwegs") && !inhalt.contains_key("Alt"));
        // What went up lies in the mirror of the bag the server chose.
        assert!(inhalt.contains_key("Von brausa") && !store.bag_tiddlers(&own).unwrap().contains_key("Von brausa"));
        {
            let m = mws.lock().unwrap();
            assert_eq!(m.tiddlers["Notiz"].1["text"], "neu hier");
            assert!(m.tiddlers.contains_key("Von brausa") && !m.tiddlers.contains_key("Geheim"), "private stays here");
        }
        // Our own saves come back as server changes: nothing to do.
        let rep = store.mws_sync("M", None).unwrap();
        assert!(rep.pulled.is_empty() && rep.pushed.is_empty(), "{rep:?}");

        // Changed on both sides: the local version stays, the server's is kept beside it, nothing goes up.
        mws.lock().unwrap().save("inhalt", json!({"title": "Notiz", "text": "dort geändert"}));
        store.put_tiddler("mws-inhalt", &f(&[("title", "Notiz"), ("text", "hier geändert")])).unwrap();
        let rep = store.mws_sync("M", None).unwrap();
        assert_eq!(rep.conflicts, ["Notiz"]);
        assert!(rep.pushed.is_empty());
        assert_eq!(store.bag_tiddlers("mws-inhalt").unwrap()["Notiz"].0["text"], "hier geändert");
        let copy = store.bag_tiddlers(&own).unwrap().into_keys().find(|t| t.starts_with("Notiz (Server ")).unwrap();
        assert_eq!(mws.lock().unwrap().tiddlers["Notiz"].1["text"], "dort geändert");
        // Resolved by deleting the server copy: the local version goes up.
        store.delete_tiddler(&own, &copy).unwrap();
        let rep = store.mws_sync("M", None).unwrap();
        assert_eq!(rep.pushed, ["Notiz"]);
        assert_eq!(mws.lock().unwrap().tiddlers["Notiz"].1["text"], "hier geändert");
        // Deleted here: deleted there.
        store.delete_tiddler("mws-inhalt", "Unterwegs").unwrap();
        let rep = store.mws_sync("M", None).unwrap();
        assert_eq!(rep.deleted_there, ["Unterwegs"]);
        assert!(!mws.lock().unwrap().tiddlers.contains_key("Unterwegs"));
    }

    #[test]
    fn each_wiki_uses_the_plugins_chosen_for_it() {
        let (t, store, proj) = setup();
        let w = t.path().join("w");
        let r = recipe(&store, "a", &proj, Target { kind: "folder".into(), path: w.display().to_string() });
        let plugin = t.path().join("p.json");
        fs::write(&plugin, r#"[{"title":"$:/plugins/x/eigen","plugin-type":"plugin","version":"1.0","name":"Eigen","description":"Test","text":"{\"tiddlers\":{}}"}]"#).unwrap();
        assert_eq!(store.add_plugin_file(&plugin).unwrap(), "$:/plugins/x/eigen");
        let o = store.plugin_overview().unwrap();
        assert!(o.plugins.iter().any(|p| p.title == "$:/plugins/storephp/chunked-upload" && p.source == "bundled"));
        assert!(o.plugins.iter().any(|p| p.title == "$:/plugins/x/eigen" && p.source == "own"));
        // Without a choice: all bundled ones, no own ones (the wiki has no bag "plugins").
        assert!(o.wikis["a"].contains(&"$:/plugins/lasjoh-toho/pinboard".to_string()) && !o.wikis["a"].contains(&"$:/plugins/x/eigen".to_string()));
        // Own plugin on, Pinboard off: the wiki gets exactly that.
        store.set_wiki_plugin("a", "$:/plugins/x/eigen", true).unwrap();
        store.set_wiki_plugin("a", "$:/plugins/lasjoh-toho/pinboard", false).unwrap();
        let m = store.merged(&store.recipe("a").unwrap()).unwrap();
        assert!(m.contains_key("$:/plugins/x/eigen") && !m.contains_key("$:/plugins/lasjoh-toho/pinboard"));
        assert!(m.contains_key("$:/plugins/flibbles/graph") && m.contains_key("$:/config/markdown/renderWikiText"));
        assert!(!store.bag_tiddlers(OWN_PLUGINS).unwrap().is_empty());
        let _ = r;
        store.remove_own_plugin("$:/plugins/x/eigen").unwrap();
        assert!(!store.plugin_overview().unwrap().plugins.iter().any(|p| p.title == "$:/plugins/x/eigen"));
    }

    #[test]
    fn thousands_of_web_tiddlers_come_over_quickly() {
        let (_t, store, proj) = setup();
        let mut r = recipe(&store, "W", &proj, Target { kind: "folder".into(), path: proj.join("wiki").display().to_string() });
        r.web = Some(WebLink { url: "http://127.0.0.1:9/none".into(), user: String::new() });
        store.put_recipe(r).unwrap();
        let list: Vec<Value> = (0..2500).map(|i| json!({"title": format!("T {i}"), "text": "x".repeat(300), "modified": "20260101000000000"})).collect();
        let store_tag = "<script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">";
        fs::create_dir_all(store.web_cache("W").parent().unwrap()).unwrap();
        fs::write(store.web_cache("W"), format!("<html>{store_tag}{}</script></html>", serde_json::to_string(&list).unwrap())).unwrap();
        let titles: Vec<String> = (0..2500).map(|i| format!("T {i}")).collect();
        let start = std::time::Instant::now();
        assert_eq!(store.web_apply("W", &titles, &[]).unwrap(), 2500);
        let took = start.elapsed();
        assert_eq!(store.bag_tiddlers("web-W").unwrap().len(), 2500);
        assert!(took < std::time::Duration::from_secs(10), "took {took:?}");
        eprintln!("2500 tiddlers applied in {took:?}");
    }

    #[test]
    fn searches_titles_and_texts_in_all_bags() {
        let (_t, store, _) = setup();
        store.put_tiddler("glossar", &f(&[("title", "Kanban"), ("text", "Spalten für den Status einer Karte")])).unwrap();
        let hits = store.search("zoomable", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].bag.as_str(), hits[0].title.as_str()), ("glossar", "ZUI"));
        assert!(hits[0].snippet.contains("Zoomable"));
        assert_eq!(store.search("status karte", 10).len(), 1, "every word must match");
        assert_eq!(store.search("kanban", 10)[0].snippet, "", "a title match has no text snippet");
        assert!(store.search("  ", 10).is_empty());
        store.put_tiddler("glossar", &f(&[("title", "Pinboard"), ("tags", "Glossar"), ("text", "")])).unwrap();
        assert_eq!(store.search("glossar", 10)[0].title, "Pinboard", "tags count too");
    }

    #[test]
    fn dropped_snippets_go_into_the_wiki_bag_under_a_free_title() {
        let (t, store, proj) = setup();
        recipe(&store, "Uni", &proj, Target { kind: "folder".into(), path: t.path().join("out").to_string_lossy().to_string() });
        let first = store.add_to_wiki("Uni", f(&[("title", "Zitat [1]"), ("text", "eins")])).unwrap();
        let second = store.add_to_wiki("Uni", f(&[("title", "Zitat [1]"), ("text", "zwei")])).unwrap();
        assert_eq!((first.as_str(), second.as_str()), ("Zitat 1", "Zitat 1 2"));
        let own = store.recipe("Uni").unwrap().bags.last().cloned().unwrap();
        let bag = store.bag_tiddlers(&own).unwrap();
        assert_eq!(bag["Zitat 1 2"].0["text"], "zwei");
        assert_eq!(bag["Zitat 1"].0["modified"].len(), 17, "TiddlyWiki date");
    }

    #[test]
    fn todos_are_listed_ticked_off_and_deleted_in_the_bag_they_live_in() {
        let (t, store, proj) = setup();
        let mut r = recipe(&store, "Todo", &proj, Target { kind: "folder".into(), path: t.path().join("todo").to_string_lossy().to_string() });
        let own = r.bags.last().cloned().unwrap();
        // One came from the phone (a MultiWikiServer bag below the own bag).
        store.ensure_web_bag(&mut r, "mws-handy", "Todo").unwrap();
        store.put_tiddler("mws-handy", &f(&[("title", "Vom Handy"), ("tags", "Todo"), ("text", "")])).unwrap();
        let mine = store.add_to_wiki("Todo", f(&[("title", "Brot kaufen"), ("tags", "Todo"), ("source", "https://example.org/")])).unwrap();
        store.add_to_wiki("Todo", f(&[("title", "Keine Aufgabe"), ("tags", "Notiz")])).unwrap();
        store.put_tiddler("glossar", &f(&[("title", "Geteilt"), ("tags", "[[Todo]] x"), ("text", "")])).unwrap();
        let mut titles: Vec<String> = store.tagged("Todo", "Todo").unwrap().into_iter().map(|(f, _)| f["title"].clone()).collect();
        titles.sort();
        assert_eq!(titles, ["Brot kaufen", "Geteilt", "Vom Handy"]);

        // Ticked off: stays in its bag.
        let mut done = store.tagged("Todo", "Todo").unwrap().into_iter().find(|(f, _)| f["title"] == "Vom Handy").unwrap().0;
        done.insert("tags".into(), "Todo erledigt".into());
        store.update_in_wiki("Todo", done).unwrap();
        assert_eq!(store.bag_tiddlers("mws-handy").unwrap()["Vom Handy"].0["tags"], "Todo erledigt");
        assert!(!store.bag_tiddlers(&own).unwrap().contains_key("Vom Handy"));
        // A read-only shared bag is not written: the change goes into the own bag on top.
        store.put_bag(&BagInfo { name: "glossar".into(), readonly: true, ..Default::default() }).unwrap();
        let mut shared = f(&[("title", "Geteilt"), ("tags", "Todo erledigt"), ("text", "")]);
        shared.insert("x".into(), "y".into());
        store.update_in_wiki("Todo", shared).unwrap();
        assert_eq!(store.bag_tiddlers(&own).unwrap()["Geteilt"].0["tags"], "Todo erledigt");

        assert!(store.delete_from_wiki("Todo", &mine).unwrap());
        assert!(store.delete_from_wiki("Todo", "Vom Handy").unwrap());
        assert!(!store.delete_from_wiki("Todo", "Geteilt").unwrap(), "the shared copy still shows");
        let left: Vec<String> = store.tagged("Todo", "Todo").unwrap().into_iter().map(|(f, _)| f["title"].clone()).collect();
        assert_eq!(left, ["Geteilt"]);
    }

    fn recipe(store: &Store, name: &str, proj: &Path, target: Target) -> Recipe {
        store
            .put_recipe(Recipe {
                name: name.into(),
                description: String::new(),
                bags: vec!["glossar".into(), format!("@map:{}|m_1", proj.display())],
                target,
                last_sync: None,
                plugins: true,
                local: false,
                kept: vec![],
                web: None,
                web_bags: None,
                plugin_set: None,
                save_mode: None,
            })
            .unwrap()
    }

    #[test]
    fn a_missing_map_does_not_stop_the_sync() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        store.put_recipe(recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() })).unwrap();
        store.sync("a").unwrap();
        assert!(read_tiddler_dir(&wa.join("tiddlers")).contains_key("Idee"));

        // The map file is gone (project folder renamed): the sync still runs, the cards stay.
        let map = maps::file(&proj, "m_1").unwrap();
        let away = t.path().join("m_1.json");
        fs::rename(&map, &away).unwrap();
        fs::write(wa.join("tiddlers/Neu.tid"), "title: Neu\n\nhallo").unwrap();
        let rep = store.sync("a").unwrap();
        assert_eq!(rep.warnings.len(), 1, "{:?}", rep.warnings);
        assert!(store.bag_tiddlers("wiki-a").unwrap().contains_key("Neu"));
        assert!(read_tiddler_dir(&wa.join("tiddlers")).contains_key("Idee"), "the map's cards are kept");
        assert!(store.recipes()[0].bags.iter().any(|b| b.starts_with(MAP_BAG)), "the map stays in the wiki");

        // Back again, it syncs as before.
        fs::rename(&away, &map).unwrap();
        let rep = store.sync("a").unwrap();
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
        assert!(read_tiddler_dir(&wa.join("tiddlers")).contains_key("Idee"));
    }

    #[test]
    fn bag_lokal_holds_file_links_and_private_notes() {
        let (t, store, proj) = setup();
        crate::i18n::set("de");
        let doc = proj.join("Bericht 2026.pdf");
        fs::write(&doc, b"%PDF").unwrap();
        maps::save(&proj, &json!({"id": "m_1", "title": "Plan", "roots": ["c_a"], "links": [],
            "cards": {"c_a": {"id": "c_a", "title": "Idee", "text": "", "x": 0, "y": 0, "parent": null, "children": [],
                              "refs": [{"kind": "file", "path": doc.display().to_string()}]}}}))
        .unwrap();
        let wa = t.path().join("wiki-a");
        let mut r = recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        r.local = true;
        store.put_recipe(r).unwrap();

        // Layer order: plugins, shared bags and maps, lokal, the wiki's own bag on top.
        let names: Vec<String> = store.layers("a").unwrap().into_iter().map(|(b, _)| b).collect();
        assert_eq!(names.first().unwrap(), PLUGINS);
        assert_eq!(&names[names.len() - 2..], [LOCAL.to_string(), "wiki-a".to_string()]);

        store.sync("a").unwrap();
        // One tiddler per linked file, pointing at the file on this computer.
        let link = store.bag_tiddlers(LOCAL).unwrap().into_values().map(|(f, _)| f).find(|f| f.contains_key(GENERATED)).unwrap();
        assert_eq!(link["title"], "Bericht 2026.pdf");
        assert!(link["_canonical_uri"].starts_with("file://") && link["_canonical_uri"].ends_with("Bericht%202026.pdf"), "{link:?}");
        assert_eq!(link["type"], "application/pdf");
        assert!(read_tiddler_dir(&wa.join("tiddlers")).contains_key("Bericht 2026.pdf"));

        // Notes tagged privat (or lokal) go to the bag lokal, others to the wiki's own bag.
        fs::write(wa.join("tiddlers/Geheim.tid"), "tags: [[Privat]] idee\ntitle: Geheim\n\nnoch nicht veröffentlichen").unwrap();
        fs::write(wa.join("tiddlers/Offen.tid"), "title: Offen\n\nfür alle").unwrap();
        store.sync("a").unwrap();
        assert!(store.bag_tiddlers(LOCAL).unwrap().contains_key("Geheim"));
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key("Geheim"));
        assert!(store.bag_tiddlers("wiki-a").unwrap().contains_key("Offen"));
        // Edited again without the tag, it stays where it lives.
        fs::write(wa.join("tiddlers/Geheim.tid"), "title: Geheim\n\ngeändert").unwrap();
        store.sync("a").unwrap();
        assert_eq!(store.bag_tiddlers(LOCAL).unwrap()["Geheim"].0["text"], "geändert");
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key("Geheim"));

        // Without the link on the map, the generated tiddler goes again.
        maps::save(&proj, &json!({"id": "m_1", "title": "Plan", "roots": ["c_a"], "links": [],
            "cards": {"c_a": {"id": "c_a", "title": "Idee", "text": "", "x": 0, "y": 0, "parent": null, "children": []}}}))
        .unwrap();
        store.sync("a").unwrap();
        assert!(!store.bag_tiddlers(LOCAL).unwrap().contains_key("Bericht 2026.pdf"));

        // A wiki can leave lokal out (e.g. one meant for publishing).
        let wb = t.path().join("wiki-b");
        recipe(&store, "b", &proj, Target { kind: "folder".into(), path: wb.display().to_string() });
        store.sync("b").unwrap();
        assert!(!read_tiddler_dir(&wb.join("tiddlers")).contains_key("Geheim"));
    }

    #[test]
    fn wiki_edits_overlay_shared_bags_until_resolved() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        let wb = t.path().join("wiki-b");
        let ra = recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        recipe(&store, "b", &proj, Target { kind: "folder".into(), path: wb.display().to_string() });
        assert_eq!(ra.bags.last().unwrap(), "wiki-a"); // own writable bag on top

        store.sync("a").unwrap();
        store.sync("b").unwrap();
        assert!(wa.join("tiddlywiki.info").exists());
        assert!(wa.join("tiddlers/ZUI.tid").exists());
        assert!(wa.join("tiddlers/Idee.tid").exists());
        // The bundled plugins are in every wiki.
        let wiki_a = read_tiddler_dir(&wa.join("tiddlers"));
        for p in ["$:/plugins/flibbles/graph", "$:/plugins/lasjoh-toho/pinboard", "$:/plugins/lasjoh-toho/kanban", "$:/plugins/tiddlywiki/markdown"] {
            assert!(wiki_a.contains_key(p), "{p} missing");
        }

        // In wiki A: edit the shared glossary entry, rename and edit the card, add a new tiddler.
        fs::write(wa.join("tiddlers/ZUI.tid"), "title: ZUI\n\nZoomable User Interface").unwrap();
        fs::remove_file(wa.join("tiddlers/Idee.tid")).unwrap();
        fs::write(wa.join("tiddlers/Kernidee.tid"), "brausa-id: c_a\nbrausa-map: m_1\nmodified: 20261017120000000\ntitle: Kernidee\n\nneu").unwrap();
        fs::write(wa.join("tiddlers/Neu.tid"), "title: Neu\n\nnur in A").unwrap();
        fs::write(wa.join("tiddlers/$__StoryList.tid"), "title: $:/StoryList\nlist: Neu\n\n").unwrap();
        let rep = store.sync("a").unwrap();
        assert!(rep.conflicts.is_empty(), "{rep:?}");
        assert_eq!(rep.maps.len(), 1);

        // Like the MultiWikiServer: the shared entry is only overlaid in A's own bag.
        assert_eq!(store.bag_tiddlers("glossar").unwrap()["ZUI"].0["text"], "Zoomable UI");
        assert_eq!(store.bag_tiddlers("wiki-a").unwrap()["ZUI"].0["text"], "Zoomable User Interface");
        // Cards still go back into the map; state tiddlers are ignored.
        let m = maps::load(&proj, "m_1").unwrap();
        assert_eq!(m["cards"]["c_a"]["title"], "Kernidee");
        assert_eq!(m["cards"]["c_a"]["text"], "neu");
        assert!(store.bag_tiddlers("wiki-a").unwrap().contains_key("Neu"));
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key("$:/StoryList"));
        assert!(fs::read_to_string(wa.join("tiddlers/Kernidee.tid")).unwrap().contains("modified: 20261017120000000"));

        store.sync("b").unwrap();
        assert!(fs::read_to_string(wb.join("tiddlers/ZUI.tid")).unwrap().contains("Zoomable UI"));
        assert!(read_tiddler_dir(&wb.join("tiddlers")).contains_key("Kernidee"));
        assert!(!wb.join("tiddlers/Neu.tid").exists());

        // B overlays the same entry differently.
        fs::write(wb.join("tiddlers/ZUI.tid"), "title: ZUI\n\nAus B").unwrap();
        store.sync("b").unwrap();
        let ov = store.overlays().unwrap();
        assert_eq!(ov.len(), 1, "{ov:?}");
        assert_eq!((ov[0].title.as_str(), ov[0].bag.as_str(), ov[0].variants.len()), ("ZUI", "glossar", 2));

        // Promote A's version for everyone: the shared bag changes, both overlays go.
        store.resolve_overlay("ZUI", "glossar", Resolve::Promote { recipe: "a".into(), all: true }).unwrap();
        assert_eq!(store.bag_tiddlers("glossar").unwrap()["ZUI"].0["text"], "Zoomable User Interface");
        assert!(store.overlays().unwrap().is_empty());
        store.sync("b").unwrap();
        assert!(fs::read_to_string(wb.join("tiddlers/ZUI.tid")).unwrap().contains("Zoomable User Interface"));

        // Keep marks a deliberate variant; discard drops it and the wiki gets the shared text back.
        fs::write(wb.join("tiddlers/ZUI.tid"), "title: ZUI\n\nNur in B so").unwrap();
        store.sync("b").unwrap();
        store.resolve_overlay("ZUI", "glossar", Resolve::Keep { recipe: "b".into(), keep: true }).unwrap();
        assert!(store.overlays().unwrap()[0].variants[0].kept);
        store.resolve_overlay("ZUI", "glossar", Resolve::Discard { recipe: "b".into() }).unwrap();
        store.sync("b").unwrap();
        assert!(fs::read_to_string(wb.join("tiddlers/ZUI.tid")).unwrap().contains("Zoomable User Interface"));

        // Merge: hand-written text for the shared tiddler.
        fs::write(wa.join("tiddlers/ZUI.tid"), "title: ZUI\n\nA2").unwrap();
        store.sync("a").unwrap();
        store.resolve_overlay("ZUI", "glossar", Resolve::Merge { text: "A2 und B".into() }).unwrap();
        assert_eq!(store.bag_tiddlers("glossar").unwrap()["ZUI"].0["text"], "A2 und B");
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key("ZUI"));

        // Deleting a shared tiddler in a wiki does not delete it for everyone.
        store.sync("a").unwrap();
        fs::remove_file(wa.join("tiddlers/ZUI.tid")).unwrap();
        let rep = store.sync("a").unwrap();
        assert!(rep.deleted.is_empty() && rep.warnings.len() == 1, "{rep:?}");
        assert!(wa.join("tiddlers/ZUI.tid").exists());
        // Deleting the wiki's own tiddler deletes it in its bag.
        fs::remove_file(wa.join("tiddlers/Neu.tid")).unwrap();
        assert_eq!(store.sync("a").unwrap().deleted, ["Neu"]);
    }

    #[test]
    fn edit_mode_shows_bags_and_saves_into_the_chosen_one() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        let r = recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        store.sync("a").unwrap();
        // The info layer: where each tiddler comes from, where it can be saved to, the edit-mode line.
        let wiki = read_tiddler_dir(&wa.join("tiddlers"));
        let bags: Value = serde_json::from_str(&wiki["$:/brausa/bags"].0["text"]).unwrap();
        assert_eq!(bags["ZUI"], "glossar");
        assert_eq!(bags["Idee"], "[[Map Plan]]");
        assert_eq!(parse_list(&wiki["$:/brausa/writable"].0["list"]), ["glossar", "wiki-a"]);
        assert!(wiki["$:/brausa/ui/EditTemplate/bag"].0["tags"].contains("$:/tags/EditTemplate"));
        // A new tiddler saved to the shared bag instead of the wiki's own one; the choice is not stored.
        fs::write(wa.join("tiddlers/Begriff.tid"), "brausa-bag: glossar\ntitle: Begriff\n\nfür alle").unwrap();
        store.sync("a").unwrap();
        let g = store.bag_tiddlers("glossar").unwrap();
        assert_eq!(g["Begriff"].0["text"], "für alle");
        assert!(!g["Begriff"].0.contains_key(SAVE_TO));
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key("Begriff"));
        // The edit-mode line now names the shared bag.
        let wiki = read_tiddler_dir(&wa.join("tiddlers"));
        let bags: Value = serde_json::from_str(&wiki["$:/brausa/bags"].0["text"]).unwrap();
        assert_eq!(bags["Begriff"], "glossar");
        // Maps (cards, snippets), lokal and the info layer stay off the web unless chosen.
        assert!(r.to_web("glossar") && r.to_web("wiki-a") && r.to_web(PLUGINS));
        assert!(!r.to_web(LOCAL) && !r.to_web(&r.bags[1]) && !r.to_web(INFO));
        let chosen = Recipe { web_bags: Some(vec![r.bags[1].clone()]), ..r.clone() };
        assert!(chosen.to_web(&r.bags[1]) && !chosen.to_web("glossar"));
    }

    #[test]
    fn map_cards_kept_in_a_bag_show_there_and_move_in_edit_mode() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        let r = recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        let mut m = maps::load(&proj, "m_1").unwrap();
        let id = m["cards"].as_object().unwrap().iter().find(|(_, c)| c["title"] == "Idee").map(|(k, _)| k.clone()).unwrap();
        m["cards"][&id]["bag"] = json!("glossar");
        maps::save(&proj, &m).unwrap();
        // The card is in the bag glossar now (and goes to the web with it).
        let merged = store.merged(&r).unwrap();
        assert_eq!(merged["Idee"].1, "glossar");
        assert!(r.to_web(&merged["Idee"].1));
        store.sync("a").unwrap();
        let wiki = read_tiddler_dir(&wa.join("tiddlers"));
        let bags: Value = serde_json::from_str(&wiki["$:/brausa/bags"].0["text"]).unwrap();
        assert_eq!(bags["Idee"], "glossar");
        // "Save to" the default in the wiki: back in the map's own bag; the card file is not touched.
        let mut f = wiki["Idee"].0.clone();
        f.remove(SAVE_TO);
        write_tiddler(&wa.join("tiddlers"), Some(wiki["Idee"].1.clone()), &f).unwrap();
        store.sync("a").unwrap();
        assert!(maps::load(&proj, "m_1").unwrap()["cards"][&id]["bag"].is_null());
        assert!(!store.bag_tiddlers("glossar").unwrap().contains_key("Idee"));
        assert!(store.merged(&r).unwrap()["Idee"].1.starts_with(MAP_BAG));
    }

    #[test]
    fn folder_wiki_opens_in_the_bundled_tiddlywiki_and_saves_back() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        store.sync("a").unwrap();
        let view = store.view("a").unwrap();
        let html = fs::read_to_string(&view).unwrap();
        let shown = tiddlers_in(&html).unwrap();
        assert!(shown.contains_key("$:/core") && shown.contains_key("ZUI") && shown.contains_key("Idee"));
        // Meanwhile a new tiddler arrives in the folder (a sync): saving the view must not delete it.
        fs::write(wa.join("tiddlers/Neu.tid"), "title: Neu\n\nvom Abgleich").unwrap();
        // In the view: one tiddler edited, one added, one deleted; a draft and state stay out.
        let mut list: Vec<Fields> = shown.values().filter(|f| f["title"] != "Idee").cloned().collect();
        list.iter_mut().find(|f| f["title"] == "ZUI").unwrap().insert("text".into(), "geändert".into());
        for (title, extra) in [("Eigen", None), ("Draft of 'Eigen'", Some("Eigen")), ("$:/state/x", None), ("$:/isEncrypted", None)] {
            let mut f: Fields = [("title".to_string(), title.to_string()), ("text".to_string(), "x".to_string())].into();
            if let Some(d) = extra {
                f.insert("draft.of".into(), d.into());
            }
            list.push(f);
        }
        let html = format!("<html><script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">{}</script></html>", serde_json::to_string(&list).unwrap().replace('<', "\\u003C"));
        fs::write(&view, html).unwrap();
        assert_eq!(store.saved_view(&view).unwrap().as_deref(), Some("a"));
        let folder = read_tiddler_dir(&wa.join("tiddlers"));
        assert_eq!(folder["ZUI"].0["text"], "geändert");
        assert!(folder.contains_key("Eigen") && folder.contains_key("Neu"));
        assert!(!folder.contains_key("Idee") && !folder.contains_key("Draft of 'Eigen'") && !folder.contains_key("$:/state/x") && !folder.contains_key("$:/isEncrypted"));
        // Any other page saving itself is not a wiki view.
        assert_eq!(store.saved_view(&proj).unwrap(), None);
    }

    #[test]
    fn where_the_wiki_saves_is_chosen_in_its_control_panel() {
        let (t, store, proj) = setup();
        let wa = t.path().join("wiki-a");
        recipe(&store, "a", &proj, Target { kind: "folder".into(), path: wa.display().to_string() });
        store.sync("a").unwrap();
        let wiki = read_tiddler_dir(&wa.join("tiddlers"));
        assert_eq!(wiki[SAVE_MODE].0["text"], "local");
        assert!(wiki["$:/brausa/ui/ControlPanel/Saving"].0["tags"].contains("$:/tags/ControlPanel/Saving"));
        // Chosen in the wiki: brausa takes it over; it is no tiddler of a bag.
        fs::write(&wiki[SAVE_MODE].1, format!("title: {SAVE_MODE}\n\nboth")).unwrap();
        let rep = store.sync("a").unwrap();
        assert_eq!(rep.save_mode.as_deref(), Some("both"));
        assert_eq!(store.recipe("a").unwrap().save_mode.as_deref(), Some("both"));
        assert!(!store.bag_tiddlers("wiki-a").unwrap().contains_key(SAVE_MODE));
        assert_eq!(read_tiddler_dir(&wa.join("tiddlers"))[SAVE_MODE].0["text"], "both");
    }

    #[test]
    fn read_only_bags_can_not_take_promotions() {
        let (t, store, proj) = setup();
        store.put_bag(&BagInfo { name: "glossar".into(), readonly: true, ..Default::default() }).unwrap();
        let w = t.path().join("w");
        recipe(&store, "a", &proj, Target { kind: "folder".into(), path: w.display().to_string() });
        store.sync("a").unwrap();
        fs::write(w.join("tiddlers/ZUI.tid"), "title: ZUI\n\nanders").unwrap();
        store.sync("a").unwrap();
        assert!(store.resolve_overlay("ZUI", "glossar", Resolve::Promote { recipe: "a".into(), all: false }).is_err());
        store.resolve_overlay("ZUI", "glossar", Resolve::Discard { recipe: "a".into() }).unwrap();
        assert!(store.overlays().unwrap().is_empty());
    }

    #[test]
    fn single_file_wiki_keeps_its_own_tiddlers_and_makes_backups() {
        let (t, store, proj) = setup();
        let file = t.path().join("wiki.html");
        let core = r#"{"title":"$:/core","plugin-type":"plugin","text":"{}"}"#;
        fs::write(
            &file,
            format!("<html><body><script class=\"tiddlywiki-tiddler-store\" type=\"application/json\">[{core},{{\"title\":\"Eigenes\",\"text\":\"bleibt <b>\"}}]</script></body></html>"),
        )
        .unwrap();
        recipe(&store, "einzel", &proj, Target { kind: "file".into(), path: file.display().to_string() });
        store.sync("einzel").unwrap();
        let html = fs::read_to_string(&file).unwrap();
        assert!(!html.contains("bleibt <b>"), "< must be escaped inside the script block");
        let wiki = read_wiki(&Target { kind: "file".into(), path: file.display().to_string() }).unwrap();
        assert_eq!(wiki["Eigenes"].0["text"], "bleibt <b>");
        assert!(wiki.contains_key("$:/core"));
        assert!(wiki.contains_key("ZUI") && wiki.contains_key("Idee"));
        assert!(wiki.contains_key("$:/plugins/lasjoh-toho/pinboard"));
        assert_eq!(fs::read_dir(t.path().join(".backups")).unwrap().count(), 1);

        // An edit saved by the wiki comes back; the plugin is never imported.
        let html = html.replace("Zoomable UI", "Zoomen!");
        fs::write(&file, html).unwrap();
        let rep = store.sync("einzel").unwrap();
        assert_eq!(rep.pulled, ["ZUI"]);
        assert_eq!(store.bag_tiddlers("wiki-einzel").unwrap()["ZUI"].0["text"], "Zoomen!");
        assert!(!store.bag_tiddlers("wiki-einzel").unwrap().contains_key("$:/core"));
    }
}

/// brausa's info layer: `$:/brausa/bags` (title → the bags holding it, lowest first),
/// `$:/brausa/writable` (bags a tiddler can be saved to) and the edit-mode line.
fn info_tiddlers(bags_of: &BTreeMap<String, Vec<String>>, writable: &[String], default: &str, save_mode: &str, has_web: bool) -> Vec<Fields> {
    let index: serde_json::Map<String, Value> =
        bags_of.iter().filter(|(t, _)| !t.starts_with("$:/brausa/")).map(|(t, b)| (t.clone(), Value::String(stringify_list(b)))).collect();
    let f = |pairs: &[(&str, &str)]| -> Fields { pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
    let (bag, also, save, new, std) = (
        crate::tr!("Bag", "Bag"),
        crate::tr!("auch in", "also in"),
        crate::tr!("Speichern in", "Save to"),
        crate::tr!("Neuer Tiddler", "New tiddler"),
        crate::tr!("Standard", "Default"),
    );
    let template = format!(
        r#"\whitespace trim
<$let brausaTitle={{{{{{ [{{!!draft.of}}] ~[{{!!title}}] }}}}}} brausaBags={{{{{{ [{{$:/brausa/bags}}jsonget<brausaTitle>] }}}}}}>
<div class="brausa-bag" style="font-size:.85em;opacity:.8;margin:.3em 0;">
<%if [<brausaBags>!is[blank]] %>
{bag}: <$list filter="[enlist<brausaBags>last[]]" variable="b"><code><$text text=<<b>>/></code></$list>
<%if [enlist<brausaBags>count[]compare:number:gt[1]] %> · {also}: <$list filter="[enlist<brausaBags>butlast[]]" variable="b" join=", "><code><$text text=<<b>>/></code></$list><%endif%>
<%else%>{new}<%endif%>
 · {save}: <$select field="brausa-bag" default=""><option value="">{std} ({default})</option><$list filter="[enlist{{$:/brausa/writable!!list}}]" variable="b"><option value=<<b>>><$text text=<<b>>/></option></$list></$select>
</div>
</$let>"#
    );
    vec![
        f(&[("title", "$:/brausa/bags"), ("type", "application/json"), ("text", &serde_json::to_string(&index).unwrap_or_default())]),
        f(&[("title", "$:/brausa/writable"), ("list", &stringify_list(writable)), ("text", "")]),
        f(&[("title", "$:/brausa/ui/EditTemplate/bag"), ("tags", "$:/tags/EditTemplate"), ("list-after", "$:/core/ui/EditTemplate/title"), ("text", &template)]),
        f(&[("title", SAVE_MODE), ("text", save_mode)]),
        f(&[("title", "$:/brausa/ui/ControlPanel/Saving"), ("tags", "$:/tags/ControlPanel/Saving"), ("caption", "brausa"), ("text", &save_panel(has_web))]),
    ]
}

/// The tab "brausa" under control panel → Saving: where this wiki saves.
fn save_panel(has_web: bool) -> String {
    let (title, local, both, url, note, no_web) = (
        crate::tr!("Speichern dieses Wikis in brausa", "Saving this wiki in brausa"),
        crate::tr!("Nur lokal (auf diesem Rechner)", "Local only (on this computer)"),
        crate::tr!("Lokal und parallel im Web (an die Webadresse des Wikis)", "Local and in parallel on the web (to the wiki's web address)"),
        crate::tr!("In der URL: das Wiki direkt unter seiner Webadresse öffnen, es speichert dort selbst", "In the URL: open the wiki right at its web address, it saves there itself"),
        crate::tr!("Gilt ab dem nächsten Speichern; brausa übernimmt die Einstellung beim Abgleich.", "Applies from the next save; brausa takes the setting over when syncing."),
        crate::tr!("Für „im Web“ und „in der URL“ braucht das Wiki in brausa eine Webadresse (Wiki bearbeiten).", "“On the web” and “in the URL” need a web address for the wiki in brausa (edit wiki)."),
    );
    format!(
        "\\whitespace trim\n!! {title}\n\n<$radio tiddler=\"{SAVE_MODE}\" value=\"local\"> {local}</$radio>\n\n<$radio tiddler=\"{SAVE_MODE}\" value=\"both\"> {both}</$radio>\n\n<$radio tiddler=\"{SAVE_MODE}\" value=\"url\"> {url}</$radio>\n\n//{note}//{}",
        if has_web { String::new() } else { format!("\n\n//{no_web}//") }
    )
}
