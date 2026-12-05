import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["ts/tests/**/*.test.ts", "presets/*/tests/**/*.test.ts"],
    environment: "node",
  },
});
