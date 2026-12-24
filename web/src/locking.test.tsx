import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const png = new File(["x"], "a.png", { type: "image/png" });

beforeEach(() => {
  location.hash = "";
});

afterEach(() => {
  vi.useRealTimers();
});

/** An edit that stays running until `finish` is called. */
async function running(end: object = { state: "done", result: "r1", mask: null, cutsPeople: false }) {
  const user = userEvent.setup();
  const calls = fakeApi({
    "GET /api/sizes": [{ json: ["10x15"] }],
    "GET /api/saved": [{ json: [] }],
    "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
    "POST /api/edits": [{ json: { job: "1" } }],
    "GET /api/jobs/1": [{ json: end }],
  });
  const answer = globalThis.fetch;
  let finish = () => {};
  const gate = new Promise<void>((done) => (finish = done));
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    if (url === "/api/jobs/1") await gate;
    return answer(url, init);
  });
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), png);
  await user.click(await screen.findByRole("button", { name: "Persona" }));
  await user.click(screen.getByRole("button", { name: "Procesar" }));
  return { user, calls, finish: () => act(async () => finish()) };
}

const menu = () => screen.getByRole("navigation");

test("nothing of the photo can be changed while it is being processed", async () => {
  const { calls, finish } = await running();

  for (const label of ["Foto", "Tamaño", "Modo", "Desenfoque", "Luz"]) {
    expect(screen.getByLabelText(label)).toBeDisabled();
  }
  expect(screen.getByRole("button", { name: "Persona" })).toBeDisabled();
  expect(screen.getByRole("button", { name: /Procesando/ })).toBeDisabled();
  expect(screen.getByLabelText("Zona de marcas")).not.toHaveClass("cursor-crosshair");
  fireEvent.drop(screen.getByAltText("Original"), { dataTransfer: { files: [png] } });
  expect(calls.filter((c) => c.url === "/api/photos")).toHaveLength(1);

  await finish();

  expect(await screen.findByAltText("Resultado")).toBeInTheDocument();
  expect(screen.getByLabelText("Foto")).toBeEnabled();
  expect(screen.getByLabelText("Modo")).toBeEnabled();
});

test("the menu says it is working and, from elsewhere, that it finished", async () => {
  const { user, finish } = await running();
  expect(within(menu()).getByRole("link", { name: "Editar (procesando...)" })).toBeInTheDocument();

  await user.click(within(menu()).getByRole("link", { name: "Ayuda" }));
  await screen.findByRole("heading", { name: "Cómo usarlo" });
  await finish();

  const done = await within(menu()).findByRole("link", { name: "Editar (listo)" });
  await user.click(done);
  expect(await within(menu()).findByRole("link", { name: "Editar" })).toBeInTheDocument();
  expect(screen.getByAltText("Resultado")).toBeVisible();
});

test("the time waited is shown", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await running();
  await act(async () => vi.advanceTimersByTimeAsync(3000));

  expect(screen.getByText(/Van \d+ s/)).not.toHaveTextContent("Van 0 s");
});

test("a failed edit gives the editor back", async () => {
  const { finish } = await running({ state: "failed", error: "sin personas" });

  await finish();

  expect(await screen.findByRole("alert")).toHaveTextContent("sin personas");
  expect(screen.getByLabelText("Foto")).toBeEnabled();
  expect(screen.getByRole("button", { name: "Procesar" })).toBeEnabled();
  expect(within(menu()).getByRole("link", { name: "Editar" })).toBeInTheDocument();
});
