import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3179";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_teams", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
  all = await norelia();
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

test("new records go to someone of a team, but for who is away", async ({ browser }) => {
  test.setTimeout(100_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  // Claire is alone in the team.
  const team = await claire<{ id: string }>(copy.id, "POST", "/teams", { name: "Ventes" });
  const roles = await claire<{ id: string; is_admin: boolean }[]>(copy.id, "GET", "/roles");
  const profile = await claire<{ id: string }>(copy.id, "POST", "/profiles", {
    name: "Direction",
    role_id: roles.find(({ is_admin }) => is_admin)!.id,
    team_id: team.id,
  });
  const [me] = await claire<{ id: string; name: string }[]>(copy.id, "GET", "/users");
  await claire(copy.id, "PUT", `/users/${me!.id}`, { profile_id: profile.id });
  const assign = {
    key: "assign",
    service: "crm:assign_owner",
    context: { object: "account" },
    values: {
      record: { mode: "link", source: "record" },
      user: { mode: "copy", source: "person.fields.id" },
    },
  };
  await claire(copy.id, "POST", "/workflows/sales", {
    key: "sale",
    labels: labels("Vente"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "open",
          labels: labels("Ouvert"),
          transitions: [{ button: { labels: labels("Finir") }, to: "won" }],
          actions: [assign],
        },
        { key: "won", labels: labels("Gagné"), transitions: [] },
      ],
    },
  });

  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/sales`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Vente", exact: true }).click(SLOW);
  await listed(page);
  const steps = page.getByRole("list", { name: "Étapes" });
  await steps.getByRole("button", { name: /responsable/i }).first().click(SLOW);
  const grid = page.locator(".pg");
  await grid.getByRole("button", { name: /responsable/i }).first().click(SLOW);
  await page.getByLabel("D'où vient sa valeur").selectOption("Quelqu'un dans une équipe", SLOW);
  await expect(page.getByLabel("Équipe", { exact: true })).toHaveValue(team.id);
  const turns = page.getByRole("table", { name: "Où en est l'équipe" });
  await expect(turns.getByRole("row", { name: /Prochain tour/ })).toContainText("Jamais", SLOW);
  await page.getByLabel("Choisir", { exact: true }).selectOption("La personne la moins chargée");
  await expect(turns.getByRole("columnheader", { name: "Fiches" })).toBeVisible();
  await expect(page.getByLabel("Compter les fiches où")).toBeVisible();
  if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}/team.png`, fullPage: true });
  await page.getByLabel("Choisir", { exact: true }).selectOption("Chacun son tour");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Vente" });

  const made = async (name: string) => {
    const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", { name, status: "prospect" });
    await page.goto(`${recette}/comptes/${id}`);
  };
  await made("Brasserie du Quai");
  await expect(page.getByText(`Responsable : ${me!.name}, à son tour dans « Ventes »`)).toBeVisible(SLOW);

  // She goes away: nobody is left for the next one.
  await page.getByRole("link", { name: "Mon profil" }).click();
  await page.getByRole("radio", { name: "Non" }).check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const day = page.getByLabel("Jusqu'au");
  await expect(day).toHaveAttribute("aria-invalid", "true");
  await day.fill("2099-01-11");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Absence jusqu'au 11 janvier 2099")).toBeVisible();
  await expect(page.getByText("Enregistré", { exact: true })).toBeVisible();
  await page.goto(`${recette}/reglages/equipes/${team.id}`);
  await expect(page.getByText("Absence jusqu'au 11 janvier 2099")).toBeVisible();
  if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}/receivers.png`, fullPage: true });
  await made("Brasserie du Port");
  await expect(page.getByText("Responsable : personne n'était libre dans « Ventes » (1 absence)")).toBeVisible(SLOW);

  // Whoever manages the members says that she is back.
  await page.goto(`${recette}/reglages/equipes/${team.id}`);
  await page.getByRole("button", { name: me!.name }).click();
  const dialog = page.getByRole("dialog", { name: me!.name });
  await dialog.getByRole("radio", { name: "Oui" }).check();
  await dialog.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Reçoit de nouvelles fiches", { exact: true })).toBeVisible();
  expect(failures).toEqual([]);
});
