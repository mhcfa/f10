import { F10Error } from "./errors.js";
import type {
  AxisLimitsSpec,
  BoxStrokeSpec,
  CellFillSpec,
  EdgesSpec,
  FillSpec,
  StrokeSideSpec,
  StrokeStyle,
} from "./spec.js";
import { normalizeAxisLimitsSpec } from "./validate-chart.js";
import {
  assertAllowedKeys,
  getOwnProperty,
  isPlainRecord,
  joinAstPath,
  keysOf,
  normalizeCellFillSpec,
  normalizeFillSpec,
  normalizeFiniteF64,
  normalizeFiniteNumber,
} from "./validate.js";

/** Ergonomic edge shorthand: uniform scalar, `[v, h]`, `[t, r, b, l]`, or partial edges. */
export type EdgesInput =
  | number
  | readonly [number, number]
  | readonly [number, number, number, number]
  | Partial<EdgesSpec>;

/** Ergonomic fill shorthand: color string (`solid`) or canonical `FillSpec`. */
export type FillInput = string | FillSpec;

/**
 * Ergonomic table cell fill shorthand: `null` -> `{ type: "none" }`, string -> `{ type: "solid", color }`,
 * or canonical `CellFillSpec` (never string-sniffing `"none"`).
 */
export type CellFillInput = null | string | CellFillSpec;

/** Ergonomic `box` stroke shorthand: uniform side or per-side `BoxStrokeSpec`. */
export type BoxStrokeInput = StrokeSideSpec | BoxStrokeSpec;

/** Ergonomic chart axis-limits shorthand: `[min, max]` tuple or canonical `AxisLimitsSpec`. */
export type AxisLimitsInput = AxisLimitsSpec | readonly [number, number];

const EDGES_KEYS = keysOf<EdgesSpec>({
  top: true,
  right: true,
  bottom: true,
  left: true,
});

const STROKE_SIDE_KEYS = keysOf<StrokeSideSpec>({
  weight: true,
  color: true,
  style: true,
});

const BOX_STROKE_SIDE_KEYS = keysOf<BoxStrokeSpec>({
  top: true,
  right: true,
  bottom: true,
  left: true,
});

function isReadonlyArray(value: unknown): value is readonly unknown[] {
  return Array.isArray(value);
}

export function normalizeEdgesInput(input: EdgesInput, astPath: string): EdgesSpec {
  if (typeof input === "number") {
    const value = normalizeFiniteNumber(input, astPath);
    return { top: value, right: value, bottom: value, left: value };
  }
  if (isReadonlyArray(input)) {
    const len: number = input.length;
    if (input.length === 2) {
      const vertical = normalizeFiniteNumber(input[0], joinAstPath(astPath, "top"));
      const horizontal = normalizeFiniteNumber(input[1], joinAstPath(astPath, "right"));
      return { top: vertical, right: horizontal, bottom: vertical, left: horizontal };
    }
    if (input.length === 4) {
      return {
        top: normalizeFiniteNumber(input[0], joinAstPath(astPath, "top")),
        right: normalizeFiniteNumber(input[1], joinAstPath(astPath, "right")),
        bottom: normalizeFiniteNumber(input[2], joinAstPath(astPath, "bottom")),
        left: normalizeFiniteNumber(input[3], joinAstPath(astPath, "left")),
      };
    }
    throw new F10Error(
      "INVALID_VALUE",
      `invalid edges tuple at \`${astPath}\`: expected length 2 or 4, got ${len}`,
      { astPath },
    );
  }
  if (!isPlainRecord(input)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid edges value at \`${astPath}\`: expected number, tuple, or edges object`,
      { astPath },
    );
  }
  assertAllowedKeys(input, EDGES_KEYS, "edges", astPath);
  return {
    top:
      input.top !== undefined ? normalizeFiniteNumber(input.top, joinAstPath(astPath, "top")) : 0,
    right:
      input.right !== undefined
        ? normalizeFiniteNumber(input.right, joinAstPath(astPath, "right"))
        : 0,
    bottom:
      input.bottom !== undefined
        ? normalizeFiniteNumber(input.bottom, joinAstPath(astPath, "bottom"))
        : 0,
    left:
      input.left !== undefined
        ? normalizeFiniteNumber(input.left, joinAstPath(astPath, "left"))
        : 0,
  };
}

export function normalizeFillInput(
  input: FillInput,
  astPath: string,
  seen: Set<object> = new Set(),
): FillSpec {
  if (typeof input === "string") {
    return { type: "solid", color: input };
  }
  return normalizeFillSpec(input, astPath, seen);
}

export function normalizeCellFillInput(
  input: CellFillInput,
  astPath: string,
  seen: Set<object> = new Set(),
): CellFillSpec {
  if (input === null) {
    return { type: "none" };
  }
  if (typeof input === "string") {
    return { type: "solid", color: input };
  }
  return normalizeCellFillSpec(input, astPath, seen);
}

function makeStrokeSide(weight: number, color: string, style?: StrokeStyle): StrokeSideSpec {
  return style !== undefined ? { weight, color, style } : { weight, color };
}

function isStrokeStyle(value: unknown): value is StrokeStyle {
  return value === "solid" || value === "dashed" || value === "dotted";
}

