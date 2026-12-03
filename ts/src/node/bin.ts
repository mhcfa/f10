#!/usr/bin/env node

import { createDefaultCliIo, runCli } from "./cli/index.js";

process.exitCode = await runCli(process.argv.slice(2), createDefaultCliIo());
