// Closing animation (docs/api/ipc.md §2, `vozclip://closing`). It masks the
// stop tail: the recorder keeps capturing the last word while the bars
// collapse to a flat line and the veil fades out.

/** Height of the flat line the bars collapse to (px). */
export const LINE_H = 2;

export interface ClosingLook {
  /** 1 = full bar height, 0 = flat line. */
  barScale: number;
  /** Opacity of the whole overlay (veil, bars and error text). */
  alpha: number;
}

const OPEN: ClosingLook = { barScale: 1, alpha: 1 };

export function easeInOutCubic(t: number): number {
  const x = Math.min(1, Math.max(0, t));
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
}

/** Look of the overlay `elapsedMs` into a close of `durationMs`. */
export function closingLook(elapsedMs: number, durationMs: number, reduce: boolean): ClosingLook {
  if (!(durationMs > 0)) return { barScale: 0, alpha: 0 };
  const p = Math.min(1, Math.max(0, elapsedMs / durationMs));
  if (p === 0) return OPEN;
  if (reduce) return { barScale: 1, alpha: 1 - p }; // fade only
  const e = easeInOutCubic(p);
  return { barScale: 1 - e, alpha: 1 - e };
}

/** Bar height during the close: from `full` down to the flat line. */
export function collapsedHeight(full: number, barScale: number): number {
  return LINE_H + (full - LINE_H) * Math.min(1, Math.max(0, barScale));
}