function normalizeStrokeSideInput(side: unknown, astPath: string): StrokeSideSpec {
  if (!isPlainRecord(side)) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${astPath}\`: expected object with \`weight\` and \`color\``,
      { astPath },
    );
  }
  for (const key of Object.keys(side)) {
    if (!STROKE_SIDE_KEYS.has(key)) {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke side at \`${astPath}\`: unknown property "${key}"`,
        { astPath },
      );
    }
  }
  const rawWeight: unknown = getOwnProperty(side, "weight");
  const rawColor: unknown = getOwnProperty(side, "color");
  const rawStyle: unknown = getOwnProperty(side, "style");

  if (typeof rawColor !== "string") {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${astPath}\`: requires string \`color\``,
      { astPath },
    );
  }
  if (typeof rawWeight !== "number") {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${astPath}\`: requires finite number \`weight\``,
      { astPath },
    );
  }
  const weight = normalizeFiniteNumber(rawWeight, joinAstPath(astPath, "weight"));
  if (rawStyle !== undefined && !isStrokeStyle(rawStyle)) {
    const stylePath = joinAstPath(astPath, "style");
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${stylePath}\`: expected "solid" | "dashed" | "dotted"`,
      { astPath: stylePath },
    );
  }
  return makeStrokeSide(weight, rawColor, rawStyle);
}

export function normalizeBoxStrokeInput(
  input: BoxStrokeInput,
  astPath: string,
): BoxStrokeSpec | undefined {
  if (!isPlainRecord(input)) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke at \`${astPath}\`: expected uniform or per-side stroke object`,
      { astPath },
    );
  }

  let hasUniformKey = false;
  let hasSideKey = false;
  for (const key of Object.keys(input)) {
    if (STROKE_SIDE_KEYS.has(key)) {
      hasUniformKey = true;
    } else if (BOX_STROKE_SIDE_KEYS.has(key)) {
      hasSideKey = true;
    } else {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${astPath}\`: unknown property "${key}"`,
        { astPath },
      );
    }
  }

  if (hasUniformKey && hasSideKey) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke at \`${astPath}\`: cannot mix uniform keys (weight, color, style) with per-side keys (top, right, bottom, left)`,
      { astPath },
    );
  }

  const uniformWeight: unknown = getOwnProperty(input, "weight");
  const uniformColor: unknown = getOwnProperty(input, "color");
  const uniformStyle: unknown = getOwnProperty(input, "style");

  const sideTop: unknown = getOwnProperty(input, "top");
  const sideRight: unknown = getOwnProperty(input, "right");
  const sideBottom: unknown = getOwnProperty(input, "bottom");
  const sideLeft: unknown = getOwnProperty(input, "left");

  if (hasUniformKey) {
    if (typeof uniformWeight !== "number" || typeof uniformColor !== "string") {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${astPath}\`: uniform stroke requires both \`weight\` and \`color\``,
        { astPath },
      );
    }
    if (uniformStyle !== undefined && !isStrokeStyle(uniformStyle)) {
      const stylePath = joinAstPath(astPath, "style");
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${stylePath}\`: expected "solid" | "dashed" | "dotted"`,
        { astPath: stylePath },
      );
    }
    const weight = normalizeFiniteNumber(uniformWeight, joinAstPath(astPath, "weight"));
    return {
      top: makeStrokeSide(weight, uniformColor, uniformStyle),
      right: makeStrokeSide(weight, uniformColor, uniformStyle),
      bottom: makeStrokeSide(weight, uniformColor, uniformStyle),
      left: makeStrokeSide(weight, uniformColor, uniformStyle),
    };
  }

  const hasSide =
    sideTop !== undefined ||
    sideRight !== undefined ||
    sideBottom !== undefined ||
    sideLeft !== undefined;

  if (!hasSide) {
    return undefined;
  }

  const out: {
    top?: StrokeSideSpec;
    right?: StrokeSideSpec;
    bottom?: StrokeSideSpec;
    left?: StrokeSideSpec;
  } = {};
  if (sideTop !== undefined) {
    out.top = normalizeStrokeSideInput(sideTop, joinAstPath(astPath, "top"));
  }
  if (sideRight !== undefined) {
    out.right = normalizeStrokeSideInput(sideRight, joinAstPath(astPath, "right"));
  }
  if (sideBottom !== undefined) {
    out.bottom = normalizeStrokeSideInput(sideBottom, joinAstPath(astPath, "bottom"));
  }
  if (sideLeft !== undefined) {
    out.left = normalizeStrokeSideInput(sideLeft, joinAstPath(astPath, "left"));
  }
  return out;
}

export function normalizeAxisLimitsInput(
  input: AxisLimitsInput,
  astPath: string,
  seen: Set<object> = new Set(),
): AxisLimitsSpec {
  if (isReadonlyArray(input)) {
    const len: number = input.length;
    if (input.length !== 2) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid axis limits tuple at \`${astPath}\`: expected length 2, got ${len}`,
        { astPath },
      );
    }
    const minPath = joinAstPath(astPath, "min");
    const maxPath = joinAstPath(astPath, "max");
    return {
      min: normalizeFiniteF64(input[0], minPath),
      max: normalizeFiniteF64(input[1], maxPath),
    };
  }
  return normalizeAxisLimitsSpec(input, astPath, seen);
}
