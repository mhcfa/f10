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
      const vertical = normalizeFiniteNumber(input[0], `${astPath}.top`);
      const horizontal = normalizeFiniteNumber(input[1], `${astPath}.right`);
      return { top: vertical, right: horizontal, bottom: vertical, left: horizontal };
    }
    if (input.length === 4) {
      return {
        top: normalizeFiniteNumber(input[0], `${astPath}.top`),
        right: normalizeFiniteNumber(input[1], `${astPath}.right`),
        bottom: normalizeFiniteNumber(input[2], `${astPath}.bottom`),
        left: normalizeFiniteNumber(input[3], `${astPath}.left`),
      };
    }
    throw new F10Error(
      "INVALID_VALUE",
      `invalid edges tuple at \`${astPath}\`: expected length 2 or 4, got ${len}`,
      { astPath },
    );
  }
  if (typeof input !== "object" || input === null) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid edges value at \`${astPath}\`: expected number, tuple, or edges object`,
      { astPath },
    );
  }
  return {
    top: input.top !== undefined ? normalizeFiniteNumber(input.top, `${astPath}.top`) : 0,
    right: input.right !== undefined ? normalizeFiniteNumber(input.right, `${astPath}.right`) : 0,
    bottom:
      input.bottom !== undefined ? normalizeFiniteNumber(input.bottom, `${astPath}.bottom`) : 0,
    left: input.left !== undefined ? normalizeFiniteNumber(input.left, `${astPath}.left`) : 0,
  };
}

export function normalizeFillInput(input: FillInput, astPath: string): FillSpec {
  if (typeof input === "string") {
    return { type: "solid", color: input };
  }
  return normalizeFillSpec(input, astPath);
}

export function normalizeCellFillInput(input: CellFillInput, astPath: string): CellFillSpec {
  if (input === null) {
    return { type: "none" };
  }
  if (typeof input === "string") {
    return { type: "solid", color: input };
  }
  return normalizeCellFillSpec(input, astPath);
}

function makeStrokeSide(weight: number, color: string, style?: StrokeStyle): StrokeSideSpec {
  return style !== undefined ? { weight, color, style } : { weight, color };
}

function isStrokeStyle(value: unknown): value is StrokeStyle {
  return value === "solid" || value === "dashed" || value === "dotted";
}

function normalizeStrokeSideInput(side: unknown, astPath: string): StrokeSideSpec {
  if (typeof side !== "object" || side === null || Array.isArray(side)) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${astPath}\`: expected object with \`weight\` and \`color\``,
      { astPath },
    );
  }
  const rawWeight: unknown = "weight" in side ? side.weight : undefined;
  const rawColor: unknown = "color" in side ? side.color : undefined;
  const rawStyle: unknown = "style" in side ? side.style : undefined;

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
  const weight = normalizeFiniteNumber(rawWeight, `${astPath}.weight`);
  if (rawStyle !== undefined && !isStrokeStyle(rawStyle)) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke side at \`${astPath}.style\`: expected "solid" | "dashed" | "dotted"`,
      { astPath: `${astPath}.style` },
    );
  }
  return makeStrokeSide(weight, rawColor, rawStyle);
}

export function normalizeBoxStrokeInput(
  input: BoxStrokeInput,
  astPath: string,
): BoxStrokeSpec | undefined {
  if (typeof input !== "object" || input === null || Array.isArray(input)) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke at \`${astPath}\`: expected uniform or per-side stroke object`,
      { astPath },
    );
  }

  const uniformWeight: unknown = "weight" in input ? input.weight : undefined;
  const uniformColor: unknown = "color" in input ? input.color : undefined;
  const uniformStyle: unknown = "style" in input ? input.style : undefined;

  const sideTop: unknown = "top" in input ? input.top : undefined;
  const sideRight: unknown = "right" in input ? input.right : undefined;
  const sideBottom: unknown = "bottom" in input ? input.bottom : undefined;
  const sideLeft: unknown = "left" in input ? input.left : undefined;

  const hasUniform =
    uniformWeight !== undefined || uniformColor !== undefined || uniformStyle !== undefined;
  const hasSide =
    sideTop !== undefined ||
    sideRight !== undefined ||
    sideBottom !== undefined ||
    sideLeft !== undefined;

  if (hasUniform && hasSide) {
    throw new F10Error(
      "INVALID_BOX_STROKE",
      `invalid box stroke at \`${astPath}\`: cannot mix uniform keys (weight, color, style) with per-side keys (top, right, bottom, left)`,
      { astPath },
    );
  }

  if (hasUniform) {
    if (typeof uniformWeight !== "number" || typeof uniformColor !== "string") {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${astPath}\`: uniform stroke requires both \`weight\` and \`color\``,
        { astPath },
      );
    }
    if (uniformStyle !== undefined && !isStrokeStyle(uniformStyle)) {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${astPath}.style\`: expected "solid" | "dashed" | "dotted"`,
        { astPath: `${astPath}.style` },
      );
    }
    const weight = normalizeFiniteNumber(uniformWeight, `${astPath}.weight`);
    return {
      top: makeStrokeSide(weight, uniformColor, uniformStyle),
      right: makeStrokeSide(weight, uniformColor, uniformStyle),
      bottom: makeStrokeSide(weight, uniformColor, uniformStyle),
      left: makeStrokeSide(weight, uniformColor, uniformStyle),
    };
  }

  if (!hasSide) {
    if (Object.entries(input).some(([, value]) => value !== undefined)) {
      throw new F10Error(
        "INVALID_BOX_STROKE",
        `invalid box stroke at \`${astPath}\`: expected uniform keys (weight, color, style) or per-side keys (top, right, bottom, left)`,
        { astPath },
      );
    }
    return undefined;
  }

  const out: {
    top?: StrokeSideSpec;
    right?: StrokeSideSpec;
    bottom?: StrokeSideSpec;
    left?: StrokeSideSpec;
  } = {};
  if (sideTop !== undefined) {
    out.top = normalizeStrokeSideInput(sideTop, `${astPath}.top`);
  }
  if (sideRight !== undefined) {
    out.right = normalizeStrokeSideInput(sideRight, `${astPath}.right`);
  }
  if (sideBottom !== undefined) {
    out.bottom = normalizeStrokeSideInput(sideBottom, `${astPath}.bottom`);
  }
  if (sideLeft !== undefined) {
    out.left = normalizeStrokeSideInput(sideLeft, `${astPath}.left`);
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
    const minPath = astPath.length === 0 ? "min" : `${astPath}.min`;
    const maxPath = astPath.length === 0 ? "max" : `${astPath}.max`;
    return {
      min: normalizeFiniteF64(input[0], minPath),
      max: normalizeFiniteF64(input[1], maxPath),
    };
  }
  return normalizeAxisLimitsSpec(input, astPath, seen);
}
