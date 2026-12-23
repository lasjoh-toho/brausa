import type { SmartFolder } from '../core/smart';
import type { Entry, Geo, MetaPatch, TransferMode } from '../core/types';
import type { NoteCard, ProjectMap } from '../core/map';

export interface OsDrag {
  type: 'enter' | 'over' | 'drop' | 'leave';
  paths: string[];
  x: number;
  y: number;
}

/** Stream reads at most this many files. */
export const WALK_LIMIT = 20000;

export interface WalkOptions {
  maxDepth?: number;
  includeHidden?: boolean;
  /** Stop after this many files (protects against walking $HOME by accident). */
  limit?: number;
  /** Only files with these extensions (lower case). */
  exts?: string[];
}

export interface MediaInfo {
  path: string;
  geo: Geo | null;
  taken: number | null;
}

/** A project folder with its own index, or summary numbers for the overview. */
export interface LibraryInfo {
  id: string;
  name: string;
  root: string | null;
  /** Files carrying metadata. */
  files: number;
  /** Files whose metadata waits for the file to come back. */
  orphans: number;
}

export interface WebBounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What a tab's webview is made with (see web.rs). */
export interface WebSetup {
  adblock: boolean;
  hidden: Record<string, string[]>;
  space: string;
}

export type WebEvent =
  | { kind: 'nav'; tab: number; url: string; loading: boolean }
  | { kind: 'title'; tab: number; title: string }
  /** The user hid an element on a site (see webhide.js). */
  | { kind: 'hide'; site: string; selector: string }
  /** ⌘K in the page: the tab list. */
  | { kind: 'tabs' }
  | { kind: 'download'; url: string; path: string | null; success: boolean }
  /** A page saved itself (a TiddlyWiki); `wiki`: the folder wiki it showed. */
  | { kind: 'saved'; path: string; wiki: string | null; error: string | null }
  /** A link asked for a new window (target="_blank", window.open): it opens as a tab. */
  | { kind: 'newtab'; url: string }
  | { kind: 'fullscreen' };

/** A project: a named collection of files and folders from anywhere (not a folder). */
export interface ProjectInfo {
  id: string;
  name: string;
  color: string | null;
  /** Index ids of single files (they follow the file when it moves). */
  files: string[];
  /** Folders whose whole content belongs to the project. */
  folders: string[];
  /** Where the project's maps live (pass to listMaps & co.). */
  root: string;
}

export interface MapInfo {
  id: string;
  title: string;
  updated: string | null;
}

/** TiddlyWiki bag (MultiWikiServer model): a named set of tiddlers. */
export interface WikiBag {
  name: string;
  description: string;
  readonly: boolean;
  /** Not offered when a new wiki is put together. */
  hidden?: boolean;
  tiddlers: number;
}

/** A tiddler found by the search across all bags. */
export interface WikiHit {
  bag: string;
  title: string;
  snippet: string;
}

/** A wiki = ordered list of bags (later wins) synced with a wiki folder or single-file wiki. */
export interface WikiRecipe {
  name: string;
  description: string;
  /** `@map:<root>|<mapId>` uses a project map as bag. */
  bags: string[];
  target: { kind: 'folder' | 'file'; path: string };
  lastSync?: string | null;
  /** Put brausa's bundled plugins (Markdown, tw5-graph, Pinboard, Kanban) into the wiki. */
  plugins: boolean;
  /** Include the shared bag „lokal“ (file links to this computer, notes tagged lokal/privat) right below the wiki's own bag. */
  local: boolean;
  /** Overlays kept on purpose as this wiki's own variant. */
  kept?: string[];
  /** The same wiki as a single file on the web. */
  web?: { url: string; user: string } | null;
  /** The bags uploaded to the web; unset: all but the maps (cards, snippets) and „lokal“. */
  webBags?: string[] | null;
  /** The plugins in this wiki, chosen in the plugin overview; unset: all bundled ones (if `plugins`). */
  pluginSet?: string[] | null;
  /** Where the wiki saves: here only, here and on to its web address, or at its web address itself. Unset: "both" for a wiki linked to a MultiWikiServer, else "local". */
  saveMode?: 'local' | 'both' | 'url' | null;
}

/** What an upload to the web did. */
export interface WebUploadReport {
  /** Tiddlers sent. */
  sent: number;
  /** Only the changes went up (store.php 2.2); what others saved stayed. */
  merged: boolean;
  /** Saved on the web by others in the meantime; now in the web copy. */
  pulled: string[];
  /** Changed here and there at once: the web keeps its version, ours lies next to it under these titles. */
  conflicts: string[];
}

