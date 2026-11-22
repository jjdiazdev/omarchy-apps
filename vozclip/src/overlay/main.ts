// Dictation overlay entry point — the only module that talks to Tauri.
// Draws the voice band on a canvas, fed by daemon events
// (docs/api/ipc.md §2). It never sees the key, WAV paths or transcripts.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { BARS, BAR_W, GAP, bandLeft, bandOf, barHeight, targetsFromBands } from './band';
import { closingLook, collapsedHeight } from './closing';
import { bucket, buildLut, rgba } from './colors';
import { keyAction } from './keys';
import { idleRipple, stepSprings } from './springs';

interface OverlayTheme {
  source: string;
  dark: boolean;
  veil: string;
  veilAlpha: number;
  text: string;
  textSecondary: string;
  barLow: string;
  barHigh: string;
}

const canvas = document.getElementById('band') as HTMLCanvasElement;
const ctx = canvas.getContext('2d') as CanvasRenderingContext2D;
const errorEl = document.getElementById('error') as HTMLDivElement;
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const FRAME_MS = 1000 / 61; // WebKitGTK runs rAF uncapped (F14): draw ≤ 60 fps.

const target = new Float32Array(BARS);
const pos = new Float32Array(BARS);
const vel = new Float32Array(BARS);
let lut = buildLut('#3a6b57', '#9fe1cb');
let level = 0;
let frozen = false;
let running = false;
/** Closing animation: start time and duration (0 = not closing). */
let closeStart = 0;
let closeMs = 0;
let last = 0;
let lastDraw = 0;
let W = 0;
let H = 0;

function resize(): void {
  const dpr = devicePixelRatio || 1;
  W = innerWidth;
  H = innerHeight;
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

function applyTheme(t: OverlayTheme): void {
  const s = document.documentElement.style;
  s.setProperty('--veil', rgba(t.veil, t.veilAlpha));
  s.setProperty('--text', t.text);
  s.setProperty('--text-2', t.textSecondary);
  lut = buildLut(t.barLow, t.barHigh);
}

function draw(now: number): void {
  const cx = W / 2;
  const cy = H * 0.44;
  ctx.clearRect(0, 0, W, H);
  const look = closeMs > 0 ? closingLook(now - closeStart, closeMs, reduce) : null;
  if (look) document.body.style.opacity = String(look.alpha);
  const scale = look ? look.barScale : 1;
  ctx.globalAlpha = frozen ? 0.4 : 1;
  const x0 = bandLeft(cx);
  const buckets = new Map<number, Path2D>();
  for (let k = 0; k < BARS; k++) {
    const v = pos[k] ?? 0;
    const h = collapsedHeight(barHeight(v), scale);
    const c = bucket(v);
    let p = buckets.get(c);
    if (!p) {
      p = new Path2D();
      buckets.set(c, p);
    }
    p.roundRect(x0 + k * (BAR_W + GAP), cy - h / 2, BAR_W, h, BAR_W / 2);
  }
  for (const [c, p] of buckets) {
    ctx.fillStyle = lut[c] ?? '#9fe1cb';
    ctx.fill(p);
  }
  ctx.globalAlpha = 1;
  lastDraw = now;
}

function frame(now: number): void {
  if (!running) return;
  requestAnimationFrame(frame);
  if (now - lastDraw < FRAME_MS) return;
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  if (!frozen) {
    const omega = reduce ? 40 : 24;
    stepSprings(
      pos,
      vel,
      i => Math.max(target[i] ?? 0, reduce ? 0 : idleRipple(now, bandOf(i), level)),
      dt,
      omega,
    );
  }
  draw(now);
}

function reset(): void {
  target.fill(0);
  pos.fill(0);
  vel.fill(0);
  level = 0;
  frozen = false;
  closeMs = 0;
  document.body.style.opacity = '';
  errorEl.hidden = true;
  errorEl.textContent = '';
  resize();
  last = performance.now();
  if (!running) {
    running = true;
    requestAnimationFrame(frame);
  }
}

void listen<OverlayTheme>('vozclip://overlay-theme', e => applyTheme(e.payload));
void listen('vozclip://session-start', () => reset());
void listen<{ level: number; bands: number[] }>('vozclip://audio-frame', e => {
  if (frozen) return;
  level = e.payload.level;
  targetsFromBands(e.payload.bands, target);
});
void listen<{ code: string; message: string }>('vozclip://overlay-error', e => {
  frozen = true;
  errorEl.textContent = e.payload.message;
  errorEl.hidden = false;
});
void listen<{ durationMs?: number }>('vozclip://closing', e => {
  const ms = e.payload?.durationMs ?? 0;
  if (ms > 0 && running) {
    // Keep drawing: the band still follows the voice during the stop tail.
    closeStart = performance.now();
    closeMs = ms;
  } else {
    running = false; // the window hides now
  }
});

document.addEventListener('keydown', e => {
  const action = keyAction(e.key);
  if (!action) return;
  e.preventDefault();
  if (action === 'stop') frozen = true;
  void invoke(action === 'stop' ? 'overlay_stop' : 'overlay_cancel');
});
addEventListener('resize', resize);
resize();
// Tell the daemon the page is loaded and listening (first show waits for it).
void invoke('overlay_ready');
