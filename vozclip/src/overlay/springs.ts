// Critically damped springs: bars glide between the ~30 Hz spectrum events at
// the display rate.

/** Advance every spring by `dt` seconds toward `goal`. Positions stay ≥ 0. */
export function stepSprings(
  pos: Float32Array,
  vel: Float32Array,
  goal: (i: number) => number,
  dt: number,
  omega: number,
): void {
  for (let i = 0; i < pos.length; i++) {
    const p = pos[i] ?? 0;
    let v = vel[i] ?? 0;
    v += (omega * omega * (goal(i) - p) - 2 * omega * v) * dt;
    let np = p + v * dt;
    if (np < 0) {
      np = 0;
      v = 0;
    }
    pos[i] = np;
    vel[i] = v;
  }
}

/** Quiet travelling ripple shown in silence ("listening"). */
export function idleRipple(timeMs: number, band: number, level: number): number {
  const idle = Math.max(0, 1 - level * 3);
  return idle * 0.045 * (0.5 + 0.5 * Math.sin(timeMs * 0.0032 - band * 0.45));
}
