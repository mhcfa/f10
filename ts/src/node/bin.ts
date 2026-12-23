#!/usr/bin/env node

import { createDefaultCliIo, runCli } from "./cli/index.js";

const abortController = new AbortController();
let terminationSignal: "SIGINT" | "SIGTERM" | undefined;

const onSignal = (sig: "SIGINT" | "SIGTERM"): void => {
  if (terminationSignal !== undefined) {
    process.exit(sig === "SIGINT" ? 130 : 143);
  }
  terminationSignal = sig;
  abortController.abort(new Error(`received ${sig}`));
};

const onSigint = (): void => onSignal("SIGINT");
const onSigterm = (): void => onSignal("SIGTERM");

process.on("SIGINT", onSigint);
process.on("SIGTERM", onSigterm);

try {
  const exitCode = await runCli(process.argv.slice(2), createDefaultCliIo(abortController.signal));
  process.exitCode =
    terminationSignal === "SIGINT" ? 130 : terminationSignal === "SIGTERM" ? 143 : exitCode;
} finally {
  process.off("SIGINT", onSigint);
  process.off("SIGTERM", onSigterm);
}
