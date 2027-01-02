import { expect, type Page } from "@playwright/test";

/** On the page that prepares it. Starting only takes a moment: this waits until it is over. */
export async function putInProduction(page: Page) {
  const started = page.waitForResponse(
    (one) => one.request().method() === "POST" && /\/environments\/[0-9a-f-]+\/update$/.test(one.url()),
  );
  await page.getByRole("button", { name: "Mettre en production", exact: true }).click();
  const { update } = (await (await started).json()) as { update: { version: number } };
  await expect(page.getByText(`La version ${update.version} est en production.`, { exact: true })).toBeVisible({
    timeout: 60_000,
  });
}
