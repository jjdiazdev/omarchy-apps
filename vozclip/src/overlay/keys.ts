// Overlay keys: Esc cancels; Space/Enter stop (same as releasing SUPER + D).

export type KeyAction = 'stop' | 'cancel' | null;

export function keyAction(key: string): KeyAction {
  if (key === 'Escape') return 'cancel';
  if (key === ' ' || key === 'Enter') return 'stop';
  return null;
}
