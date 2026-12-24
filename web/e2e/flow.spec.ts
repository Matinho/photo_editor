import { expect, test } from "@playwright/test";

/** A synthetic 600x400 picture, so that no real photo lives in the repo. */
const picture = async (draw: () => Promise<string>) =>
  Buffer.from((await draw()).split(",")[1] ?? "", "base64");

test.setTimeout(180_000);

test("upload, mark, edit, save and make a sheet", async ({ page }) => {
  // narrow, so that the photo is shown smaller than it is and clicks have to be scaled
  await page.setViewportSize({ width: 800, height: 900 });
  await page.goto("/");
  const buffer = await picture(() =>
    page.evaluate(() => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 600, height: 400 });
      const context = canvas.getContext("2d")!;
      context.fillStyle = "#5a783c";
      context.fillRect(0, 0, 600, 400);
      context.fillStyle = "#c08060";
      context.fillRect(200, 80, 200, 320);
      return canvas.toDataURL("image/png");
    }),
  );
  const name = `e2e ${Date.now()}`;

  await page.getByLabel("Foto", { exact: true }).setInputFiles({ name: "a.png", mimeType: "image/png", buffer });
  await page.getByLabel("Modo").selectOption("whole");
  await page.getByRole("button", { name: "Borrar objeto" }).click();
  const layer = page.getByLabel("Zona de marcas");
  const shown = (await layer.boundingBox())!;
  expect(shown.width).toBeLessThan(600);
  for (const [x, y] of [
    [0.1, 0.1],
    [0.2, 0.1],
    [0.2, 0.2],
  ] as const) {
    await layer.click({ position: { x: shown.width * x, y: shown.height * y } });
  }
  await page.getByRole("button", { name: "Cerrar zona" }).click();

  const request = page.waitForRequest("**/api/edits");
  await page.getByRole("button", { name: "Procesar" }).click();
  const { recipe } = (await request).postDataJSON() as { recipe: { erase: [number, number][][] } };
  const [first, , last] = recipe.erase[0]!;
  expect(Math.abs(first![0] - 60)).toBeLessThanOrEqual(3);
  expect(Math.abs(last![1] - 80)).toBeLessThanOrEqual(3);
  await expect(page.getByAltText("Resultado")).toBeVisible({ timeout: 120_000 });
  await page.getByLabel("Nombre").fill(name);
  await page.getByRole("button", { name: "Guardar" }).click();
  await expect(page.getByRole("status")).toHaveText("Guardada en Listas");

  await page.getByRole("link", { name: /^Mis fotos/ }).click();
  const thumbnail = page.getByRole("img", { name });
  await expect.poll(() => thumbnail.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);

  await page.getByRole("link", { name: "Imprimir" }).click();
  await page.getByLabel(`Copias de ${name}`).fill("1");
  await page.getByRole("button", { name: "Crear hoja PDF" }).click();

  const download = page.waitForEvent("download");
  await page.getByRole("link", { name: "Descargar PDF" }).click();
  expect((await download).suggestedFilename()).toBe("hojas.pdf");
});
