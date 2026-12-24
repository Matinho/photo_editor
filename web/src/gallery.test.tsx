import { render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const saved = (names: string[]) => ({
  "GET /api/sizes": [{ json: ["10x15"] }],
  "GET /api/saved": [{ json: names }],
});

beforeEach(() => {
  location.hash = "#fotos";
});

test("Mis fotos shows each saved photo with its name", async () => {
  fakeApi(saved(["Ana", "Día 1"]));
  render(<App />);

  expect(await screen.findByRole("img", { name: "Ana" })).toHaveAttribute("src", "/api/saved/Ana");
  expect(screen.getByRole("img", { name: "Día 1" })).toHaveAttribute(
    "src",
    "/api/saved/D%C3%ADa%201",
  );
});

test("an empty gallery says so and leads back to the editor", () => {
  fakeApi(saved([]));
  render(<App />);

  const gallery = screen.getByRole("heading", { name: "Mis fotos" }).closest("section")!;
  expect(gallery).toHaveTextContent("Todavía no hay fotos guardadas.");
  expect(within(gallery).getByRole("link", { name: "Editar una foto" })).toHaveAttribute(
    "href",
    "#editar",
  );
});

test("Imprimir shows a thumbnail per photo and how to print", async () => {
  location.hash = "#imprimir";
  fakeApi(saved(["Ana"]));
  render(<App />);

  const copies = await screen.findByLabelText("Copias de Ana");
  const row = copies.closest("li")!;
  expect(row.querySelector("img")).toHaveAttribute("src", "/api/saved/Ana");
  expect(row.querySelector("img")).toHaveAttribute("alt", "");
  expect(copies.closest("section")).toHaveTextContent("a tamaño real (100 %), sin ajustar");
  expect(screen.queryByRole("link", { name: "Descargar PDF" })).not.toBeInTheDocument();
});
