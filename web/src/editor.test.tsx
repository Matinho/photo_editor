import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const api = {
  "GET /api/sizes": [{ json: ["10x15"] }],
  "GET /api/saved": [{ json: [] }],
  "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
  "POST /api/edits": [{ json: { job: "1" } }],
  "GET /api/jobs/1": [{ json: { state: "done", result: "r1", mask: "m1", cutsPeople: false } }],
  "POST /api/saved": [{ json: {} }],
};

const png = new File(["x"], "a.png", { type: "image/png" });
const step = () => screen.getByRole("listitem", { current: "step" });

beforeEach(() => {
  location.hash = "";
});

test("the steps follow what has been done, and the views switch the picture", async () => {
  const user = userEvent.setup();
  fakeApi(api);
  render(<App />);
  expect(step()).toHaveTextContent("Sube una foto");

  await user.upload(screen.getByLabelText("Foto"), png);
  expect(await screen.findByAltText("Original")).toHaveAttribute("src", "/api/images/p1");
  expect(step()).toHaveTextContent("Ajusta");

  await user.click(screen.getByRole("button", { name: "Procesar" }));
  expect(await screen.findByAltText("Resultado")).toBeInTheDocument();
  expect(step()).toHaveTextContent("Guarda");
  const view = (name: string) => screen.getByRole("button", { name });
  expect(view("Resultado")).toHaveAttribute("aria-pressed", "true");

  await user.click(view("Original"));
  expect(screen.getByAltText("Original")).toBeInTheDocument();
  expect(screen.queryByAltText("Resultado")).not.toBeInTheDocument();
  await user.click(view("Recorte"));
  expect(screen.getByAltText("Recorte de personas")).toHaveAttribute("src", "/api/images/m1");
});

test("a dropped photo is uploaded and another kind of file is refused", async () => {
  const calls = fakeApi(api);
  render(<App />);
  const zone = screen.getByRole("region", { name: "Zona para soltar la foto" });

  fireEvent.drop(zone, { dataTransfer: { files: [new File(["x"], "a.gif", { type: "image/gif" })] } });
  expect(await screen.findByRole("alert")).toHaveTextContent("solo se aceptan fotos JPG o PNG");
  expect(calls.some((c) => c.url === "/api/photos")).toBe(false);

  fireEvent.drop(zone, { dataTransfer: { files: [png] } });
  expect(await screen.findByAltText("Original")).toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("each mode offers only the settings it uses", async () => {
  const user = userEvent.setup();
  fakeApi(api);
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), png);
  const mode = await screen.findByLabelText("Modo");
  expect(screen.getByLabelText("Desenfoque")).toBeInTheDocument();
  expect(screen.getByLabelText("Luz")).toBeInTheDocument();

  await user.selectOptions(mode, "Natural");
  expect(screen.getByLabelText("Desenfoque")).toBeInTheDocument();
  expect(screen.queryByLabelText("Luz")).not.toBeInTheDocument();

  await user.selectOptions(mode, "Sin recortar");
  expect(screen.queryByLabelText("Desenfoque")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("Luz")).not.toBeInTheDocument();
});

test("pressing Guardar twice saves once", async () => {
  const user = userEvent.setup();
  const calls = fakeApi(api);
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), png);
  await user.click(await screen.findByRole("button", { name: "Procesar" }));
  await user.clear(await screen.findByLabelText("Nombre"));
  await user.type(screen.getByLabelText("Nombre"), "Regalo");

  await user.dblClick(screen.getByRole("button", { name: "Guardar en Mis fotos" }));

  expect(await screen.findByRole("status")).toHaveTextContent("Guardada en Mis fotos");
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(calls.filter((c) => c.url === "/api/saved" && c.method === "POST")).toHaveLength(1);
});
