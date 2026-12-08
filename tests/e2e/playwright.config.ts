import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  timeout: 90_000,
  expect: { timeout: 30_000 },
  reporter: [["list"], ["junit", { outputFile: process.env.JUNIT_OUT ?? "results/junit.xml" }]],
  use: {
    baseURL: process.env.WEB_URL ?? "http://localhost:8080",
    channel: process.env.PW_CHANNEL || undefined, // "chrome" uses the installed Chrome, empty uses the bundled Chromium (CI)
    screenshot: "off",
  },
});