/** A tiddler that is new or different in the web version. */
export interface WebChange {
  title: string;
  webModified: string | null;
  localModified: string | null;
  /** The web version is new or newer: taken over unless unticked. */
  newer: boolean;
}

/** A plugin brausa has. */
export interface PluginInfo {
  title: string;
  name: string;
  version: string;
  description: string;
  /** plugin, theme or language. */
  kind: string;
  /** Comes with brausa, or taken from a web wiki / added. */
  source: 'bundled' | 'own';
}

export interface PluginOverview {
  plugins: PluginInfo[];
  /** Wiki → the plugins it uses. */
  wikis: Record<string, string[]>;
}

/** What a sync with a MultiWikiServer wiki did. */
export interface MwsReport {
  pulled: string[];
  pushed: string[];
  deletedHere: string[];
  deletedThere: string[];
  /** Changed on both sides: the server's version lies beside the local one as "<title> (Server …)". */
  conflicts: string[];
}

/** What the web version of a wiki brings. */
export interface WebPreview {
  new: WebChange[];
  changed: WebChange[];
  plugins: { title: string; version: string; have: boolean }[];
  hasPassword: boolean;
}

export type TiddlerFields = Record<string, string>;

/** One layer of a wiki: `@plugins` (built-in), real bags, `lokal`, `@map:…`, the wiki's own bag on top. */
export interface WikiLayer {
  bag: string;
  titles: string[];
}

/** A shared tiddler that wikis cover with their own version (MultiWikiServer-style overlay). */
export interface WikiOverlay {
  title: string;
  bag: string;
  base: TiddlerFields;
  variants: { recipe: string; fields: TiddlerFields; identical: boolean; kept: boolean }[];
}

export type OverlayResolution =
  | { action: 'promote'; recipe: string; all: boolean }
  | { action: 'merge'; text: string }
  | { action: 'discard'; recipe: string }
  | { action: 'keep'; recipe: string; keep: boolean };

export interface WikiSyncReport {
  pulled: string[];
  conflicts: string[];
  deleted: string[];
  pushed: number;
  maps: [string, string][];
  warnings: string[];
  /** Where the wiki saves, chosen anew in its control panel. */
  saveMode?: 'local' | 'both' | 'url';
}

/** What a background reconcile changed. */
export interface IndexReport {
  relinked: [string, string][];
  orphaned: string[];
  restored: number;
  updated: number;
  purged: number;
  imported: number;
}

export interface TransferResult {
  /** old path → new path */
  moved: Record<string, string>;
  errors: { path: string; message: string }[];
}

/**
 * Everything the UI needs from the platform. Implemented by the Rust core via
 * Tauri, and by an in-memory demo for development in a plain browser.
 */
export interface Backend {
  readonly name: 'tauri' | 'demo';
  homeDir(): Promise<string>;
  /** Places shown in the sidebar (home, desktop, pictures, …). */
  places(): Promise<{ name: string; path: string }[]>;
  /** Mounted drives other than the system disk (USB sticks, memory cards, network shares). */
  volumes(): Promise<{ name: string; path: string }[]>;
  /** Files and folders whose name contains `text`, below each root (`more`: stopped early). */
  findNames(roots: string[], text: string, opts?: { includeHidden?: boolean; limit?: number }): Promise<{ entries: Entry[]; more: boolean }>;
  /** Documents below `roots` whose text (PDFs, Office files, text) holds all `words`; each entry carries its `hit`. */
  findContent(roots: string[], words: string[], opts?: { includeHidden?: boolean; limit?: number }): Promise<{ entries: Entry[]; more: boolean }>;
  listDir(path: string, opts?: { includeHidden?: boolean }): Promise<Entry[]>;
  /** Flattened recursive listing of files below root; `relDir` is set on each entry. */
  walk(root: string, opts?: WalkOptions): Promise<Entry[]>;
  transfer(paths: string[], targetDir: string, mode: TransferMode): Promise<TransferResult>;
  /** Apply a tag/color patch to many files at once (sidecar storage). */
  updateMeta(paths: string[], patch: MetaPatch): Promise<Entry[]>;
  mkdir(parent: string, name: string): Promise<string>;
  /** Folder's own meta (tags, color) — used by the right-half "assign attributes" drop zone. */
  folderMeta(path: string): Promise<{ tags: string[]; color: string | null }>;

