import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const start = {
  "GET /api/sizes": [{ json: ["10x15", "13x18"] }],
  "GET /api/saved": [{ json: [] }],
};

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
  await user.selectOptions(screen.getByLabelText("Modo"), "natural");
  await user.clear(screen.getByLabelText("Desenfoque"));
  await user.type(screen.getByLabelText("Desenfoque"), "4");
  await user.click(screen.getByLabelText("Luz"));
  await user.type(screen.getByLabelText("Centro horizontal (px)"), "150");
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
      center: 150,
    },
  });
  expect(screen.getByRole("alert")).toHaveTextContent("corta parte de las personas");

  await user.click(screen.getByLabelText("Ver recorte de personas"));
  expect(screen.getByAltText("Recorte de personas")).toHaveAttribute("src", "/api/images/m1");

  await user.type(screen.getByLabelText("Nombre"), "Regalo");
  await user.click(screen.getByRole("button", { name: "Guardar" }));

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
    "GET /api/jobs/1": [{ json: { state: "failed", error: "prueba el modo entero" } }],
  });
  render(<App />);

  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "a.png", { type: "image/png" }));
  await user.click(await screen.findByRole("button", { name: "Procesar" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("prueba el modo entero");
});

test("the sheet needs a chosen photo and offers the PDF", async () => {
  const user = userEvent.setup();
  const calls = fakeApi({
    ...start,
    "GET /api/saved": [{ json: ["Ana", "Juan"] }],
    "POST /api/sheets": [{ json: {} }],
  });
  URL.createObjectURL = () => "blob:sheet";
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
