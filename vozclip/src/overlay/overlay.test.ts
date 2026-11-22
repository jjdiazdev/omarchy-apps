import {
  BANDS,
  BARS,
  GATE,
  MIN_H,
  BAND_H,
  bandOf,
  barHeight,
  targetsFromBands,
  taperOf,
} from './band';
import { STEPS, bucket, buildLut, rgb, rgba } from './colors';
import { LINE_H, closingLook, collapsedHeight, easeInOutCubic } from './closing';
import { keyAction } from './keys';
import { idleRipple, stepSprings } from './springs';

describe('band mapping', () => {
  it('mirrors bands with low frequencies in the centre', () => {
    expect(bandOf(BANDS - 1)).toBe(0);
    expect(bandOf(BANDS)).toBe(0);
    expect(bandOf(0)).toBe(BANDS - 1);
    expect(bandOf(BARS - 1)).toBe(BANDS - 1);
  });

  it('tapers the edges by up to 25 %', () => {
    expect(taperOf(BANDS)).toBeCloseTo(1);
    expect(taperOf(0)).toBeCloseTo(0.75);
  });

  it('gates silence and keeps the result in range', () => {
    const silent = targetsFromBands(new Array(BANDS).fill(GATE));
    expect([...silent].every(v => v === 0)).toBe(true);
    const loud = targetsFromBands(new Array(BANDS).fill(1));
    expect(loud[BANDS]).toBeCloseTo(1);
    expect([...loud].every(v => v >= 0 && v <= 1)).toBe(true);
  });

  it('bar heights stay between MIN_H and BAND_H', () => {
    expect(barHeight(-1)).toBe(MIN_H);
    expect(barHeight(2)).toBe(BAND_H);
  });
});

describe('springs', () => {
  it('converge to the goal without overshooting below zero', () => {
    const pos = new Float32Array(1);
    const vel = new Float32Array(1);
    for (let i = 0; i < 120; i++) stepSprings(pos, vel, () => 0.8, 1 / 60, 24);
    expect(pos[0]).toBeCloseTo(0.8, 2);
    for (let i = 0; i < 120; i++) stepSprings(pos, vel, () => 0, 1 / 60, 24);
    expect(pos[0]).toBeGreaterThanOrEqual(0);
    expect(pos[0]).toBeLessThan(0.01);
  });

  it('ripple only in silence', () => {
    expect(idleRipple(1000, 3, 0)).toBeGreaterThanOrEqual(0);
    expect(idleRipple(1000, 3, 0)).toBeLessThanOrEqual(0.045);
    expect(idleRipple(1000, 3, 0.5)).toBe(0);
  });
});

describe('colours', () => {
  it('builds a LUT from low to high', () => {
    const lut = buildLut('#000000', '#ffffff');
    expect(lut).toHaveLength(STEPS);
    expect(lut[0]).toBe('rgb(0,0,0)');
    expect(lut[STEPS - 1]).toBe('rgb(255,255,255)');
  });

  it('parses hex safely and buckets heights', () => {
    expect(rgb('#7fbbb3')).toEqual([127, 187, 179]);
    expect(rgb('nope')).toEqual([0, 0, 0]);
    expect(rgba('#121a17', 0.72)).toBe('rgba(18, 26, 23, 0.72)');
    expect(bucket(0)).toBe(0);
    expect(bucket(1)).toBe(STEPS - 1);
  });
});

describe('keys', () => {
  it('maps Esc, Space and Enter', () => {
    expect(keyAction('Escape')).toBe('cancel');
    expect(keyAction(' ')).toBe('stop');
    expect(keyAction('Enter')).toBe('stop');
    expect(keyAction('a')).toBeNull();
  });
});

describe('closing animation', () => {
  it('starts open and ends as an invisible flat line', () => {
    expect(closingLook(0, 300, false)).toEqual({ barScale: 1, alpha: 1 });
    expect(closingLook(300, 300, false)).toEqual({ barScale: 0, alpha: 0 });
  });

  it('is half way at half time and clamps outside the range', () => {
    const mid = closingLook(150, 300, false);
    expect(mid.barScale).toBeCloseTo(0.5);
    expect(mid.alpha).toBeCloseTo(0.5);
    expect(closingLook(-50, 300, false)).toEqual({ barScale: 1, alpha: 1 });
    expect(closingLook(900, 300, false)).toEqual({ barScale: 0, alpha: 0 });
  });

  it('eases in and out', () => {
    expect(easeInOutCubic(0.25)).toBeLessThan(0.25);
    expect(easeInOutCubic(0.75)).toBeGreaterThan(0.75);
    expect(easeInOutCubic(2)).toBe(1);
  });

  it('only fades with reduced motion', () => {
    const l = closingLook(150, 300, true);
    expect(l.barScale).toBe(1);
    expect(l.alpha).toBeCloseTo(0.5);
  });

  it('closes at once with no duration', () => {
    expect(closingLook(0, 0, false)).toEqual({ barScale: 0, alpha: 0 });
  });

  it('collapses bars to the flat line', () => {
    expect(collapsedHeight(200, 1)).toBe(200);
    expect(collapsedHeight(200, 0)).toBe(LINE_H);
    expect(collapsedHeight(200, 0.5)).toBe(LINE_H + (200 - LINE_H) / 2);
  });
});