  /** URL of a downscaled preview (longest edge ≈ size px), or null if the format has none. */
  thumbnail(entry: Entry, size: number): Promise<string | null>;
  /** URL for showing the original file in the webview (preview), or null. */
  fileUrl(entry: Entry): string | null;
  /** URL for a file to show in the webview; files inside archives are unpacked first. Null in the demo. */
  localUrl(path: string): Promise<string | null>;
  /** URL for any local file (images inside HTML documents), or null. */
  assetUrl(path: string): string | null;
  /** Raw bytes (PDF reader) and text (HTML/Markdown reader) of a file. */
  fileData(path: string): Promise<ArrayBuffer>;
  readText(path: string): Promise<string>;
  /** EXIF GPS + capture date, batched. */
  mediaInfo(paths: string[]): Promise<MediaInfo[]>;
  rename(path: string, newName: string): Promise<Entry>;
  /** Packs files and folders into a new ZIP next to the first one; returns its path. */
  compress(paths: string[]): Promise<string>;
  /** Saved smart folders; null before the first save. */
  smartFolders(): Promise<SmartFolder[] | null>;
  saveSmartFolders(list: SmartFolder[]): Promise<void>;
  /** Entries for paths (files dropped in from another app). */
  entries(paths: string[]): Promise<Entry[]>;
  /** Files dragged from another app over brausa (positions in CSS pixels). */
  onOsDrag(handler: (e: OsDrag) => void): Promise<void>;
  /** Files dropped on brausa's Dock icon (macOS): handed over as paths, also those dropped before the interface was ready. */
  onDockDrop(handler: (paths: string[]) => void): Promise<void>;
  /** Hand files to the system's drag & drop (out of the window, to Finder/Explorer or another app). */
  dragOut(paths: string[]): Promise<void>;
  /** brausa covers the screen (opened from the menu-bar icon) or not any more. */
  onCover(handler: (covering: boolean) => void): Promise<void>;
  /** End covering the screen: brausa steps aside. */
  uncover(): Promise<void>;
  /** Free height at the top of the screen brausa covers (the camera notch of newer MacBooks), else 0. */
  coverInset(): Promise<number>;
  /** Heartbeat for the core's watchdog: the interface responds and shows `view`. */
  alive(view: string): Promise<void>;
  /** The view that hung last time (then start in a plain view), reported once. */
  stuckView(): Promise<string | null>;
  /** Groups of files with identical content among `paths`, largest waste first. */
  findDuplicates(paths: string[]): Promise<string[][]>;
  /** Names in an archive folder that dropping `names` there would replace. */
  archiveConflicts(dir: string, names: string[]): Promise<string[]>;
  /** Move to the system trash (inside an archive: remove from it). `moved` lists the removed paths. */
  trash(paths: string[]): Promise<TransferResult>;
  openDefault(path: string): Promise<void>;
  /** A repaired copy of a PDF next to it (`Name (repariert).pdf`): its path, and whether qpdf was needed. */
  pdfRepair(path: string): Promise<{ path: string; via: 'lopdf' | 'qpdf' }>;
  /** Installed programs, by name. */
  apps(): Promise<AppInfo[]>;
  /** The folders programs live in (/Applications, start menus, …). */
  appFolders(): Promise<string[]>;
  /** Start a program, with files to open in it (none: just start it). */
  launchApp(program: string, paths: string[]): Promise<void>;
  /** The program's own icon as an image URL (null: none found; brausa draws one). */
  appIcon(program: string): Promise<string | null>;
  reveal(path: string): Promise<void>;
  /** Watch one folder; `onChange` fires with changed paths. Returns an unsubscribe function. */
  watch(path: string, recursive: boolean): Promise<void>;
  onChange(cb: (paths: string[]) => void): Promise<() => void>;

  /** Projects (each with its own index under `<root>/.brausa/`). */
  libraries(): Promise<LibraryInfo[]>;
  addLibrary(root: string, name?: string): Promise<LibraryInfo>;
  removeLibrary(root: string): Promise<void>;
  onIndexReport(cb: (r: IndexReport) => void): Promise<() => void>;
  /** Remembered folder sizes now; unknown and old ones are counted in the background, then `onDirSizes` names the counted folder. */
  dirSizes(paths: string[]): Promise<Record<string, DirSize>>;
  onDirSizes(cb: (root: string) => void): Promise<() => void>;
  /** Files changed in these folders: their remembered sizes and those above count as old. */
  forgetDirSizes(dirs: string[]): Promise<void>;

