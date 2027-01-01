import { beforeAll, expect, test } from "vitest";
import type { AutomationComing } from "../../api/types/AutomationComing.ts";
import type { ComingEvent } from "../../api/types/ComingEvent.ts";
import type { WorkflowComing } from "../../api/types/WorkflowComing.ts";
import type { DateRuleComing } from "../../api/types/DateRuleComing.ts";
import { load } from "../../i18n/index.ts";
import { waitComing } from "../workflows/automations/coming.ts";
import { stepComing } from "../workflows/coming.ts";
import { dateComing } from "./coming.ts";

beforeAll(() => load("fr-FR"));

/** The spaces that do not break are only for the screen. */
const plain = (told: object) => JSON.parse(JSON.stringify(told).replaceAll(/[\u00a0\u202f]/g, " "));
const event = (labels: string, details: DateRuleComing | AutomationComing | WorkflowComing, setting_id: string | null = "id") =>
  ({
    event: "event.to_call",
    labels: { fr: labels },
    module: { key: "support", labels: { fr: "Support" } },
    setting_id,
    details,
  }) as unknown as ComingEvent;

test("a date says what it is, and what it will have start", () => {
  const details: DateRuleComing = {
    day: "2027-01-01",
    field: { fr: "Prochain appel" },
    amount: 3,
    unit: "day",
    side: "before",
    guard: { fr: "Contact joignable" },
    launches: [{ object: "workflow", id: "w", labels: { fr: "Relance" } }],
  };
  expect(plain(dateComing.tell(event("Contact à rappeler", details)))).toEqual({
    title: "Contact à rappeler",
    source: "Date : Prochain appel",
    delay: "3 jours avant",
    because: "« Prochain appel » est le 01/01/2027",
    onlyIf: "« Contact joignable », regardé au moment du départ",
    launches: ["Workflow « Relance »"],
    setIn: "Module « Support », évènement « Contact à rappeler »",
  });
  const always = { ...details, amount: 0, guard: null, launches: [] };
  const told = dateComing.tell(event("Contact à rappeler", always));
  expect([told.delay, told.onlyIf, told.launches]).toEqual(["Le jour même", "Toujours", []]);
});

test("a wait says what it counts from, and what comes next", () => {
  const details: AutomationComing = {
    service: { fr: "Attendre" },
    amount: 4,
    unit: "day",
    since: { outcome: "failed", service: { fr: "Envoyer un SMS" } },
    next: { fr: "Créer une fiche" },
  };
  expect(plain(waitComing.tell(event("Accueillir", details)))).toEqual({
    title: "Suite de l'automatisme « Accueillir »",
    source: "Service : Attendre",
    delay: "4 jours après l'erreur de « Envoyer un SMS »",
    because: "L'automatisme attend : 4 jours après l'erreur de « Envoyer un SMS »",
    launches: ["Service « Créer une fiche »"],
    setIn: "Module « Support », automatisme « Accueillir »",
  });
  const first = plain(waitComing.tell(event("Accueillir", { ...details, amount: 1, unit: "hour", since: null, next: null }, null)));
  expect(first.delay).toBe("1 heure après son début");
  expect(first.launches).toEqual(["Fin de l'automatisme"]);
  expect(first.setIn).toBe("Module « Support », automatisme « Accueillir », supprimé depuis");
});

test("a step that expires says how long the record stayed, and where it goes", () => {
  const details: WorkflowComing = {
    kind: "expiration",
    step: { fr: "En attente" },
    after: { amount: 15, unit: "day" },
    to: { fr: "Fermé" },
  };
  expect(plain(stepComing.tell(event("Support", details)))).toEqual({
    title: "Expiration d'une étape du workflow « Support »",
    source: "Étape : En attente",
    delay: "15 jours après l'entrée dans l'étape",
    because: "La fiche est restée 15 jours à l'étape « En attente »",
    launches: ["Passage à « Fermé »"],
    setIn: "Module « Support », workflow « Support »",
  });
});

test("an action that a step does later says what it does, and if what", () => {
  const details: WorkflowComing = {
    kind: "action",
    step: { fr: "En attente" },
    after: { amount: 3, unit: "day" },
    action: {
      service: "crm:create_record",
      labels: { fr: "Créer une fiche" },
      target: { fr: "ticket" },
      name: "Relancer",
    },
    guard: { fr: "Client prioritaire" },
  };
  const told = plain(stepComing.tell(event("Support", details)));
  expect(told).toMatchObject({
    title: "Action programmée du workflow « Support »",
    delay: "3 jours après l'entrée dans l'étape",
    onlyIf: "« Client prioritaire », regardé au moment du départ",
    launches: ["Créer une fiche : Ticket « Relancer »"],
  });
  const always = stepComing.tell(event("Support", { ...details, guard: null }));
  expect(always.onlyIf).toBe("Toujours");
});
