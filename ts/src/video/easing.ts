/**
 * Pure deterministic easing and interpolation helpers for CFR timeline evaluation.
 *
 * Zero internal imports; every return value is finite with `-0` normalized to `0`.
 */

const POP_OVERSHOOT_PEAK_T = 0.68;

/** Normalizes IEEE-754 `-0` to `+0` while preserving all other numbers. */
export function normalizeZero(value: number): number {
  return value === 0 ? 0 : value;
}

/** Clamps `value` to `[0, 1]`, mapping `NaN` / `-Infinity` to `0` and `+Infinity` to `1`. */
export function clamp01(value: number): number {
  if (Number.isNaN(value) || value <= 0) {
    return 0;
  }
  if (value >= 1) {
    return 1;
  }
  return normalizeZero(value);
}

/** Linear interpolation factor in `[0, 1]`. */
export function linear(t: number): number {
  return clamp01(t);
}

/** Monotonic cubic ease-out (`0 -> 0`, `1 -> 1`). */
export function easeOutCubic(t: number): number {
  const u = clamp01(t);
  if (u === 0) {
    return 0;
  }
  if (u === 1) {
    return 1;
  }
  const inv = 1 - u;
  return normalizeZero(1 - inv * inv * inv);
}

/**
 * Symmetric cubic ease-in-out (`0 -> 0`, `0.5 -> 0.5`, `1 -> 1`).
 * Satisfies exact complementarity: `easeInOutCubic(u) + easeInOutCubic(1 - u) === 1`.
 */
export function easeInOutCubic(t: number): number {
  const u = clamp01(t);
  if (u === 0) {
    return 0;
  }
  if (u === 1) {
    return 1;
  }
  if (u < 0.5) {
    return normalizeZero(4 * u * u * u);
  }
  const inv = -2 * u + 2;
  return normalizeZero(1 - (inv * inv * inv) / 2);
}

/**
 * Smooth C1 two-phase overshoot scale curve:
 * - When `overshoot <= 1`, behaves as monotonic `easeOutCubic` from `fromScale` to `1.0`.
 * - When `overshoot > 1`, rises via `easeOutCubic` to `overshoot` at `u = 0.68` (zero slope),
 *   then settles via `easeInOutCubic` from `overshoot` to `1.0` at `u = 1.0` (zero slope).
 */
export function popOvershootScale(t: number, fromScale: number, overshoot: number): number {
  const u = clamp01(t);
  if (u === 0) {
    return normalizeZero(fromScale);
  }
  if (u === 1) {
    return 1;
  }
  if (overshoot <= 1) {
    return normalizeZero(fromScale + (1 - fromScale) * easeOutCubic(u));
  }
  if (u <= POP_OVERSHOOT_PEAK_T) {
    const phase1 = easeOutCubic(u / POP_OVERSHOOT_PEAK_T);
    return normalizeZero(fromScale + (overshoot - fromScale) * phase1);
  }
  const phase2 = easeInOutCubic((u - POP_OVERSHOOT_PEAK_T) / (1 - POP_OVERSHOOT_PEAK_T));
  return normalizeZero(overshoot + (1 - overshoot) * phase2);
}

/**
 * Linear late-fade ramp matching `f10-core`'s `late_fade_opacity`:
 * `0` for `u <= start`, linearly ramping over `(start, end)` to `1` for `u >= end`.
 */
export function lateFade(t: number, start = 0.85, end = 1.0): number {
  const u = clamp01(t);
  if (end <= start) {
    return u >= end ? 1 : 0;
  }
  if (u <= start) {
    return 0;
  }
  if (u >= end) {
    return 1;
  }
  return clamp01((u - start) / (end - start));
}

/** Linearly interpolates between `a` and `b` at factor `t` with exact endpoints and `-0` normalization. */
export function lerp(a: number, b: number, t: number): number {
  if (t <= 0) {
    return normalizeZero(a);
  }
  if (t >= 1) {
    return normalizeZero(b);
  }
  return normalizeZero(a + (b - a) * t);
}
