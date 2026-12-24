import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { fakeApi } from "./fake-api";
import { suggestName } from "./features/edit/names";

const api = {
  "GET /api/sizes": [{ json: ["10x15"] }],
  "GET /api/saved": [{ json: ["playa 10x15"] }],
  "POST /api/photos": [{ json: { id: "p1", width: 300, height: 200 } }],
  "POST /api/edits": [{ json: { job: "1" } }],
  "GET /api/jobs/1": [{ json: { state: "done", result: "r1", mask: null, cutsPeople: false } }],
  "GET /api/images/r1": [{ json: "bytes" }],
  "POST /api/saved": [{ json: {} }],
};

beforeEach(() => {
  location.hash = "";
});

afterEach(() => {
  Reflect.deleteProperty(window, "showSaveFilePicker");
});

async function processed() {
  const user = userEvent.setup();
  const calls = fakeApi(api);
  render(<App />);
  await user.upload(screen.getByLabelText("Foto"), new File(["x"], "playa.jpg", { type: "image/jpeg" }));
  await user.click(await screen.findByRole("button", { name: "Procesar" }));
  await screen.findByLabelText("Nombre");
  return { user, calls };
}

const picker = (result: "ok" | "cancel" | "fail") => {
  const written: unknown[] = [];
  const show = vi.fn(async (_options: { suggestedName: string }) => {
    if (result === "cancel") throw new DOMException("closed", "AbortError");
    return {
      createWritable: async () => ({
        write: async (data: unknown) => {
          if (result === "fail") throw new Error("disk full");
          written.push(data);
        },
        close: async () => {},
      }),
    };
  });
  Object.assign(window, { showSaveFilePicker: show });
  return { show, written };
};

const copy = () => screen.getByRole("button", { name: "Guardar una copia en..." });

test("a name is suggested from the file and the size, free of the saved ones", () => {
  expect(suggestName("IMG-1.jpg", "10x15", [])).toBe("IMG-1 10x15");
  expect(suggestName("playa.jpg", "10x15", ["Playa 10x15"])).toBe("playa 10x15 (2)");
  expect(suggestName("playa.jpg", "10x15", ["playa 10x15", "playa 10x15 (2)"])).toBe("playa 10x15 (3)");
  expect(suggestName('..a/b:c*d?"e<f>g|h . .png', "13x18", [])).toBe("abcdefgh 13x18");
  expect(suggestName(".jpg", "10x15", [])).toBe("foto 10x15");
  expect(suggestName(`${"a".repeat(300)}.jpg`, "10x15", []).length).toBeLessThanOrEqual(100);
});

test("the suggested name is ready to save", async () => {
  const { user, calls } = await processed();
  expect(screen.getByLabelText("Nombre")).toHaveValue("playa 10x15 (2)");

  await user.click(screen.getByRole("button", { name: "Guardar en Mis fotos" }));

  expect(await screen.findByRole("status")).toHaveTextContent("Guardada en Mis fotos");
  expect(calls.find((c) => c.url === "/api/saved" && c.method === "POST")?.body).toEqual({
    result: "r1",
    name: "playa 10x15 (2)",
  });
});

test("a copy goes where the person chooses", async () => {
  const { show, written } = picker("ok");
  const { user } = await processed();

  await user.click(copy());

  expect(await screen.findByRole("status")).toHaveTextContent("Copia guardada");
  expect(show).toHaveBeenCalledWith(
    expect.objectContaining({ suggestedName: "playa 10x15 (2).png" }),
  );
  expect(written).toHaveLength(1);
});

test("closing the window saves nothing and says nothing", async () => {
  const { written } = picker("cancel");
  const { user, calls } = await processed();

  await user.click(copy());

  expect(written).toHaveLength(0);
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(calls.some((c) => c.url === "/api/images/r1")).toBe(false);
  expect(copy()).toBeEnabled();
});

test("a copy that cannot be written is reported", async () => {
  picker("fail");
  const { user } = await processed();

  await user.click(copy());

  expect(await screen.findByRole("alert")).toHaveTextContent("No se pudo guardar la copia");
});

test("without that window, the copy is downloaded", async () => {
  URL.createObjectURL = () => "blob:copy";
  URL.revokeObjectURL = () => {};
  const clicked: string[] = [];
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
    clicked.push(this.download);
  });
  const { user } = await processed();

  await user.click(copy());

  expect(await screen.findByRole("status")).toHaveTextContent("carpeta de descargas");
  expect(clicked).toEqual(["playa 10x15 (2).png"]);
});
