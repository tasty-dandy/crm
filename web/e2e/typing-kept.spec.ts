import type { Locator, Page } from "@playwright/test";
import type { Workflow } from "../src/api/types/Workflow.ts";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3198";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("typing_kept", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });
const gridOf = (page: Page) => page.locator(".pg");
const saveOf = (page: Page) => page.getByRole("button", { name: "Enregistrer", exact: true });
const savedOf = (page: Page) => page.getByRole("button", { name: "Enregistré", exact: true });

/** What is saved at this address is, but its answer only comes once `answer` is called. */
async function slowly(page: Page, address: string) {
  let answer = () => {};
  const held = new Promise<void>((resolve) => (answer = resolve));
  await page.route(address, async (route) => {
    if (route.request().method() !== "PUT") return route.fallback();
    const response = await route.fetch();
    await held;
    await route.fulfill({ response });
  });
  return async () => {
    answer();
    await expect(saveOf(page)).not.toHaveAttribute("aria-busy", "true");
    await page.unroute(address);
  };
}

/** Types in a field, saves, then types again before the server answers. */
async function typesOn(page: Page, field: Locator, address: string) {
  const answer = await slowly(page, address);
  await field.fill("Avant", SLOW);
  await page.keyboard.press("Control+s");
  await expect(saveOf(page)).toHaveAttribute("aria-busy", "true");
  await field.fill("Pendant");
  await answer();

  await expect(field).toHaveValue("Pendant");
  await expect(field).toBeFocused();
  // Nothing tells that it is saved.
  await expect(savedOf(page)).toHaveCount(0);
  await expect(page.getByText("Modifications enregistrées.")).toHaveCount(0);

  await page.keyboard.press("Control+s");
  await expect(savedOf(page)).toBeVisible(SLOW);
  await expect(field).toHaveValue("Pendant");
  await expect(field).toBeFocused();
}

test("what is typed while it is being saved stays, and is still to save", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  const ticket = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await inCopy("POST", "/schemas/modules/support/objects", ticket);
  const { id } = await inCopy<{ id: string }>("POST", "/workflows/support", {
    key: "installation",
    labels: labels("Installation"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "ready",
          labels: labels("À préparer"),
          transitions: [{ button: { labels: labels("Lancer") }, to: "running" }],
        },
        { key: "running", labels: labels("En cours"), transitions: [] },
      ],
    },
  });
  await inCopy("POST", "/widgets/pages/support", {
    key: "follow_up",
    labels: labels("Suivi"),
    kind: "widgets",
    in_menu: false,
  });

  const home = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  page.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const name = gridOf(page).getByLabel("Nom", { exact: true });

  await page.goto(`${home}/objets/nos-modules/support`);
  await typesOn(page, name, "**/api/schemas/modules/support");

  // A page that is composed.
  await page.goto(`${home}/objets/nos-modules/support/pages/follow_up`);
  await typesOn(page, name, "**/api/widgets/pages/support/follow_up");

  // A workflow: what was not typed again is saved too, and its steps stay the same ones.
  await page.goto(`${home}/objets/workflows/${id}`);
  await listed(page);
  const steps = page.getByRole("list", { name: "Étapes" });
  await steps.getByRole("button", { name: /^En cours/ }).click(SLOW);
  await typesOn(page, name, "**/api/workflows/support/installation");
  const { labels: named, definition } = (await inCopy<Workflow[]>("GET", "/workflows")).find(
    (one) => one.id === id,
  )!;
  expect(named).toEqual(labels("Installation"));
  expect(definition.steps.map(({ key }) => key)).toEqual(["ready", "running"]);
  expect(definition.steps[1]!.labels).toEqual(labels("Pendant"));
  expect(definition.steps[0]!.transitions[0]!.to).toBe("running");
  expect(failures).toEqual([]);
});
