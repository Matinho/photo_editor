import { defineConfig } from "@playwright/test";

/** Runs against the running app: `docker compose up` first. */
export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: process.env["APP_URL"] ?? "http://127.0.0.1:8000" },
});
