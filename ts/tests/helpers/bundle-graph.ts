import { readFileSync } from "node:fs";
import { dirname, relative, resolve, sep } from "node:path";

import ts from "typescript";

export type GraphEdgeMode = "static" | "all";

export interface ComputedDynamicImport {
  readonly file: string;
  readonly expression: string;
}

export interface ModuleGraph {
  readonly files: readonly string[];
  readonly specifiers: readonly string[];
  readonly computedDynamicImports: readonly ComputedDynamicImport[];
}

const NODE_PATH_SEGMENT_RE = /(?:^|\/)node\//;

function compareCodeUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function isRequireCall(node: ts.CallExpression): boolean {
  const expr = node.expression;
  if (ts.isIdentifier(expr) && expr.text === "require") {
    return true;
  }
  if (ts.isPropertyAccessExpression(expr) && expr.name.text === "require") {
    return true;
  }
  if (
    ts.isElementAccessExpression(expr) &&
    ts.isStringLiteralLike(expr.argumentExpression) &&
    expr.argumentExpression.text === "require"
  ) {
    return true;
  }
  return false;
}

function traverseModuleGraph(
  entryFile: string,
  distDir: string,
  edgeMode: GraphEdgeMode,
  onSourceFile?: (file: string, sourceFile: ts.SourceFile) => void,
): ModuleGraph {
  const resolvedEntry = resolve(entryFile);
  const resolvedDistDir = resolve(distDir);
  const visited = new Set<string>();
  const specifiers = new Set<string>();
  const computedDynamicImports: ComputedDynamicImport[] = [];
  const queue: string[] = [resolvedEntry];

  while (queue.length > 0) {
    const file = queue.pop();
    if (file === undefined || visited.has(file)) {
      continue;
    }
    visited.add(file);

    const source = readFileSync(file, "utf8");
    const sourceFile = ts.createSourceFile(
      file,
      source,
      ts.ScriptTarget.ESNext,
      false,
      ts.ScriptKind.JS,
    );

    const recordSpecifier = (spec: string): void => {
      specifiers.add(spec);
      if (spec.startsWith(".")) {
        queue.push(resolve(dirname(file), spec));
      } else if (spec === "#f10-wasm") {
        queue.push(resolve(resolvedDistDir, "wasm/f10_wasm.js"));
      }
    };

    const visit = (node: ts.Node): void => {
      if (ts.isImportDeclaration(node) && ts.isStringLiteralLike(node.moduleSpecifier)) {
        recordSpecifier(node.moduleSpecifier.text);
      } else if (
        ts.isExportDeclaration(node) &&
        node.moduleSpecifier !== undefined &&
        ts.isStringLiteralLike(node.moduleSpecifier)
      ) {
        recordSpecifier(node.moduleSpecifier.text);
      } else if (
        edgeMode === "all" &&
        ts.isCallExpression(node) &&
        node.expression.kind === ts.SyntaxKind.ImportKeyword
      ) {
        const arg = node.arguments[0];
        if (arg !== undefined && ts.isStringLiteralLike(arg)) {
          recordSpecifier(arg.text);
        } else {
          computedDynamicImports.push({
            file,
            expression: node.getText(sourceFile),
          });
        }
      }
      ts.forEachChild(node, visit);
    };

    visit(sourceFile);
    onSourceFile?.(file, sourceFile);
  }

  computedDynamicImports.sort(
    (a, b) => compareCodeUnits(a.file, b.file) || compareCodeUnits(a.expression, b.expression),
  );

  return {
    files: [...visited].toSorted(compareCodeUnits),
    specifiers: [...specifiers].toSorted(compareCodeUnits),
    computedDynamicImports,
  };
}

/**
 * Traverses the ES module dependency graph rooted at `entryFile` using TypeScript's JS AST parser
 * (`ts.createSourceFile`), collecting resolved files, module specifiers, and (in `"all"` mode)
 * dynamic `import(...)` edges plus any computed dynamic `import(...)` expressions.
 */
export function collectModuleGraph(
  entryFile: string,
  distDir: string,
  edgeMode: GraphEdgeMode,
): ModuleGraph {
  return traverseModuleGraph(entryFile, distDir, edgeMode);
}

/**
 * Verifies symmetrically across every reachable file (static + dynamic imports, including WASM
 * glue) that a browser bundle contains zero computed dynamic imports, zero `node:` specifiers,
 * zero resolved files under `dist/node/`, zero `process`/`Buffer` identifiers, zero `require(...)`
 * calls, and zero string/no-substitution-template literals starting with `"node:"` or matching
 * `/(?:^|\/)node\//`.
 */
export function assertBrowserBundlePurity(entryFile: string, distDir: string): ModuleGraph {
  const resolvedDistDir = resolve(distDir);
  const violations: string[] = [];

  const graph = traverseModuleGraph(entryFile, resolvedDistDir, "all", (file, sourceFile) => {
    const rel = relative(resolvedDistDir, file).split(sep).join("/");
    if (rel === "node" || rel.startsWith("node/") || NODE_PATH_SEGMENT_RE.test(rel)) {
      violations.push(`resolved Node bundle file under dist/node/: ${rel}`);
    }

    const visit = (node: ts.Node): void => {
      if (ts.isIdentifier(node) && (node.text === "process" || node.text === "Buffer")) {
        violations.push(`forbidden Node global identifier "${node.text}" in ${file}`);
      } else if (ts.isCallExpression(node) && isRequireCall(node)) {
        violations.push(`forbidden require() call in ${file}: ${node.getText(sourceFile)}`);
      } else if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
        if (node.text.startsWith("node:") || NODE_PATH_SEGMENT_RE.test(node.text)) {
          violations.push(
            `forbidden Node specifier/path literal ${JSON.stringify(node.text)} in ${file}`,
          );
        }
      }
      ts.forEachChild(node, visit);
    };

    visit(sourceFile);
  });

  for (const computed of graph.computedDynamicImports) {
    violations.push(`computed dynamic import in ${computed.file}: ${computed.expression}`);
  }

  for (const spec of graph.specifiers) {
    if (spec.startsWith("node:")) {
      violations.push(`forbidden node: specifier "${spec}"`);
    }
  }

  if (violations.length > 0) {
    throw new Error(
      `Browser bundle purity check failed for ${entryFile}:\n- ${violations.join("\n- ")}`,
    );
  }

  return graph;
}
