import { expect, test } from "@playwright/test";

/** A synthetic 600x400 picture, so that no real photo lives in the repo. */
const picture = async (draw: () => Promise<string>) =>
  Buffer.from((await draw()).split(",")[1] ?? "", "base64");

test("upload, edit, save and make a sheet", async ({ page }) => {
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

  await page.getByLabel("Foto").setInputFiles({ name: "a.png", mimeType: "image/png", buffer });
  await page.getByLabel("Modo").selectOption("whole");
  await page.getByRole("button", { name: "Procesar" }).click();
  await expect(page.getByAltText("Resultado")).toBeVisible({ timeout: 60_000 });
  await page.getByLabel("Nombre").fill(name);
  await page.getByRole("button", { name: "Guardar" }).click();
  await page.getByLabel(`Copias de ${name}`).fill("1");
  await page.getByRole("button", { name: "Crear hoja PDF" }).click();

  const download = page.waitForEvent("download");
  await page.getByRole("link", { name: "Descargar PDF" }).click();
  expect((await download).suggestedFilename()).toBe("hojas.pdf");
});
