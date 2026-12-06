/**
 * Leinwand ("canvas"): folders as windows on a zoomable surface. A folder row
 * opened in a window becomes a child window, joined to that row by a line.
 *
 * This file is pure: the tree of open windows, the three layouts and the
 * anchor points of the connecting lines. Leinwand.svelte draws them.
 */

export type LeinwandLayout = 'right' | 'down' | 'star';
export const LAYOUTS: LeinwandLayout[] = ['right', 'down', 'star'];

/** Geometry of a window, in canvas units (zoom 1). */
export const WIN = {
  w: 480,
  header: 32,
  cols: 22,
  row: 26,
  maxRows: 16,
  gapX: 90,
  gapY: 28
};

/** An open window: a folder and the window (folder) it was opened from. */
export interface OpenWin {
  path: string;
  parent: string | null;
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Point {
  x: number;
  y: number;
}

/** Height of a window that lists `rows` entries (at most WIN.maxRows visible, then it scrolls). */
export function winHeight(rows: number): number {
  return WIN.header + WIN.cols + Math.max(1, Math.min(rows, WIN.maxRows)) * WIN.row + 6;
}

/** Children of each window, in the order their rows appear in the parent (`rowOf`). */
function childrenOf(wins: OpenWin[], rowOf: (w: OpenWin) => number): Map<string | null, OpenWin[]> {
  const known = new Set(wins.map((w) => w.path));
  const kids = new Map<string | null, OpenWin[]>();
  for (const w of wins) {
    const p = w.parent !== null && known.has(w.parent) ? w.parent : null;
    kids.set(p, [...(kids.get(p) ?? []), w]);
  }
  for (const list of kids.values()) list.sort((a, b) => rowOf(a) - rowOf(b));
  return kids;
}

/**
 * Positions of all windows (top left corner). The root sits at 0,0 ("right",
 * "down") or is centred on 0,0 ("star").
 * - right: depth goes to the right; a child opens level with its row, just below
 *   the last window in its way (deep paths)
 * - down: depth goes down; a child opens below its parent, just right of the last
 *   window in its way (wide fan-out)
 * - star: the root in the middle, each level on a ring around it
 */
export function layout(
  wins: OpenWin[],
  mode: LeinwandLayout,
  size: (path: string) => { w: number; h: number },
  rowOf: (w: OpenWin) => number = () => 0,
  /** Windows moved by hand: they stay put, and what opens from them opens next to them. */
  fixed?: Record<string, Point>
): Map<string, Point> {
  const kids = childrenOf(wins, rowOf);
  const roots = kids.get(null) ?? [];
  const out = new Map<string, Point>();
  if (!roots.length) return out;

  if (mode === 'star') {
    // Leaves decide how much of the circle a branch gets.
    const leaves = new Map<string, number>();
    const countLeaves = (w: OpenWin): number => {
      const k = kids.get(w.path) ?? [];
      const n = k.length ? k.reduce((s, c) => s + countLeaves(c), 0) : 1;
      leaves.set(w.path, n);
      return n;
    };
    roots.forEach(countLeaves);
    const diag = (p: string) => {
      const s = size(p);
      return Math.hypot(s.w, s.h) / 2;
    };
    // Radius per depth: far enough that neighbouring levels do not touch.
    const depthMax: number[] = [];
    const walk = (w: OpenWin, d: number) => {
      depthMax[d] = Math.max(depthMax[d] ?? 0, diag(w.path));
      for (const c of kids.get(w.path) ?? []) walk(c, d + 1);
    };
    roots.forEach((r) => walk(r, 0));
    const radius: number[] = [0];
    for (let d = 1; d < depthMax.length; d++) radius[d] = radius[d - 1] + depthMax[d - 1] + depthMax[d] + WIN.gapX * 0.6;
    // Enough room on each ring for its windows side by side.
    for (let d = 1; d < depthMax.length; d++) {
      const onRing = wins.filter((w) => depthOf(w, wins) === d).length;
      const need = (onRing * (depthMax[d] * 2 + WIN.gapY)) / (2 * Math.PI);
      if (radius[d] < need) {
        const add = need - radius[d];
        for (let e = d; e < radius.length; e++) radius[e] += add;
      }
    }
    const place = (w: OpenWin, d: number, a0: number, a1: number) => {
      const s = size(w.path);
      const a = (a0 + a1) / 2;
      const r = radius[d] ?? 0;
      out.set(w.path, {
        x: Math.cos(a) * r - s.w / 2,
        y: Math.sin(a) * r - s.h / 2
      });
      const k = kids.get(w.path) ?? [];
      const total = leaves.get(w.path) ?? 1;
      let at = a0;
      for (const c of k) {
        const span = ((a1 - a0) * (leaves.get(c.path) ?? 1)) / total;
        place(c, d + 1, at, at + span);
        at += span;
      }
    };
    const total = roots.reduce((s, r) => s + (leaves.get(r.path) ?? 1), 0);
    let at = -Math.PI;
    for (const r of roots) {
      const span = (2 * Math.PI * (leaves.get(r.path) ?? 1)) / total;
      place(r, 0, at, at + span);
      at += span;
    }
    return out;
  }

  // Close to the parent: each child opens level with its row (right) or just below
  // its parent (down), and only moves on (down, or right) until it is clear of what
  // is already there, i.e. just past the last window. Children go in row order, so
  // their lines run side by side instead of crossing.
  const right = mode === 'right';
  const placed: Box[] = [];
  const gap = right ? WIN.gapY : WIN.gapX * 0.4;
  const clear = (b: Box) => {
    // Push along the cross axis past every window it would touch.
    let moved = true;
    while (moved) {
      moved = false;
      for (const o of placed) {
        const touch = right
          ? b.x < o.x + o.w + WIN.gapX / 2 && b.x + b.w > o.x - WIN.gapX / 2 && b.y < o.y + o.h + gap && b.y + b.h + gap > o.y
          : b.y < o.y + o.h + WIN.gapY && b.y + b.h + WIN.gapY > o.y && b.x < o.x + o.w + gap && b.x + b.w + gap > o.x;
        if (touch) {
          if (right) b.y = o.y + o.h + gap;
          else b.x = o.x + o.w + gap;
          moved = true;
        }
      }
    }
    return b;
  };
  const put = (w: OpenWin, at: Point, free: boolean) => {
    const s = size(w.path);
    const b = free ? { ...at, ...s } : clear({ ...at, ...s });
    placed.push(b);
    out.set(w.path, { x: b.x, y: b.y });
    const k = kids.get(w.path) ?? [];
    let lastCross = -Infinity;
    for (const c of k) {
      const row = Math.max(0, Math.min(rowOf(c), WIN.maxRows - 1));
      const fixedAt = fixed?.[c.path];
      if (fixedAt) {
        put(c, fixedAt, true);
        continue;
      }
      if (right) {
        // Title level with the folder's row in the parent.
        const y = b.y + WIN.header + WIN.cols + row * WIN.row + WIN.row / 2 - WIN.header / 2;
        put(c, { x: b.x + b.w + WIN.gapX, y: Math.max(y, lastCross) }, false);
        lastCross = (out.get(c.path)?.y ?? y) + size(c.path).h + gap;
      } else {
        put(c, { x: Math.max(b.x, lastCross), y: b.y + b.h + WIN.gapX * 0.6 }, false);
        lastCross = (out.get(c.path)?.x ?? b.x) + size(c.path).w + gap;
      }
    }
  };
  let at = 0;
  for (const r of roots) {
    const f = fixed?.[r.path];
    put(r, f ?? (right ? { x: 0, y: at } : { x: at, y: 0 }), !!f);
    const b = placed[placed.length - 1];
    at = Math.max(at, right ? b.y + b.h : b.x + b.w) + gap * 2;
    // The next root starts past everything of this one.
    for (const o of placed) at = Math.max(at, (right ? o.y + o.h : o.x + o.w) + gap * 2);
  }
  return out;
}

function depthOf(w: OpenWin, wins: OpenWin[]): number {
  const byPath = new Map(wins.map((x) => [x.path, x]));
  let d = 0;
  let p = w.parent;
  const seen = new Set<string>();
  while (p !== null && byPath.has(p) && !seen.has(p)) {
    seen.add(p);
    d++;
    p = byPath.get(p)!.parent;
  }
  return d;
}

/**
 * The line from a folder row in its window to the child window. `row` is the
 * row's index, `scroll` how far the parent's list is scrolled (px). A row
 * scrolled out of sight anchors at the window's top or bottom edge.
 */
export function edge(parent: Box, row: number, scroll: number, child: Box): { from: Point; to: Point; c1: Point; c2: Point } {
  const listTop = parent.y + WIN.header + WIN.cols;
  const listBottom = parent.y + parent.h - 6;
  const y = Math.min(Math.max(listTop + row * WIN.row - scroll + WIN.row / 2, listTop), listBottom);
  const childCx = child.x + child.w / 2;
  const parentCx = parent.x + parent.w / 2;
  const toRight = childCx >= parentCx;
  const from = { x: toRight ? parent.x + parent.w : parent.x, y };
  // Into the side of the child that faces the row, at the height of its title.
  const below = child.y > parent.y + parent.h;
  const above = child.y + child.h < parent.y;
  const sideways = child.x >= parent.x + parent.w || child.x + child.w <= parent.x;
  let to: Point;
  if (sideways || (!below && !above))
    to = {
      x: toRight ? child.x : child.x + child.w,
      y: child.y + WIN.header / 2
    };
  // Above or below: into the top (bottom) edge, on the side the line leaves from, so it runs past the parent, not behind it.
  else
    to = {
      x: Math.min(Math.max(from.x, child.x + 30), child.x + child.w - 30),
      y: below ? child.y : child.y + child.h
    };
  const dx = Math.max(40, Math.abs(to.x - from.x) / 2);
  const c1 = { x: from.x + (toRight ? dx : -dx), y: from.y };
  const dy = Math.max(40, Math.abs(to.y - from.y) / 2);
  const c2 = sideways || (!below && !above) ? { x: to.x + (toRight ? -dx : dx), y: to.y } : { x: to.x, y: to.y + (below ? -dy : dy) };
  return { from, to, c1, c2 };
}

/** Open or close the window of a folder row. Closing also closes every window opened from it. */
export function toggleWin(wins: OpenWin[], path: string, parent: string): OpenWin[] {
  if (wins.some((w) => w.path === path)) return closeWin(wins, path);
  return [...wins, { path, parent }];
}

export function closeWin(wins: OpenWin[], path: string): OpenWin[] {
  const gone = new Set([path]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const w of wins)
      if (w.parent !== null && gone.has(w.parent) && !gone.has(w.path)) {
        gone.add(w.path);
        grew = true;
      }
  }
  return wins.filter((w) => !gone.has(w.path));
}

