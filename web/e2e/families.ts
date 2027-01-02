import type { Page } from "@playwright/test";
import { expect } from "./company.ts";

/** In « Modules », on the left: what is of a same kind, such as « Pages ». */
export const familyOf = (page: Page, name: string) =>
  page.getByRole("navigation", { name, exact: true });

/** The same, once it is open. */
export async function opened(page: Page, name: string) {
  const family = familyOf(page, name);
  // Its count follows its name.
  const line = family.getByRole("button", { name: new RegExp(`^${name}( \\d+)?$`) });
  await expect(line).toBeVisible({ timeout: 30_000 });
  if ((await line.getAttribute("aria-expanded")) === "false") await line.click();
  await expect(line).toHaveAttribute("aria-expanded", "true");
  return family;
}

/** The steps of a workflow one after the other, rather than as boxes and arrows. */
export const listed = (page: Page) =>
  page.getByRole("button", { name: "Liste", exact: true }).click({ timeout: 30_000 });
