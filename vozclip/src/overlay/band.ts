// Voice band geometry and the mapping from the 24-band spectrum to the
// 48 bars (ADR-0006). Low frequencies sit in the centre, mirrored outwards.

export const BANDS = 24;
export const BARS = BANDS * 2;
export const BAR_W = 10;
export const GAP = 8;
export const BAND_H = 220;
export const MIN_H = 10;
/** Outer bars are up to 25 % lower (spindle silhouette). */
export const TAPER = 0.25;
/** Band values below this read as silence. */
export const GATE = 0.2;

/** Bar index (0..47, left to right) → band index (0 = lowest frequency). */
export function bandOf(bar: number): number {
  return bar < BANDS ? BANDS - 1 - bar : bar - BANDS;
}

/** Height factor for a bar: 1 in the centre, 1 − TAPER at the edges. */
export function taperOf(bar: number): number {
  return 1 - TAPER * Math.pow(bandOf(bar) / (BANDS - 1), 1.6);
}

/** Spectrum (24 values, 0..1) → target heights (48 values, 0..1). */
export function targetsFromBands(bands: readonly number[], out = new Float32Array(BARS)) {
  for (let k = 0; k < BARS; k++) {
    const raw = bands[bandOf(k)] ?? 0;
    const v = Math.max(0, (raw - GATE) / (1 - GATE));
    out[k] = Math.pow(v, 1.15) * taperOf(k);
  }
  return out;
}

/** Bar height in px for a normalised value. */
export function barHeight(v: number): number {
  return MIN_H + (BAND_H - MIN_H) * Math.min(1, Math.max(0, v));
}

/** Left x of the first bar so the band is centred on `cx`. */
export function bandLeft(cx: number): number {
  return cx - (BARS * (BAR_W + GAP) - GAP) / 2;
}
