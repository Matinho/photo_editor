import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";

const api = {
  "GET /api/sizes": [{ json: ["10x15"] }],
  "GET /api/saved": [{ json: [] }],
  "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
  "POST /api/edits": [{ json: { job: "1" } }],
  "GET /api/jobs/1": [{ json: { state: "done", result: "r1", mask: null, cutsPeople: false } }],
};

const png = new File(["x"], "a.png", { type: "image/png" });
const button = (name: string) => screen.getByRole("button", { name });
const layer = () => screen.getByLabelText("Zona de marcas");
const shapes = () => layer().querySelectorAll("rect, polygon, polyline, circle, line").length;

beforeEach(() => {
  location.hash = "";
  // the photo is shown at half its size
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 150, 100));
});

async function start() {
  const user = userEvent.setup();
  const calls = fakeApi(api);
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), png);
  await screen.findByAltText("Original");
  const click = (clientX: number, clientY: number) =>
    user.pointer({ keys: "[MouseLeft]", target: layer(), coords: { clientX, clientY } });
  const drag = (from: [number, number], to: [number, number]) =>
    user.pointer([
      { keys: "[MouseLeft>]", target: layer(), coords: { clientX: from[0], clientY: from[1] } },
      { target: layer(), coords: { clientX: to[0], clientY: to[1] } },
      { keys: "[/MouseLeft]" },
    ]);
  const sent = async () => {
    await user.click(button("Procesar"));
    await screen.findByAltText("Resultado");
    const call = calls.filter((c) => c.url === "/api/edits").at(-1)!;
    return (call.body as { recipe: Record<string, unknown> }).recipe;
  };
  return { user, click, drag, sent };
}

test("a box, an area and a center are sent in photo pixels", async () => {
  const { user, click, drag, sent } = await start();

  await user.click(button("Persona"));
  await drag([10, 10], [50, 40]);
  await user.click(button("Borrar objeto"));
  await click(60, 60);
  await click(80, 60);
  expect(button("Cerrar zona")).toBeDisabled();
  await click(70, 90);
  await user.click(button("Cerrar zona"));
  await user.click(button("Centro"));
  await click(100, 50);

  expect(await sent()).toMatchObject({
    people_boxes: [{ x0: 20, y0: 20, x1: 100, y1: 80 }],
    erase: [[[120, 120], [160, 120], [140, 180]]],
    center: 200,
  });
});

test("marks can be undone or dropped, and each tool says how it is used", async () => {
  const { user, drag } = await start();
  await user.click(button("Persona"));
  expect(screen.getByText(/Arrastra un rectángulo/, { selector: "p" })).toBeVisible();
  await drag([10, 10], [50, 40]);
  await drag([60, 10], [90, 40]);
  expect(shapes()).toBe(2);

  await user.click(button("Deshacer"));
  expect(shapes()).toBe(1);
  await user.click(button("Borrar marcas"));
  expect(shapes()).toBe(0);
});

test("a mark the mode does not use is hidden and not sent, but kept", async () => {
  const { user, drag, sent } = await start();
  await user.click(button("Persona"));
  await drag([10, 10], [50, 40]);

  await user.selectOptions(screen.getByLabelText("Modo"), "Sin recortar");
  expect(screen.queryByRole("button", { name: "Persona" })).not.toBeInTheDocument();
  await user.click(button("Original"));
  expect(shapes()).toBe(0);
  expect(button("Deshacer")).toBeDisabled();
  expect((await sent()).people_boxes).toEqual([]);

  await user.selectOptions(screen.getByLabelText("Modo"), "Desenfocado");
  expect((await sent()).people_boxes).toHaveLength(1);
});

test("marking happens on the original, and a new photo starts clean", async () => {
  const { user, drag, sent } = await start();
  await user.click(button("Persona"));
  await drag([10, 10], [50, 40]);
  await sent();
  expect(screen.queryByLabelText("Zona de marcas")).not.toBeInTheDocument();

  await user.click(button("Centro"));
  expect(screen.getByAltText("Original")).toBeInTheDocument();

  await user.upload(screen.getByLabelText("Foto"), png);
  await screen.findByAltText("Original");
  expect(shapes()).toBe(0);
});

test("choosing a tool never throws away the area being drawn", async () => {
  const { user, click, sent } = await start();
  const triangle = async () => {
    await click(60, 60);
    await click(80, 60);
    await click(70, 90);
  };

  await user.click(button("Borrar objeto"));
  await triangle();
  expect(screen.getByText(/Falta cerrar la zona/)).toBeVisible();
  await user.click(button("Borrar objeto"));
  expect(shapes()).toBe(4);

  await user.click(button("No es persona"));
  expect(screen.queryByText(/Falta cerrar la zona/)).not.toBeInTheDocument();
  expect((await sent()).erase).toHaveLength(1);
});

test("a photo dropped over the one being edited replaces it", async () => {
  const { user, drag } = await start();
  await user.click(button("Persona"));
  await drag([10, 10], [50, 40]);

  const handled = !fireEvent.drop(screen.getByAltText("Original"), { dataTransfer: { files: [png] } });

  expect(handled).toBe(true);
  await screen.findByAltText("Original");
  await vi.waitFor(() => expect(shapes()).toBe(0));
});

test("a blur left out of range does not reach a mode without blur", async () => {
  const { user, sent } = await start();
  await user.clear(screen.getByLabelText("Desenfoque"));
  await user.type(screen.getByLabelText("Desenfoque"), "60");
  await user.selectOptions(screen.getByLabelText("Modo"), "Sin recortar");

  expect((await sent()).blur).toBe(14);
});