  /** Projects: free collections; adding a folder adds everything in it. */
  projects(): Promise<ProjectInfo[]>;
  createProject(name: string): Promise<ProjectInfo>;
  updateProject(id: string, patch: { name?: string; color?: string | null }): Promise<void>;
  /** Deletes the project and its maps; the files themselves stay. */
  deleteProject(id: string): Promise<void>;
  /** Adds files and folders; returns how many were new. */
  addToProject(id: string, paths: string[]): Promise<number>;
  /** Takes files and folders out of the project (they stay on disk); returns how many were members. */
  removeFromProject(id: string, paths: string[]): Promise<number>;
  /** All files of a project: its single files and the content of its folders. */
  projectEntries(id: string): Promise<Entry[]>;

  /** Project maps, stored in `<root>/.brausa/maps/`. `root` must be a project. */
  listMaps(root: string): Promise<MapInfo[]>;
  loadMap(root: string, id: string): Promise<ProjectMap>;
  /** The project's notes & snippets thread. */
  loadNotes(root: string): Promise<NoteCard[]>;
  saveNotes(root: string, notes: NoteCard[]): Promise<void>;
  saveMap(root: string, map: ProjectMap): Promise<void>;
  deleteMap(root: string, id: string): Promise<void>;
  /** Stable index ids for files placed on a map (they follow the file when it moves). */
  linkFiles(paths: string[]): Promise<{ path: string; id: string }[]>;
  /** Current path per id, null when the file is missing. */
  locateFiles(ids: string[]): Promise<Record<string, string | null>>;

  /**
   * Web panel: a separate webview over the area `b` (CSS px of the window),
   * with its own cookies and no access to brausa. Desktop app only.
   */
  /** Opens (or navigates) tab `tab` of the web panel and shows it. */
  webOpen(tab: number, url: string, b: WebBounds, setup: WebSetup): Promise<void>;
  /** Shows an awake tab; false when it sleeps (then open it again). */
  webShow(tab: number, b: WebBounds): Promise<boolean>;
  /** Lets a tab sleep (or closes it): its page leaves memory. */
  webSleep(tab: number): Promise<void>;
  /** The element picker in the page: a click hides an element on that site for good. */
  webPick(hint: string): Promise<void>;
  /** Save the pictures of the shown page into `dir` (each only once); returns how many. */
  webCollectImages(dir: string, min: number, exts: string[]): Promise<number>;
  /** Scroll position of the page and whether text is marked in it. */
  webPeek(): Promise<{ y: number; sel: boolean; drag: WebDrag | null }>;
  /** Downloads a picture dragged out of the web panel into `dir`; returns its path. */
  webFetchImage(url: string, dir: string): Promise<string>;
  /** Find in the page of the web panel (dir 1/-1 steps, 0 starts over); n = -1: the page cannot be searched. */
  webFind(query: string, dir: number): Promise<{ n: number; i: number }>;
  /** The drag in the web panel was handled. */
  webDragDone(): Promise<void>;
  webPlace(b: WebBounds, visible: boolean): Promise<void>;
  webClose(): Promise<void>;
  webGo(how: 'back' | 'forward' | 'reload'): Promise<void>;
  /** Marked text of the page, with its address and title. */
  webSelection(): Promise<{ text: string; url: string; title: string }>;
  /** Saves the page as shown into `dir`; returns the file. */
  /** Saves the shown page; a TiddlyWiki as a complete wiki file (`wiki`). */
  webSavePage(dir: string): Promise<{ path: string; wiki: boolean }>;
  /** The system's folder dialog; null when cancelled. */
  pickFolder(start?: string): Promise<string | null>;
  /** Is the file a single-file TiddlyWiki? */
  isTiddlyWiki(path: string): Promise<boolean>;
  /** The wiki as one HTML file for the web panel (a folder wiki inside the bundled TiddlyWiki). */
  wikiView(name: string): Promise<string>;
  /** Folder for downloads (null: the system's Downloads folder). */
  webTarget(dir: string | null): Promise<void>;
  /** Serves a local folder as a website on this computer only; returns its address. */
  webServe(root: string, scripts: boolean): Promise<string>;
  onWeb(cb: (e: WebEvent) => void): Promise<() => void>;

