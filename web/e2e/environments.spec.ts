import { expect, giveOneself, nameIt, PASSWORD, test, act } from "./company.ts";
import { startGit } from "./git.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3111";
const HOME = `http://${ADDRESS}`;
let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("environments", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

test("a git repository keeps the settings of the company", async ({ page }) => {
  test.slow();
  await page.goto(HOME);
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("claire@norelia.fr");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await giveOneself(page);
  await page.goto(HOME);
  await page.getByLabel("Nom de l'entreprise").fill("Norélia");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page.getByRole("heading", { name: "Réglages" })).toBeVisible({ timeout: 20_000 });

  await page.goto(`${HOME}/norelia/objets/account/tables/accounts.industries`);
  await page.getByRole("button", { name: "Ajouter une valeur" }).click();
  await nameIt(page, "Bâtiment", "Construction");
  await page.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByText("« Bâtiment » est ajoutée.")).toBeVisible();
  await page.goto(`${HOME}/norelia/objets`);
  await act(page, "Ajouter un champ");
  await nameIt(page, "Marques", "Brands");
  await page.getByLabel("Plusieurs").selectOption("Oui");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Marques » est créé.")).toBeVisible();
  await page.goto(`${HOME}/norelia/objets`);
  await act(page, "Ajouter un champ");
  await nameIt(page, "Quai", "Dock");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Quai » est créé.")).toBeVisible();
  await page.goto(`${HOME}/norelia/reglages`);
  await page.getByRole("link", { name: "Environnements" }).click();
  await expect(page.getByText("Sans version")).toBeVisible();
  await page.getByRole("link", { name: "Relier un dépôt git" }).click();
  await expect(page.getByRole("heading", { name: "Relier un dépôt git" })).toBeVisible();

  // Each refusal is beside what is wrong, and nothing is lost.
  const url = page.getByLabel("Adresse du dépôt");
  const key = page.getByLabel("Clé d'accès", { exact: true });
  const link = page.getByRole("button", { name: "Vérifier et relier" });
  await url.fill("git@github.com:norelia/reglages.git");
  await key.fill(git.state.writer);
  await link.click();
  await expect(page.getByText("Une adresse qui commence par https:// est attendue")).toBeVisible();
  await expect(key).toHaveValue(git.state.writer);
  await url.fill(git.state.address);
  await key.fill(git.state.reader);
  await link.click();
  await expect(page.getByText("La clé permet de lire, mais pas d'écrire.")).toBeVisible();
  // GitHub is known by its address, and so is where to make a key.
  const make = page.getByRole("link", { name: "Créer une clé d'accès sur GitHub" });
  await expect(make).toHaveCount(0);
  await url.fill("https://github.com/norelia/reglages");
  await expect(make).toHaveAttribute("href", /target_name=norelia/);
  await url.fill(git.state.address);
  const branch = page.getByLabel("Branche de travail");
  await expect(branch).toHaveValue("crm");
  // Those of the repository are offered once the key opens it.
  git.state.refs.set("refs/heads/main", "a".repeat(40));
  await key.fill(git.state.writer);
  await key.blur();
  await expect(branch.locator("option", { hasText: "main" })).toBeDisabled();
  await expect(page.getByText("La clé permet de lire, mais pas d'écrire.")).toHaveCount(0);
  await expect(branch.locator("option", { hasText: "crm (à créer)" })).toBeEnabled();
  git.state.refs.delete("refs/heads/main");
  await branch.selectOption("Nouvelle branche…");
  const newBranch = page.getByLabel("Nom de la nouvelle branche");
  await newBranch.fill("nos réglages");
  await link.click();
  await expect(page.getByText("Ce nom de branche n'est pas possible.")).toBeVisible();
  await newBranch.fill("production");
  // The first version waits until the service takes it.
  git.state.full = true;
  await key.fill(git.state.writer);
  await link.click();
  await expect(page.getByRole("heading", { name: "Dépôt git" })).toBeVisible();
  await expect(page.getByText("Vérifié : À l'instant.")).toBeVisible();
  // The address kept is the one that answers.
  const repository = page.locator(`a[href="${git.state.address}.git"]`);
  await expect(repository).toBeVisible();
  await expect(repository).toHaveAttribute("target", "_blank");
  await expect(page.getByText("Premiers réglages")).toBeVisible();
  await expect(page.getByText("En attente d'envoi vers le dépôt git")).toBeVisible();
  git.state.full = false;
  await page.getByRole("button", { name: "Vérifier" }).click();
  await expect(page.getByText("En attente d'envoi")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect([...git.state.refs.keys()].sort()).toEqual(["refs/heads/production", "refs/tags/v1"]);

  // The key expires.
  git.state.writer = "nouvelle";
  await page.getByRole("button", { name: "Vérifier" }).click();
  await expect(page.getByText("Le dépôt git ne répond plus comme prévu")).toBeVisible();
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(page.getByRole("heading", { name: "Modifier le dépôt git" })).toBeVisible();
  await expect(key).toHaveValue("");
  await key.fill("nouvelle");
  const expiry = page.getByLabel("Date d'expiration de la clé");
  await expiry.fill("2020-01-30");
  await page.getByRole("button", { name: "Vérifier et enregistrer" }).click();
  await expect(page.getByRole("alert")).toContainText("La clé a expiré le 30 janvier 2020.");
  // The date of the former key goes with it.
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(expiry).toHaveValue("2020-01-30");
  await key.fill("nouvelle");
  await expect(expiry).toHaveValue("");
  await expiry.fill("2090-01-30");
  await page.getByRole("button", { name: "Vérifier et enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Dépôt git" })).toBeVisible();
  await expect(page.getByText("La clé expire le 30 janvier 2090.")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Copies are given by the administrator of the CRM.
  const production = page.getByRole("link", { name: /^v1\s*Production/ });
  await production.click();
  await expect(page.getByRole("heading", { name: "Versions" })).toBeVisible();
  await page.getByRole("link", { name: "Créer une copie" }).click();
  await expect(page.getByText("Votre compte client n'a pas encore droit à des copies.")).toBeVisible();
  await page.goto(`${HOME}/administration/comptes-clients`);
  await page.getByRole("link", { name: "Groupe Norélia" }).click();
  await page.getByLabel("Autoriser les copies").check();
  await page.getByRole("checkbox", { name: "CRM" }).check();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText(/^0 copie/)).toBeVisible();

  await page.goto(`${HOME}/norelia/comptes/nouveau`);
  await page.getByLabel("Nom", { exact: true }).fill("Aciéries Durand");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Aciéries Durand" })).toBeVisible();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel("Secteur").selectOption("Bâtiment");
  await page.getByLabel("Quai").fill("Quai 3");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer la fiche" })).toHaveCount(0);

  await page.goto(`${HOME}/norelia/reglages/environnements`);
  await production.click();
  await page.getByRole("link", { name: "Créer une copie" }).click();
  await expect(page.getByText("1 environnement de Norélia, dont Production")).toBeVisible();
  const name = page.getByLabel("Nom du nouvel environnement");
  const create = page.getByRole("button", { name: "Créer la copie" });
  await name.fill("Production");
  await create.click();
  await expect(page.getByText("Un environnement porte déjà ce nom.")).toBeVisible();
  await name.fill("Recette");
  await create.click();
  const copy = page.getByRole("link", { name: /^v1\s*Recette/ });
  await expect(copy).toContainText("Comme la production", { timeout: 60_000 });
  await expect(production).toContainText("Réglages verrouillés");

  // Another one, that the first will leave behind.
  await production.click();
  await page.getByRole("link", { name: "Créer une copie" }).click();
  await name.fill("Essais");
  await create.click();
  await expect(page.getByRole("link", { name: /^v1\s*Essais/ })).toContainText("Comme la production", { timeout: 60_000 });

  // The production shows its settings, and leads to where they are changed.
  await page.getByRole("link", { name: "Rôles" }).click();
  await expect(page.getByText("Ils ne se modifient plus en production")).toBeVisible();
  await expect(page.getByRole("button", { name: "Créer un rôle" })).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("link", { name: "Voir les environnements" }).click();

  // Nobody takes the copy for the production.
  await copy.click();
  await expect(page.getByRole("heading", { name: "Recette" })).toBeVisible();
  await expect(page.getByText("Copie de", { exact: true })).toBeVisible();
  // Its branch was made with it.
  await expect(page.getByText("norelia-recette", { exact: true })).toBeVisible();
  await expect
    .poll(() => git.state.refs.has("refs/heads/norelia-recette"), { timeout: 20_000 })
    .toBe(true);
  await page.getByRole("link", { name: "Ouvrir cet environnement" }).click();
  await expect(page).toHaveURL(/\/norelia-recette\//);
  await expect(page.getByText("Copie « Recette »")).toBeVisible();
  await expect(page.getByRole("link", { name: "Aciéries Durand" })).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/reglages`);
  await expect(page.getByText("Copie « Recette »")).toBeVisible();
  await expect(page.getByRole("link", { name: "Connexion", exact: true })).toHaveCount(0);

  // Its settings change, and are tried at once with its accounts.
  await page.getByRole("link", { name: "Rôles" }).click();
  // Nothing has to be opened before.
  const band = page.locator(".banner.copy");
  await expect(band).toHaveText("Copie « Recette » · aucun changement depuis la v1");
  await page.getByRole("link", { name: "Créer un rôle" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Ventes");
  await page.getByRole("button", { name: "Créer le rôle" }).click();
  await expect(page.getByRole("button", { name: "Créer le rôle" })).toHaveCount(0);
  await expect(band).toContainText("Copie « Recette » · 1 changement depuis la v1");
  await page.goto(`${HOME}/norelia-recette/comptes`);
  await expect(page.getByText("Saisie en pause.")).toHaveCount(0);
  await expect(band).toContainText("1 changement depuis la v1");
  // Meanwhile the settings of the other copy wait, and its records do not.
  await page.goto(`${HOME}/norelia-essais/reglages/roles`);
  await expect(
    page.getByText(
      /Les réglages sont en cours de modification dans la copie «\sRecette\s», depuis aujourd.hui\. Une seule copie à la fois peut les changer\./,
    ),
  ).toBeVisible();
  const other = page.getByRole("button", { name: "Créer un rôle" });
  await expect(other).toHaveAttribute("aria-disabled", "true");
  if (process.env["SHOTS"]) await page.screenshot({ path: `${process.env["SHOTS"]}/other-copy.png` });
  await page.goto(`${HOME}/norelia-essais/comptes/nouveau`);
  await page.getByLabel("Nom", { exact: true }).fill("Essai");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Essai", exact: true })).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/objets`);
  await act(page, "Ajouter un champ");
  await nameIt(page, "Priorité", "Priority");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Priorité » est créé.")).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/comptes`);
  await page.getByRole("link", { name: "Aciéries Durand" }).click();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel("Priorité").fill("Haute");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer la fiche" })).toHaveCount(0);
  await expect(page.getByText("Haute", { exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Voir les changements" }).click();
  await expect(page.getByText("Rôle : Ventes")).toBeVisible();
  await expect(page.getByText("Ajout", { exact: true })).toHaveCount(2);

  // Given up with what was typed to try it, then done for good.
  const back = page.getByRole("button", { name: "Revenir à la v1" });
  await back.click();
  const wayBack = page.getByRole("dialog", { name: "Revenir à la v1 ?" });
  await expect(wayBack).toContainText("Vos 2 changements seront perdus.");
  await expect(wayBack).toContainText("La valeur de « Priorité » est effacée de 1 fiche.");
  await expect(wayBack).toContainText("Les fiches, elles, restent.");
  if (process.env["SHOTS"]) await page.screenshot({ path: `${process.env["SHOTS"]}/way-back.png` });
  await wayBack.getByRole("button", { name: "Revenir à la v1" }).click();
  await expect(page.getByText("Aucun changement depuis la v1.")).toBeVisible();
  await page.getByRole("link", { name: "Rôles" }).click();
  await page.getByRole("link", { name: "Créer un rôle" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Comptabilité");
  await page.getByRole("button", { name: "Créer le rôle" }).click();
  await expect(page.getByRole("button", { name: "Créer le rôle" })).toHaveCount(0);
  await expect(page.getByText("Ventes")).toHaveCount(0);
  await page.getByRole("link", { name: "Voir les changements" }).click();
  await expect(page.getByText("Rôle : Comptabilité")).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer une version…" }).click();
  await expect(
    page.getByText("Ce sera la v2. La production ne change pas tant qu'un administrateur ne l'y met pas."),
  ).toBeVisible();
  await page.getByLabel("Qu'avez-vous changé ?").fill("Un rôle de plus");
  if (process.env["SHOTS"]) await page.screenshot({ path: `${process.env["SHOTS"]}/save.png` });
  await page.getByRole("button", { name: "Enregistrer la v2" }).click();
  await expect(page.getByText("La version 2 est enregistrée.")).toBeVisible();
  await expect(page.getByText("1 changement · Claire Morvan")).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/comptes`);
  await expect(page.getByRole("link", { name: "Aciéries Durand" })).toBeVisible();
  await expect(page.getByText("Saisie en pause.")).toHaveCount(0);

  // A field that an account of the production has goes away, and its sector is withdrawn.
  await page.getByRole("link", { name: "Aciéries Durand" }).click();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel("Quai").fill("");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer la fiche" })).toHaveCount(0);
  await page.goto(`${HOME}/norelia-recette/reglages/environnements`);
  await page.getByRole("link", { name: /^v2\s*Recette/ }).click();
  await expect(page.getByText("Aucun changement depuis la v2.")).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/objets/account/tables/accounts.industries`);
  await page.getByRole("button", { name: "Bâtiment" }).click();
  await page.getByRole("button", { name: "Retirer", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer", exact: true }).click();
  await expect(page.getByText("« Bâtiment » est retirée.")).toBeVisible();
  await page.goto(`${HOME}/norelia-recette/objets`);
  await page.getByRole("button", { name: "Quai Texte" }).click();
  await page.getByRole("button", { name: "Supprimer", exact: true }).click();
  await page.getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(page.getByText("Le champ « Quai » est supprimé.")).toBeVisible();
  await page.getByRole("button", { name: "Marques Texte" }).click();
  await page.getByLabel("Plusieurs").selectOption("Non");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await page.getByRole("link", { name: "Voir les changements" }).click();
  await page.getByRole("button", { name: "Enregistrer une version…" }).click();
  await page.getByLabel("Qu'avez-vous changé ?").fill("Sans quai");
  await page.getByRole("button", { name: "Enregistrer la v3" }).click();
  await expect(page.getByText("La version 3 est enregistrée.")).toBeVisible();

  // Then the production gets it all, after saying what becomes of the field,
  // and once an account has a single value where there can be no more.
  const edit = async () => {
    await page.goto(`${HOME}/norelia/comptes`);
    await page.getByRole("link", { name: "Aciéries Durand" }).click();
    await page.getByRole("link", { name: "Modifier", exact: true }).click();
  };
  const store = async () => {
    await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
    await expect(page.getByRole("button", { name: "Enregistrer la fiche" })).toHaveCount(0);
  };
  const brands = page.getByRole("group", { name: "Marques" }).getByRole("textbox");
  await edit();
  await page.getByRole("button", { name: "Ajouter : Marques" }).click();
  await page.getByRole("button", { name: "Ajouter : Marques" }).click();
  await brands.first().fill("Acier");
  await brands.nth(1).fill("Fonte");
  await store();
  await page.goto(`${HOME}/norelia/reglages/environnements`);
  await page.getByRole("link", { name: /^v3\s*Recette/ }).click();
  await expect(page.getByText("Production est en v1. Elle passera en v3.")).toBeVisible();
  await page.getByRole("link", { name: "Passer Production en v3" }).click();
  await expect(page.getByRole("heading", { name: "Mettre « Sans quai » en production" })).toBeVisible();
  await expect(page.getByText("Rôle : Comptabilité")).toBeVisible();
  await expect(page.getByText("Utilisé par 1 fiche : que faire ?")).toBeVisible();
  await expect(page.getByText("1 fiche a plusieurs valeurs : corrigez-les d'abord.")).toBeVisible();
  const put = page.getByRole("button", { name: "Mettre en production" });
  await expect(put).toHaveAttribute("aria-disabled", "true");
  const shown = page.url();
  await edit();
  await brands.nth(1).fill("");
  await store();
  await page.goto(shown);
  await expect(page.getByText("Utilisé par 1 fiche : que faire ?")).toBeVisible();
  await expect(page.getByText("a plusieurs valeurs")).toHaveCount(0);
  await expect(page.getByRole("radio", { name: /Archiver/ })).toBeChecked();
  await page.getByRole("radio", { name: /Supprimer pour de bon/ }).check();
  await put.click();
  await expect(page.getByText("La version 3 est en production.")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("link", { name: /^v3\s*Production/ })).toBeVisible();
  await page.goto(`${HOME}/norelia/reglages/roles`);
  await expect(page.getByText("Comptabilité")).toBeVisible();
  await page.goto(`${HOME}/norelia/comptes`);
  await expect(page.getByRole("link", { name: "Aciéries Durand" })).toBeVisible();
  // The account keeps its sector, that the version does not offer any more.
  await expect(page.getByRole("option", { name: "Bâtiment" })).toHaveCount(0);
  await page.getByRole("link", { name: "Aciéries Durand" }).click();
  await expect(page.locator(".fact", { hasText: "Secteur" })).toContainText("Bâtiment À changer");
  await expect(page.getByText("Quai", { exact: true })).toHaveCount(0);

  await page.goto(`${HOME}/?choix`);
  await expect(page.getByRole("link", { name: /Recette\s*Copie de Norélia/ })).toBeVisible();

  // The copy goes away, even with someone in it.
  const inside = await page.context().newPage();
  await inside.goto(`${HOME}/norelia-recette/comptes`);
  await expect(inside.getByRole("link", { name: "Aciéries Durand" })).toBeVisible();
  await page.goto(`${HOME}/norelia/reglages/environnements`);
  await page.getByRole("link", { name: /^v3\s*Recette/ }).click();
  await page.getByRole("button", { name: "Supprimer cette copie" }).click();
  await expect(page.getByRole("heading", { name: "Supprimer « Recette » ?" })).toBeVisible();
  await expect(page.getByText("n'est pas en production")).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer la copie" }).click();
  await expect
    .poll(() => git.state.refs.has("refs/heads/norelia-recette"), { timeout: 20_000 })
    .toBe(false);
  await expect(page.getByRole("heading", { name: "Dépôt git" })).toBeVisible({ timeout: 20_000 });
  await expect(page.getByText("Recette")).toHaveCount(0);
  await expect(page.getByRole("link", { name: /^v3\s*Production/ })).toContainText("Réglages verrouillés");
  await inside.getByRole("link", { name: "Aciéries Durand" }).click();
  await expect(inside.getByRole("heading", { name: "Copie supprimée" })).toBeVisible();
  await inside.getByRole("link", { name: "Voir mes entreprises" }).click();
  await expect(inside.getByRole("heading", { name: "Copie supprimée" })).toHaveCount(0);
  await expect(inside.getByText("Recette")).toHaveCount(0);

  // The one left behind takes the last version, and goes on from there.
  await page.goto(`${HOME}/norelia-essais/reglages/environnements`);
  await page.getByRole("link", { name: /^v1\s*Essais/ }).click();
  await expect(page.getByText("Elle est en v1. La dernière version est la v3 · Sans quai.")).toBeVisible();
  await page.getByRole("button", { name: "Passer cette copie en v3" }).click();
  await expect(page.getByText("Cette copie est maintenant en v3.")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByText("Aucun changement depuis la v3.")).toBeVisible();
  await page.goto(`${HOME}/norelia-essais/comptes`);
  await expect(page.getByRole("link", { name: "Aciéries Durand" })).toBeVisible();
  await expect(page.getByRole("option", { name: "Bâtiment" })).toHaveCount(0);

  // Finally, the production goes back to how it was before, and forth again.
  await page.goto(`${HOME}/norelia/comptes/nouveau`);
  await page.getByLabel("Nom", { exact: true }).fill("Forges du Lac");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Forges du Lac" })).toBeVisible();
  await page.goto(`${HOME}/norelia/reglages/environnements`);
  await page.getByRole("link", { name: /^v3\s*Production/ }).click();
  await expect(page.getByText("Avant la version 3 « Sans quai »")).toBeVisible();
  await page.getByRole("button", { name: "Revenir à cette sauvegarde" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("1 compte. Travail de 1 personne.")).toBeVisible();
  await expect(dialog.getByText("Les réglages passent de la version 3 à la version 1.")).toBeVisible();
  await dialog.getByRole("button", { name: "Revenir à cette sauvegarde" }).click();
  await expect(page.getByText("Votre entreprise est revenue à une sauvegarde.")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByText("La version 3 existe toujours.")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.goto(`${HOME}/norelia/comptes`);
  await expect(page.getByRole("option", { name: "Bâtiment" })).toHaveCount(1);
  await expect(page.getByRole("link", { name: "Forges du Lac" })).toHaveCount(0);
  await page.goto(`${HOME}/norelia/reglages/environnements`);
  await page.getByRole("link", { name: /^v1\s*Production/ }).click();
  await page.getByRole("button", { name: "Revenir à cette sauvegarde" }).first().click();
  await expect(dialog.getByText("Aucune fiche n'a changé depuis.")).toBeVisible();
  await dialog.getByRole("button", { name: "Revenir à cette sauvegarde" }).click();
  await expect(dialog).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByText("Votre entreprise est revenue à une sauvegarde.")).toBeVisible({ timeout: 60_000 });
  await page.goto(`${HOME}/norelia/comptes`);
  await expect(page.getByRole("link", { name: "Forges du Lac" })).toBeVisible();
});