/** Zoom by `factor` around a screen point, keeping that point still. */
export function zoomAt(view: { x: number; y: number; z: number }, px: number, py: number, factor: number, min = 0.1, max = 2.5) {
  const z = Math.min(max, Math.max(min, view.z * factor));
  const k = z / view.z;
  return { x: px - (px - view.x) * k, y: py - (py - view.y) * k, z };
}

/** View (pan and zoom) that fits all boxes into a viewport of `vw`×`vh`. */
export function fit(boxes: Box[], vw: number, vh: number, pad = 40, max = 1): { x: number; y: number; z: number } {
  if (!boxes.length) return { x: pad, y: pad, z: 1 };
  const x0 = Math.min(...boxes.map((b) => b.x));
  const y0 = Math.min(...boxes.map((b) => b.y));
  const x1 = Math.max(...boxes.map((b) => b.x + b.w));
  const y1 = Math.max(...boxes.map((b) => b.y + b.h));
  const z = Math.max(0.1, Math.min(max, (vw - 2 * pad) / (x1 - x0 || 1), (vh - 2 * pad) / (y1 - y0 || 1)));
  return {
    x: (vw - (x1 - x0) * z) / 2 - x0 * z,
    y: (vh - (y1 - y0) * z) / 2 - y0 * z,
    z
  };
}

/** A Leinwand view remembered for the "last views" dropdown. */
export interface RecentView {
  /** 'project:<id>' or the root folder's path (the key the windows are saved under). */
  key: string;
  label: string;
  path?: string;
  project?: string;
  /** Open windows. */
  wins: number;
  at: number;
}

/** Put a view at the top of the list (each key once), at most `max`. */
export function recordRecent(list: RecentView[], v: RecentView, max = 12): RecentView[] {
  return [v, ...list.filter((x) => x.key !== v.key)].slice(0, max);
}

/**
 * A chain of folders from the column view (each inside the one before, the first
 * inside `root`) as Leinwand windows opened from each other. Windows already
 * open there stay; the chain's are added (or re-parented to follow the chain).
 */
export function chainToWins(root: string, chain: string[], open: OpenWin[] = []): OpenWin[] {
  const out = open.filter((w) => w.path !== root && !chain.includes(w.path));
  const add: OpenWin[] = [{ path: root, parent: null }];
  chain.forEach((p, i) => add.push({ path: p, parent: i === 0 ? root : chain[i - 1] }));
  return [...add, ...out];
}
