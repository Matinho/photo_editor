import { describe, expect, test, vi } from "vitest";
import { defaultRecipe, listSaved, savedUrl, waitForJob } from "./api";
import { fakeApi } from "./fake-api";

describe("waitForJob", () => {
  test.each([
    { state: "done", result: "a", mask: null, cutsPeople: false },
    { state: "failed", error: "sin personas" },
  ])("stops asking once the job is $state", async (last) => {
    const calls = fakeApi({
      "GET /api/jobs/1": [{ json: { state: "queued" } }, { json: { state: "running" } }, { json: last }],
    });

    await expect(waitForJob("1", 0)).resolves.toEqual(last);
    expect(calls).toHaveLength(3);
  });
});

test("an app that is not running is explained", async () => {
  vi.stubGlobal("fetch", async () => Promise.reject(new TypeError("Failed to fetch")));
  await expect(listSaved()).rejects.toThrow("La aplicación está apagada");
});

test("an error without a message still says something", async () => {
  vi.stubGlobal("fetch", async () => new Response("boom", { status: 500 }));
  await expect(listSaved()).rejects.toThrow("No se pudo completar (500)");
});

test("the default recipe is the normal mode in 10x15", () => {
  expect(defaultRecipe).toMatchObject({ mode: "normal", size: "10x15", blur: 14, center: null });
});

test("a saved photo with any name has its address", () => {
  expect(savedUrl("Día 1 #%")).toBe("/api/saved/D%C3%ADa%201%20%23%25");
});

test.each([
  [413, "La foto pesa más de 60 MB"],
  [422, "La aplicación no entendió el pedido"],
])("a plain %i is explained", async (status, message) => {
  vi.stubGlobal("fetch", async () => new Response("plain", { status }));
  await expect(listSaved()).rejects.toThrow(message);
});
