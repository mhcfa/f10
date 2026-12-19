import { expect } from "vitest";

import { F10Error, isF10Error } from "../../src/errors.js";
import type { ErrorCode } from "../../src/errors.js";
import type { DocumentSpec, NodeSpec } from "../../src/spec.js";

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
