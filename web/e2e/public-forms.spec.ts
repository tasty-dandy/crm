/** A form that anyone fills in: from its settings to the records that its answers make. */
import { expect as base, type Page, test } from "@playwright/test";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3171";
const HOME = `http://${ADDRESS}`;
const LEAD = "m_sales:lead";
const expect = base.configure({ timeout: 15_000 });
const WITH = "Ce que l'évènement a donné";
// Their browser would ask before a site shows a page of this machine.
const VISITOR = { permissions: ["local-network-access"] };
const labels = (fr: string) => ({ fr });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test.describe("a visitor fills in a form of the company", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  let all: Norelia;
  const { norelia, pageOf } = copiesOn(HOME, () => git);
  type Norelia = Awaited<ReturnType<typeof norelia>>;
  type Row = { id: string; name: string; extended: Record<string, unknown> };

  const ask = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  const records = async (object: string) =>
    (await ask<{ items: Row[] }>("GET", `/records/sales/${object}`)).items;

  /** « Ventes » has leads, found by their e-mail, and tasks. */
  test.beforeEach(async () => {
    test.setTimeout(240_000);
    git = await startGit();
    stop = await startEmpty("public_forms", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
    all = await norelia();
    await ask("POST", "/environments/batch");
    const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: [] };
    await ask("POST", "/schemas/modules", module);
    for (const [key, name] of [["lead", "Lead"], ["task", "Tâche"]] as const) {
      const object = { key, labels: labels(name), plurals: labels(`${name}s`) };
      await ask("POST", "/schemas/modules/sales/objects", object);
    }
    const { id } = await ask<{ id: string }>("PUT", "/schemas/tables/m_sales.lead");
    for (const field of [
      { key: "email", labels: labels("E-mail"), type: "text", norm: "schemas.email" },
      { key: "city", labels: labels("Ville"), type: "text" },
      { key: "message", labels: labels("Message"), type: "text", format: "multiline" },
      {
        key: "status",
        labels: labels("Statut"),
        type: "list",
        new_list: { labels: labels("Statuts"), tree: false },
      },
    ]) {
      await ask("POST", `/schemas/${id}/fields`, { multiple: false, ...field });
    }
    const lists = await ask<{ key: string; labels: { fr: string } }[]>("GET", "/schemas/lists");
    const { key: statuses } = lists.find((one) => one.labels.fr === "Statuts")!;
    for (const [key, name] of [["cold", "Froid"], ["hot", "Chaud"]] as const) {
      const value = { key, labels: labels(name), parent_id: null };
      await ask("POST", `/schemas/lists/${statuses}/values`, value);
    }
    await ask("POST", "/schemas/tables/m_sales.lead/duplicate_rules", {
      key: "email",
      labels: labels("E-mail identique"),
      fields: ["extended.email"],
      loose: false,
    });
  });
  test.afterEach(async () => {
    await stop();
    git.stop();
  });

  const question = (page: Page, name: string) => page.getByRole("group", { name, exact: true });
  const part = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

  async function answer(page: Page, answers: Record<string, string>) {
    for (const [name, text] of Object.entries(answers)) {
      await page.getByLabel(new RegExp(`^${name}`)).fill(text);
    }
    await page.getByRole("button", { name: "Envoyer" }).click();
  }

  test("from its settings to the record, and what an automation does of it", async ({ browser }) => {
    test.setTimeout(240_000);
    const page = await pageOf(browser, all.token);
    const failures: string[] = [];
    page.on("pageerror", (error) => failures.push(error.message));
    await page.goto(`${HOME}/${all.copy.slug}/objets/nos-modules/sales`);
    const its = await opened(page, "Formulaires publics");
    await its.getByRole("link", { name: /Créer un formulaire/ }).click();

    // What it asks, and about what.
    await page.getByLabel(/^Nom \(français\)/).fill("Contact");
    await page.getByLabel(/^Nom \(anglais\)/).fill("Contact us");
    await page.getByLabel("Fiche visée").selectOption("Lead");
    await expect(page.getByLabel("Retrouvée par")).toHaveValue("email");
    await expect(question(page, "Nom")).toBeVisible();
    for (const name of ["E-mail", "Ville", "Message"]) {
      await page.getByLabel("Ajouter une question").selectOption(name);
    }
    await question(page, "E-mail").getByLabel("Obligatoire").check();
    await question(page, "Message").getByRole("button", { name: "Monter « Message »" }).click();
    await question(page, "Ville").getByText("Texte de la question et aide").click();
    await question(page, "Ville").getByLabel("Question posée").fill("Où êtes-vous ?");
    await page.getByLabel("Ajouter une valeur").selectOption("Statut");
    await part(page, "Rempli d'office").getByLabel("Statut", { exact: true }).selectOption("Froid");
    // What a new record needs is told when nothing surely gives it.
    await question(page, "Nom").getByLabel("Obligatoire").uncheck();
    await expect(page.getByText(/Une nouvelle fiche a besoin de Nom/)).toBeVisible();
    await question(page, "Nom").getByLabel("Obligatoire").check();
    await expect(page.getByText(/Une nouvelle fiche a besoin de/)).toHaveCount(0);
    await shot(page, "nouveau-formulaire");
    await page.getByRole("button", { name: "Créer un formulaire", exact: true }).click();
    await expect(page.getByText("Le formulaire est créé.", { exact: false })).toBeVisible();

    // As a visitor will see it. Nothing leaves from there.
    await page.getByRole("button", { name: "Aperçu" }).click();
    const preview = page.getByRole("dialog");
    await expect(preview.getByLabel(/^Où êtes-vous \?/)).toBeVisible();
    await shot(page, "apercu");
    await preview.getByRole("button", { name: "Fermer" }).last().click();

    // Closed, then open to all.
    const here = part(page, "Ici");
    await expect(here.getByRole("heading", { name: "Fermé" })).toBeVisible();
    await here.getByRole("button", { name: "Ouvrir" }).click();
    await expect(here.getByRole("heading", { name: "Ouvert" })).toBeVisible();
    await here.getByLabel("Ajouter un site").fill("https://www.example.com");
    await here.getByRole("button", { name: "Ajouter", exact: true }).click();
    await expect(here.getByLabel("Code à coller dans la page")).toHaveValue(/^<iframe src="http/);
    const address = await here.getByLabel("Lien", { exact: true }).inputValue();

    // What comes next is an automation, that starts with this form.
    const next = part(page, "Et ensuite");
    await expect(next).toContainText("Rien ne l'écoute encore.");
    await next.getByRole("link").click();
    await expect(page.getByLabel("Évènement", { exact: true })).toHaveValue("event.sales.contact_us_submitted");
    await expect(page.getByLabel("Porte sur", { exact: true })).toHaveValue(LEAD);
    const condition = { type: "field", field: "extended.status", is: "is", value: "cold" };
    await ask("POST", "/guards", {
      key: "froid",
      labels: labels("Froid"),
      object: LEAD,
      definition: { matching: "all", conditions: [condition] },
    });
    const fixed = (value: string) => ({ mode: "constant", value });
    await ask("POST", "/workflows/module-automations/sales", {
      key: "warm",
      labels: labels("Réchauffer"),
      object: LEAD,
      definition: {
        starts: [{ event: "event.sales.contact_us_submitted", guard: "froid" }],
        boxes: [
          {
            key: "heat",
            service: "crm:fill_field",
            context: { object: LEAD, field: "extended.status" },
            values: { record: { mode: "link", source: "record" }, value: fixed("hot") },
            succeeded: { to: "call" },
          },
          {
            key: "call",
            service: "crm:create_record",
            context: { object: "m_sales:task" },
            values: { name: fixed("Rappeler") },
          },
        ],
      },
    });
    await page.goto(`${HOME}/${all.copy.slug}/objets/nos-modules/sales`);
    const again = await opened(page, "Formulaires publics");
    await again.getByRole("link", { name: "Contact" }).click();
    await expect(next.getByRole("link", { name: /Réchauffer/ })).toBeVisible();
    await shot(page, "formulaire");
    await ask("POST", "/environments/batch/close", { name: "Contact" });

    // Someone that the CRM does not know, on their phone.
    const visitors = await browser.newContext({ ...VISITOR, locale: "fr-FR", viewport: { width: 390, height: 800 } });
    const visitor = await visitors.newPage();
    visitor.on("pageerror", (error) => failures.push(error.message));
    await visitor.goto(address);
    await expect(visitor.getByRole("heading", { name: "Contact" })).toBeVisible();
    // Nothing that is typed is lost when something is wrong.
    await answer(visitor, { Nom: "Claire Morvan", "E-mail": "claire" });
    const mail = visitor.getByLabel(/^E-mail/);
    await expect(mail).toHaveAttribute("aria-invalid", "true");
    await expect(mail).toBeFocused();
    await expect(visitor.getByLabel(/^Nom/)).toHaveValue("Claire Morvan");
    await shot(visitor, "visiteur-erreur");
    await answer(visitor, { "E-mail": "claire@example.com" });
    await expect(visitor.getByText("Merci, votre message est bien envoyé.")).toBeVisible();
    await shot(visitor, "visiteur-merci");
    await expect.poll(async () => (await records("task")).map(({ name }) => name)).toEqual(["Rappeler"]);
    await expect
      .poll(async () => (await records("lead")).map(({ name, extended }) => [name, extended["status"]]))
      .toEqual([["Claire Morvan", "hot"]]);

    // Back again, from the site of the company: only what was empty is filled in.
    await visitors.route("https://www.example.com/**", (route) =>
      route.fulfill({ contentType: "text/html", body: `<h1>Notre site</h1><iframe src="${address}" style="width:100%;height:700px"></iframe>` }),
    );
    await visitor.goto("https://www.example.com/contact");
    const frame = visitor.frameLocator("iframe");
    await frame.getByLabel(/^Nom/).fill("C. Morvan");
    await frame.getByLabel(/^E-mail/).fill("Claire@Example.com");
    await frame.getByLabel(/^Où êtes-vous/).fill("Lyon");
    await frame.getByLabel(/^Message/).fill("Bonjour\n<b>encore</b>");
    await shot(visitor, "visiteur-site");
    await frame.getByRole("button", { name: "Envoyer" }).dblclick();
    await expect(frame.getByText("Merci, votre message est bien envoyé.")).toBeVisible();
    await expect.poll(async () => (await records("lead"))[0]!.extended["city"]).toBe("Lyon");
    const [lead, ...others] = await records("lead");
    expect(others).toEqual([]);
    expect(lead).toMatchObject({ name: "Claire Morvan", extended: { status: "hot" } });
    expect(await records("task")).toHaveLength(1);

    // What came is told, and leads to the record, that tells all the answers.
    await page.reload();
    const came = page.getByRole("table", { name: "Ce qui est arrivé" });
    await expect(came.getByRole("row")).toHaveCount(3);
    await expect(came.getByRole("row").nth(1)).toContainText("Fiche retrouvée, 2 champs remplis");
    await expect(came.getByRole("row").nth(2)).toContainText("Fiche créée");
    await shot(page, "ce-qui-est-arrive");
    await came.getByRole("link", { name: "Claire Morvan" }).first().click();
    const told = page.getByRole("listitem").filter({ hasText: "a déclenché « Formulaire « Contact » déposé »" }).filter({ has: page.getByText(WITH) });
    await expect(told).toHaveCount(2);
    await told.first().getByText(WITH).click();
    await expect(told.first()).toContainText("C. Morvan");
    await expect(told.first()).toContainText("<b>encore</b>");
    await shot(page, "historique");
    expect(failures).toEqual([]);
  });

  test("a site that was not chosen does not show it, and a closed one says so", async ({ browser }) => {
    test.setTimeout(240_000);
    const asked = (field: string, required: boolean) => ({ field, required });
    const form = await ask<{ id: string }>("POST", "/public_forms/forms", {
      module: "sales",
      key: "contact",
      form: {
        labels: { fr: "Contact", en: "Contact us" },
        object: LEAD,
        rule: "email",
        questions: [asked("name", true), asked("extended.email", true)],
        presets: {},
        languages: ["en"],
        closed: { fr: "Nous revenons en mars.", en: "Back in March." },
        campaign: false,
      },
    });
    await ask("POST", "/environments/batch/close", { name: "Contact" });
    const at = `/public_forms/forms/${form.id}`;
    const { token } = await ask<{ token: string }>("GET", `${at}/address`);
    const visitors = await browser.newContext({ ...VISITOR, locale: "en-GB" });
    const visitor = await visitors.newPage();
    await visitor.goto(`${HOME}/f/${token}`);
    await expect(visitor.getByText("Back in March.")).toBeVisible();

    await ask("PUT", `${at}/opening`, { open: true });
    await visitor.reload();
    // In the language of the visitor, that they can change without losing what they wrote.
    await expect(visitor.getByRole("heading", { name: "Contact us" })).toBeVisible();
    await visitor.getByLabel(/^Nom|^Name/).fill("Ann");
    await visitor.getByLabel("Language").selectOption("fr");
    await expect(visitor.getByRole("heading", { name: "Contact", exact: true })).toBeVisible();
    await expect(visitor.getByLabel(/^Nom|^Name/)).toHaveValue("Ann");

    // The CRM is down: what was written is still there.
    await visitor.getByLabel(/^E-mail/).fill("ann@example.com");
    const api = "**/api/incoming/**";
    await visitor.route(api, (route) => route.abort());
    await visitor.getByRole("button", { name: "Envoyer" }).click();
    await expect(visitor.getByRole("alert")).toContainText("Rien de ce que vous avez écrit n'est perdu");
    await expect(visitor.getByLabel(/^E-mail/)).toHaveValue("ann@example.com");
    await visitor.unroute(api);
    await visitor.keyboard.press("Tab");
    await visitor.getByRole("button", { name: "Envoyer" }).focus();
    await visitor.keyboard.press("Enter");
    await expect(visitor.getByText("Merci, votre message est bien envoyé.")).toBeVisible();

    await visitors.route("https://www.example.org/**", (route) =>
      route.fulfill({ contentType: "text/html", body: `<iframe src="${HOME}/f/${token}"></iframe>` }),
    );
    const said: string[] = [];
    visitor.on("console", (message) => said.push(message.text()));
    await visitor.goto("https://www.example.org/");
    await expect.poll(() => said.join()).toContain("frame-ancestors");
    await expect(visitor.frameLocator("iframe").getByRole("button")).toHaveCount(0);
  });

  test("a contact that is known is found by its e-mail, and never told so", async ({ browser }) => {
    test.setTimeout(240_000);
    const needs = { labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
    await ask("PUT", "/schemas/modules/sales", needs);
    const page = await pageOf(browser, all.token);
    const failures: string[] = [];
    page.on("pageerror", (error) => failures.push(error.message));

    // The rule says what it costs before someone chooses it.
    await page.goto(`${HOME}/${all.copy.slug}/objets/contact/tables/contacts.emails/nouvelle-regle`);
    const grid = page.locator(".pg");
    await expect(grid).toContainText("Deux contacts ne pourront plus partager un e-mail, comme contact@entreprise.fr.");
    await shot(page, "regle-e-mail");
    await ask("POST", "/schemas/tables/contacts.emails/duplicate_rules", {
      key: "email",
      labels: labels("Même e-mail"),
      fields: ["value"],
      loose: true,
    });

    // A form offers the e-mail of a contact among its fields, and finds by it.
    await page.goto(`${HOME}/${all.copy.slug}/objets/nos-modules/sales`);
    const its = await opened(page, "Formulaires publics");
    await its.getByRole("link", { name: /Créer un formulaire/ }).click();
    await page.getByLabel(/^Nom \(français\)/).fill("Nous écrire");
    await page.getByLabel(/^Nom \(anglais\)/).fill("Write to us");
    await page.getByLabel("Fiche visée").selectOption("Contact");
    await page.getByLabel("Retrouvée par").selectOption("E-mail – Même e-mail");
    for (const name of ["Prénom", "E-mail"]) {
      await page.getByLabel("Ajouter une question").selectOption(name);
    }
    await question(page, "E-mail").getByLabel("Obligatoire").check();
    await shot(page, "formulaire-contact");
    await page.getByRole("button", { name: "Créer un formulaire", exact: true }).click();
    await expect(page.getByText("Le formulaire est créé.", { exact: false })).toBeVisible();
    const here = part(page, "Ici");
    await here.getByRole("button", { name: "Ouvrir" }).click();
    const address = await here.getByLabel("Lien", { exact: true }).inputValue();
    await ask("POST", "/environments/batch/close", { name: "Nous écrire" });
    const emails = ["ada@example.com", "ada.l@example.com"];
    const known = await ask<{ id: string }>("POST", "/contacts", {
      contact: { last_name: "Lovelace" },
      emails: emails.map((value) => ({ kind: "work", value })),
    });

    // Someone known, then someone new: they read the same words.
    const visitors = await browser.newContext({ ...VISITOR, locale: "fr-FR", viewport: { width: 390, height: 800 } });
    const visitor = await visitors.newPage();
    visitor.on("pageerror", (error) => failures.push(error.message));
    const said: string[] = [];
    for (const [name, first, email] of [
      ["Byron", "Ada", "ADA.L@Example.com"],
      ["Riou", "Paul", "paul@example.com"],
    ] as const) {
      await visitor.goto(address);
      await expect(visitor.getByLabel(/^E-mail/)).toHaveAttribute("type", "email");
      await answer(visitor, { Nom: name, Prénom: first, "E-mail": email });
      await expect(visitor.getByText("Merci, votre message est bien envoyé.")).toBeVisible();
      said.push(await visitor.locator("body").innerText());
    }
    expect(said[0]).toBe(said[1]);
    await shot(visitor, "visiteur-contact");
    type Person = { id: string; last_name: string; first_name: string | null };
    const people = async () => (await ask<{ items: Person[] }>("GET", "/contacts")).items;
    await expect.poll(async () => (await people()).map((one) => one.last_name).sort()).toEqual(["Lovelace", "Riou"]);
    const found = (await people()).find(({ id }) => id === known.id)!;
    expect(found).toMatchObject({ last_name: "Lovelace", first_name: "Ada" });
    await page.reload();
    const came = page.getByRole("table", { name: "Ce qui est arrivé" });
    await expect(came.getByRole("row").nth(1)).toContainText("Fiche créée");
    await expect(came.getByRole("row").nth(2)).toContainText("Fiche retrouvée, 1 champ rempli");
    await shot(page, "contact-retrouve");
    expect(failures).toEqual([]);
  });
});
