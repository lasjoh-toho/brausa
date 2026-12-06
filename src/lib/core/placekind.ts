/**
 * Which coloured icon a place (favourite) gets: by the folder's name, in the
 * languages brausa knows, so "Desktop", "Schreibtisch" and "Bureau" look alike.
 */
export type PlaceKind = 'home' | 'desktop' | 'documents' | 'pictures' | 'downloads' | 'videos' | 'music' | 'projects' | 'apps' | 'cloud' | 'drive' | 'folder';

const NAMES: [PlaceKind, string[]][] = [
  ['desktop', ['desktop', 'schreibtisch', 'bureau', 'escritorio', 'scrivania']],
  ['documents', ['documents', 'dokumente', 'docs', 'documenten', 'documentos']],
  ['pictures', ['pictures', 'bilder', 'photos', 'fotos', 'images', 'images', 'afbeeldingen']],
  ['downloads', ['downloads', 'download', 'téléchargements']],
  ['videos', ['videos', 'movies', 'filme', 'films', 'vidéos']],
  ['music', ['music', 'musik', 'musique', 'muziek']],
  ['projects', ['projects', 'projekte', 'projets', 'work', 'arbeit']],
  ['apps', ['applications', 'programme', 'programs', 'apps']],
  ['cloud', ['icloud drive', 'dropbox', 'onedrive', 'google drive', 'nextcloud', 'cloud', 'clouddocs']]
];

/** Hue of each kind (the line colour and the soft fill). */
export const PLACE_HUE: Record<PlaceKind, number> = {
  home: 200,
  desktop: 222,
  documents: 28,
  pictures: 145,
  downloads: 268,
  videos: 352,
  music: 318,
  projects: 44,
  apps: 186,
  cloud: 205,
  drive: 172,
  folder: 210
};

export function placeKind(path: string, home?: string): PlaceKind {
  if (home && path === home) return 'home';
  const name = (path.split(/[\\/]/).filter(Boolean).pop() ?? '').toLowerCase();
  for (const [k, names] of NAMES) if (names.includes(name)) return k;
  return 'folder';
}

/** An own place without a known name: a stable hue from its name, so it is not grey. */
export function placeHue(path: string, kind: PlaceKind): number {
  if (kind !== 'folder') return PLACE_HUE[kind];
  let h = 0;
  for (const c of path) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}
