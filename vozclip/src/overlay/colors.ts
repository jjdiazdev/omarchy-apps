// Colour by height: a lookup table from barLow to barHigh (no string building
// per frame).

export const STEPS = 32;

export function rgb(hex: string): [number, number, number] {
  const h = /^#([0-9a-f]{6})$/i.exec(hex.trim())?.[1] ?? '000000';
  return [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
}

export function buildLut(low: string, high: string, steps = STEPS): string[] {
  const a = rgb(low);
  const b = rgb(high);
  return Array.from({ length: steps }, (_, i) => {
    const t = steps === 1 ? 1 : i / (steps - 1);
    const c = a.map((v, k) => Math.round(v + ((b[k] ?? v) - v) * t));
    return `rgb(${c.join(',')})`;
  });
}

/** LUT bucket for a normalised height (tall bars reach the bright end early). */
export function bucket(v: number, steps = STEPS): number {
  return Math.min(steps - 1, Math.max(0, Math.round(v * (steps - 1) * 1.15)));
}

export function rgba(hex: string, alpha: number): string {
  const [r, g, b] = rgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}
