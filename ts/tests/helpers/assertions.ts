import { expect } from "vitest";

import { F10Error, isF10Error } from "../../src/errors.js";
import type { ErrorCode } from "../../src/errors.js";
import type { DocumentSpec, NodeSpec } from "../../src/spec.js";
import type { RenderUnit } from "../../src/video/timeline/types.js";

export type FrameRenderUnit = Extract<RenderUnit, { readonly type: "frame" }>;

export function assertFrameUnit(unit: RenderUnit | undefined, label?: string): FrameRenderUnit {
  expect(unit?.type, label).toBe("frame");
  if (unit?.type !== "frame") {
    throw new Error(
      label !== undefined
        ? `expected frame render unit for ${label}, got ${String(unit?.type)}`
        : `expected frame render unit, got ${String(unit?.type)}`,
    );
  }
  return unit;
}

export function assertDefined<T>(value: T | undefined, label?: string): T {
  expect(value, label).toBeDefined();
  if (value === undefined) {
    throw new Error(
      label !== undefined ? `expected ${label} to be defined` : "expected value to be defined",
    );
  }
  return value;
}

export function assertNonNullObject(value: unknown, label?: string): object {
  expect(typeof value, label).toBe("object");
  expect(value, label).not.toBeNull();
  if (typeof value !== "object" || value === null) {
    throw new Error(
      label !== undefined
        ? `expected non-null object for ${label}, got ${String(value)}`
        : `expected non-null object, got ${String(value)}`,
    );
  }
  return value;
}

export function assertChartNode(
  node: NodeSpec | undefined,
  label?: string,
): Extract<NodeSpec, { readonly type: "chart" }> {
  expect(node?.type, label).toBe("chart");
  if (node?.type !== "chart") {
    throw new Error(
      label !== undefined
        ? `expected chart node for ${label}, got ${String(node?.type)}`
        : `expected chart node, got ${String(node?.type)}`,
    );
  }
  return node;
}

export function baseDoc(root?: NodeSpec): DocumentSpec {
  return {
    defaultPageSize: { width: 960, height: 540 },
    themes: {
      light: {
        colors: { ink: "#111827", bg: "#ffffff" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
          },
        },
        tableStyles: {
          basic: {
            cellPadding: { top: 4, right: 6, bottom: 4, left: 6 },
            textStyle: "body",
          },
        },
      },
    },
    defaultTheme: "light",
    pages: [{ type: "page", ...(root !== undefined ? { root } : {}) }],
  };
}

export function expectInvalidValueAt(fn: () => unknown, expectedAstPath: string): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(INVALID_VALUE), got ${String(caught)}`);
  }
  expect(caught.name).toBe("F10Error");
  expect(caught.code).toBe("INVALID_VALUE");
  expect(caught.astPath).toBe(expectedAstPath);
  expect(Object.hasOwn(caught, "astPath")).toBe(true);
  expect(caught.message.length).toBeGreaterThan(0);
  return caught;
}

export function assertNoUndefinedOwnProperties(value: unknown, path = "$"): void {
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i += 1) {
      assertNoUndefinedOwnProperties(value[i], `${path}[${i}]`);
    }
    return;
  }
  if (typeof value === "object" && value !== null) {
    for (const [key, entry] of Object.entries(value)) {
      expect(entry, `unexpected undefined property at ${path}.${key}`).not.toBeUndefined();
      assertNoUndefinedOwnProperties(entry, `${path}.${key}`);
    }
  }
}

export function invoke(
  fn: (...args: never[]) => unknown,
  ...args: readonly unknown[]
): () => unknown {
  return (): unknown => Reflect.apply(fn, undefined, args);
}

export function expectF10Error(fn: () => unknown, expectedCode: ErrorCode): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error("expected F10Error");
  }
  expect(caught.name).toBe("F10Error");
  expect(caught.code).toBe(expectedCode);
  expect(caught.message.length).toBeGreaterThan(0);
  return caught;
}
