import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const start = {
  "GET /api/sizes": [{ json: ["10x15"] }],
  "GET /api/saved": [{ json: ["Ana", "Juan"] }],
};

beforeEach(() => {
  location.hash = "";
});

const link = (name: string) =>
  within(screen.getByRole("navigation")).getByRole("link", { name });

test("the menu names the sections and marks the current one", async () => {
  const user = userEvent.setup();
  fakeApi(start);
  render(<App />);

  expect(await screen.findByRole("link", { name: "Mis fotos (2)" })).toBeInTheDocument();
  for (const name of ["Editar", "Imprimir", "Ayuda"]) expect(link(name)).toBeInTheDocument();
  expect(link("Editar")).toHaveAttribute("aria-current", "page");

  await user.click(link("Ayuda"));

  expect(await screen.findByRole("heading", { name: "Cómo usarlo" })).toBeInTheDocument();
  expect(link("Ayuda")).toHaveAttribute("aria-current", "page");
  expect(link("Editar")).not.toHaveAttribute("aria-current");
});

test("an unknown address shows the editor, and every page has a footer", () => {
  location.hash = "#nada";
  fakeApi(start);
  render(<App />);

  expect(screen.getByLabelText("Foto")).toBeVisible();
  expect(screen.getByRole("contentinfo")).toHaveTextContent("quedan en esta computadora");
});

test("the photo being edited is still there after visiting another section", async () => {
  const user = userEvent.setup();
  fakeApi({ ...start, "POST /api/photos": [{ json: { id: "p1", width: 30, height: 20 } }] });
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "a.png", { type: "image/png" }));
  await screen.findByRole("button", { name: "Procesar" });

  await user.click(link("Ayuda"));
  await screen.findByRole("heading", { name: "Cómo usarlo" });
  expect(screen.queryByRole("button", { name: "Procesar" })).not.toBeInTheDocument();
  await user.click(link("Editar"));

  expect(await screen.findByRole("button", { name: "Procesar" })).toBeVisible();
});