  /** TiddlyWiki: bags, recipes and two-way sync (see docs/PLAN-PROJEKTE.md §3). */
  wikiBags(): Promise<WikiBag[]>;
  putWikiBag(bag: Omit<WikiBag, 'tiddlers'>): Promise<void>;
  deleteWikiBag(name: string): Promise<void>;
  wikiRecipes(): Promise<WikiRecipe[]>;
  putWikiRecipe(r: WikiRecipe): Promise<WikiRecipe>;
  deleteWikiRecipe(name: string): Promise<void>;
  syncWiki(name: string): Promise<WikiSyncReport>;
  /** Load the web version into a temporary bag and list what differs. */
  wikiWebFetch(name: string): Promise<WebPreview>;
  /** Take chosen tiddlers (into the wiki's own bag) and plugins (into bag „plugins“); the temporary bag goes. */
  wikiWebApply(name: string, titles: string[], plugins: string[]): Promise<number>;
  wikiWebDiscard(name: string): Promise<void>;
  /** Is the wiki linked to a MultiWikiServer wiki (after its first import)? */
  wikiMwsLinked(name: string): Promise<boolean>;
  /** Sync with the MultiWikiServer wiki, both ways (needs a login in the web panel). */
  wikiMwsSync(name: string): Promise<MwsReport>;
  /** The start of a tiddler's text on the web and here (for the comparison). */
  wikiWebTexts(name: string, title: string): Promise<{ webText: string; localText: string }>;
  /** Upload the wiki as a new version of its web file. */
  wikiWebUpload(name: string): Promise<WebUploadReport>;
  /** Store (or with null forget) the upload password. */
  wikiWebPassword(name: string, password: string | null): Promise<void>;
  wikiWebHasPassword(name: string): Promise<boolean>;
  wikiOverlays(): Promise<WikiOverlay[]>;
  /** The layers of a wiki in load order (bottom first, the last one wins): bag and its tiddler titles. */
  wikiLayers(recipe: string): Promise<WikiLayer[]>;
  /** Tiddlers in all bags whose title or text contains every word. */
  wikiSearch(query: string): Promise<WikiHit[]>;
  /** A snippet, note or card dropped onto a wiki: a tiddler in its own bag; returns the title. */
  wikiAddTiddler(name: string, fields: Record<string, string>): Promise<string>;
  /** The wiki's tiddlers (as it shows them) with this tag, each with the bag it lives in (the to-do list). */
  wikiTagged(name: string, tag: string): Promise<{ fields: Record<string, string>; bag: string }[]>;
  /** A tiddler changed in brausa: into the bag it lives in if writable, else the wiki's own bag. */
  wikiUpdateTiddler(name: string, fields: Record<string, string>): Promise<void>;
  /** Out of every writable bag of the wiki; false if a read-only shared bag still has it. */
  wikiDeleteTiddler(name: string, title: string): Promise<boolean>;
  resolveOverlay(title: string, bag: string, how: OverlayResolution): Promise<void>;
  /** [name, version] of the plugins brausa bundles. */
  wikiPlugins(): Promise<[string, string][]>;
  /** Every plugin brausa has, and the plugins each wiki uses. */
  wikiPluginOverview(): Promise<PluginOverview>;
  /** Switch a plugin on or off for a wiki; returns the wiki's plugins. */
  wikiSetPlugin(name: string, title: string, on: boolean): Promise<string[]>;
  /** Add a plugin from a JSON file chosen in the system's dialog; null when cancelled. */
  wikiAddPluginFile(): Promise<string | null>;
  wikiRemoveOwnPlugin(title: string): Promise<void>;
}

/** Marked text, a picture or a link being dragged out of the web panel (see webdrag.js). */
export interface WebDrag {
  kind: 'text' | 'image' | 'link';
  id: number;
  /** Pointer in the page (CSS pixels of the panel). */
  x: number;
  y: number;
  down: boolean;
  cancel?: boolean;
  url: string;
  title: string;
  text?: string;
  html?: string;
  src?: string;
  alt?: string;
  href?: string;
}

/** An installed program. */
export interface AppInfo {
  name: string;
  /** Bundle, shortcut or desktop file. */
  path: string;
  /** Guessed category keys (office, writing, graphics, media, web, dev, utilities, games, learn, system). */
  categories: string[];
  /** Extensions it says it opens. */
  exts: string[];
  /** File kinds it says it opens: image, video, audio, text, pdf, web, any. */
  kinds: string[];
}

/** Size of a folder with everything below it. */
export interface DirSize {
  size: number;
  files: number;
  /** When it was counted (ms). */
  scanned: number;
}
