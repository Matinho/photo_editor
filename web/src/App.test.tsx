import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const start = {
  "GET /api/sizes": [{ json: ["10x15", "13x18"] }],
  "GET /api/saved": [{ json: [] }],
};

beforeEach(() => {
  location.hash = "";
});

test("uploads a photo, edits it with the chosen settings and saves it", async () => {
  const user = userEvent.setup();
  const calls = fakeApi({
    ...start,
    "GET /api/saved": [{ json: [] }, { json: ["Regalo"] }],
    "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
    "POST /api/edits": [{ json: { job: "1" } }],
    "GET /api/jobs/1": [{ json: { state: "done", result: "r1", mask: "m1", cutsPeople: true } }],
    "POST /api/saved": [{ json: {} }],
  });
  render(<App />);

  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "a.jpg", { type: "image/jpeg" }));
  await user.selectOptions(await screen.findByLabelText("Tamaño"), "13x18");
  await user.click(screen.getByLabelText("Luz"));
  await user.selectOptions(screen.getByLabelText("Modo"), "natural");
  await user.clear(screen.getByLabelText("Desenfoque"));
  await user.type(screen.getByLabelText("Desenfoque"), "4");
  await user.click(screen.getByRole("button", { name: "Procesar" }));

  expect(await screen.findByAltText("Resultado")).toHaveAttribute("src", "/api/images/r1");
  expect(calls.find((c) => c.url === "/api/edits")?.body).toEqual({
    photo: "p1",
    recipe: {
      mode: "natural",
      size: "13x18",
      blur: 4,
      light: true,
      haze: false,
      glare: false,
      detail: false,
      center: null,
      people_boxes: [],
      background: [],
      erase: [],
      front: [],
      calm: [],
    },
  });
  expect(screen.getByRole("alert")).toHaveTextContent("corta parte de las personas");

  await user.click(screen.getByRole("button", { name: "Recorte" }));
  expect(screen.getByAltText("Recorte de personas")).toHaveAttribute("src", "/api/images/m1");

  await user.clear(screen.getByLabelText("Nombre"));
  await user.type(screen.getByLabelText("Nombre"), "Regalo");
  await user.click(screen.getByRole("button", { name: "Guardar en Mis fotos" }));

  expect(await screen.findByLabelText("Copias de Regalo")).toBeInTheDocument();
});

test("shows what the API refused", async () => {
  const user = userEvent.setup();
  fakeApi({
    ...start,
    "POST /api/photos": [{ status: 400, json: { error: "el archivo no es una foto válida" } }],
  });
  render(<App />);

  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "a.png", { type: "image/png" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("el archivo no es una foto válida");
});

test("shows why an edit failed", async () => {
  const user = userEvent.setup();
  fakeApi({
    ...start,
    "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
    "POST /api/edits": [{ json: { job: "1" } }],
    "GET /api/jobs/1": [{ json: { state: "failed", error: "usa el modo Sin recortar" } }],
  });
  render(<App />);

  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "a.png", { type: "image/png" }));
  await user.click(await screen.findByRole("button", { name: "Procesar" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("usa el modo Sin recortar");
});

test("the sheet needs a chosen photo and offers the PDF", async () => {
  const user = userEvent.setup();
  const calls = fakeApi({
    ...start,
    "GET /api/saved": [{ json: ["Ana", "Juan"] }],
    "POST /api/sheets": [{ json: {} }],
  });
  URL.createObjectURL = () => "blob:sheet";
  location.hash = "#imprimir";
  render(<App />);

  const make = screen.getByRole("button", { name: "Crear hoja PDF" });
  expect(make).toBeDisabled();
  await user.type(await screen.findByLabelText("Copias de Juan"), "2");
  await user.click(make);

  expect(await screen.findByRole("link", { name: "Descargar PDF" })).toHaveAttribute("href", "blob:sheet");
  expect(calls.find((c) => c.url === "/api/sheets")?.body).toEqual({
    items: [{ name: "Juan", size: "10x15", copies: 2 }],
  });
});

const png = (name: string) => new File(["x"], name, { type: "image/png" });

test("the previous photo cannot be edited while another one uploads or after it is refused", async () => {
  const user = userEvent.setup();
  fakeApi({
    ...start,
    "POST /api/photos": [
      { json: { id: "p1", width: 300, height: 200 } },
      { status: 400, json: { error: "el archivo no es una foto válida" } },
    ],
  });
  const answer = globalThis.fetch;
  let release = () => {};
  let uploads = 0;
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    if (url === "/api/photos" && ++uploads === 2) await new Promise<void>((done) => (release = done));
    return answer(url, init);
  });
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), png("a.png"));
  await screen.findByRole("button", { name: "Procesar" });

  await user.upload(screen.getByLabelText("Foto"), png("b.png"));

  expect(screen.queryByRole("button", { name: "Procesar" })).not.toBeInTheDocument();
  expect(screen.getByLabelText("Foto")).toBeDisabled();
  expect(screen.getByRole("status")).toHaveTextContent("Subiendo");
  release();
  expect(await screen.findByRole("alert")).toHaveTextContent("no es una foto válida");
  expect(screen.queryByRole("button", { name: "Procesar" })).not.toBeInTheDocument();
  expect(screen.getByLabelText("Foto")).toBeEnabled();
});

test("a PDF made with other copies or size is no longer offered", async () => {
  const user = userEvent.setup();
  fakeApi({ ...start, "GET /api/saved": [{ json: ["Juan"] }], "POST /api/sheets": [{ json: {} }] });
  const revoked: string[] = [];
  URL.createObjectURL = () => "blob:sheet";
  URL.revokeObjectURL = (url) => void revoked.push(url);
  location.hash = "#imprimir";
  render(<App />);
  const copies = await screen.findByLabelText("Copias de Juan");
  const make = screen.getByRole("button", { name: "Crear hoja PDF" });
  const link = () => screen.queryByRole("link", { name: "Descargar PDF" });
  await user.type(copies, "1");
  await user.click(make);
  expect(await screen.findByRole("link", { name: "Descargar PDF" })).toBeInTheDocument();

  await user.type(copies, "2");
  expect(link()).not.toBeInTheDocument();
  expect(revoked).toEqual(["blob:sheet"]);

  await user.click(make);
  await screen.findByRole("link", { name: "Descargar PDF" });
  await user.selectOptions(screen.getByLabelText("Tamaño en la hoja"), "13x18");
  expect(link()).not.toBeInTheDocument();
});
