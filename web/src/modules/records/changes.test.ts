import { expect, test } from "vitest";
import type { Change } from "../../api/types/Change.ts";
import type { TeamChoice } from "../../api/types/TeamChoice.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import { chosenTexts, describeCommon } from "./changes.ts";
import type { RecordKind } from "./kind.ts";

const TABLE = "m_sales.base__accounts__contracts";
const field = (key: string, name: string) =>
  ({ id: key, key, column_name: `x_${key}`, labels: { fr: name }, type: "text", multiple: false, archived_at: null }) as unknown as Field;
const fields = [field("number", "Numéro"), field("place", "Lieu")];
const words = {
  fields: [],
  own: {},
  schemas: [{ id: "c", target: TABLE, name: "c", fields, lists: [], norms: [], created_at: "", archived_at: null }],
  linked: [{ module: "sales", object: "accounts", key: "contracts", labels: { fr: "Contrats" }, table: TABLE, kind: "lines" }],
};
const kind = { name: "accounts", one: "account", labels: { name: "Nom" } } as unknown as RecordKind<string>;

const change = (row_id: string, before: unknown, after: unknown, table_name = TABLE) =>
  ({ table_name, row_id, action: "update", before, after }) as unknown as Change;
const told = (...changes: Change[]) =>
  describeCommon(kind, { kind: "account.updated", changes } as unknown as Event, words as never);

test("a line that is added is told with its values", () => {
  // The row, then its properties.
  const empty = { id: "1", x_number: null, x_place: null };
  const line = told(change("1", null, empty), change("1", empty, { ...empty, x_number: "C-1", x_place: "Brest" }));
  expect(line.verb).toBe("a ajouté une ligne à « Contrats »");
  expect(line.details).toEqual(["C-1, Brest"]);
});

test("a line that changes is told before and after", () => {
  const line = told(change("1", { x_number: "C-1", x_place: "Brest" }, { x_number: "C-1", x_place: "Lyon" }));
  expect(line.verb).toBe("a modifié une ligne de « Contrats »");
  expect(line.details).toEqual(["C-1, Lyon", "Lieu : Brest → Lyon"]);
});

test("a line that is removed is still named, even when it was empty", () => {
  expect(told(change("1", { x_number: "C-1", x_place: null }, null)).details).toEqual(["C-1"]);
  expect(told(change("1", { x_number: null, x_place: null }, null)).details).toEqual(["Ligne vide"]);
});

test("several lines are told one by one", () => {
  const line = told(
    change("1", { x_number: "C-1", x_place: null }, null),
    change("2", null, { x_number: "C-2", x_place: null }),
  );
  expect(line.details).toEqual(["Contrats, ligne retirée : C-1", "Contrats, ligne ajoutée : C-2"]);
});

test("a record that goes through a workflow tells from where, to where and why", () => {
  const passage = (kind_: string, more: object) => {
    const last = { workflow: { fr: "Installation" }, from: null, to: { fr: "En cours" }, ...more };
    const changes = [change("1", null, { last }, "workflows.instances")];
    const event = { kind: `workflow_instance.${kind_}`, changes } as unknown as Event;
    const { verb, details } = describeCommon(kind, event, words as never);
    return [verb, ...details];
  };
  const created = { kind: "event", object: { fr: "Compte" }, labels: { fr: "Création" } };
  expect(passage("started", { by: created })).toEqual([
    "a démarré le workflow « Installation » à l'étape « En cours »",
    "Évènement : Compte · Création",
  ]);
  const button = { kind: "button", labels: { fr: "Lancer" } };
  expect(passage("advanced", { from: { fr: "À préparer" }, by: button })).toEqual([
    "a fait avancer « Installation » : À préparer → En cours",
    "Bouton « Lancer »",
  ]);
  expect(passage("start_refused", { by: created })).toEqual([
    "n'a pas redémarré le workflow « Installation »",
    "Il est déjà en cours, à l'étape « En cours ».",
    "Évènement : Compte · Création",
  ]);

  const expected = { guard: { fr: "Est clôturé" }, quantity: "all", least: null };
  const total = { field: { fr: "Coût" }, is: "at_least", value: 10 };
  const forced = {
    kind: "force",
    reason: "Le client a annulé",
    button: { fr: "Clôturer" },
    unmet: { guard: null, records: { names: { fr: "Tickets" }, all: 3, met: 2, expected, total } },
  };
  expect(passage("forced", { from: { fr: "Contrôle" }, by: forced })).toEqual([
    "a forcé « Installation » : Contrôle → En cours",
    "Raison : Le client a annulé",
    "Bouton « Clôturer »",
    "Condition non remplie : Tickets : 2 sur 3 remplissent « Est clôturé ». Il les faut toutes. Le total de « Coût » n'est pas au moins 10.",
  ]);
  const unmet = { guard: { fr: "Signé" }, records: null };
  expect(passage("forced", { from: { fr: "Contrôle" }, by: { ...forced, button: null, unmet } })).toEqual([
    "a forcé « Installation » : Contrôle → En cours",
    "Raison : Le client a annulé",
    "Condition non remplie : « Signé » n'est pas rempli.",
  ]);
  const expired = { kind: "expired", after: { amount: 15, unit: "day" } };
  expect(passage("advanced", { from: { fr: "En attente" }, by: expired })).toEqual([
    "a fait avancer « Installation » : En attente → En cours",
    "L'étape a expiré, après 15 jours",
  ]);
  const moved = { kind: "move", reason: "Étape sans issue", from_version: 1, to_version: 2, same_step: true };
  expect(passage("moved", { from: { fr: "En cours" }, by: moved })).toEqual([
    "a déplacé « Installation » de la version 1 à la version 2",
    "Étape « En cours » conservée",
    "Raison : Étape sans issue",
  ]);
  expect(passage("moved", { from: { fr: "Contrôle" }, by: { ...moved, same_step: false } })[1]).toBe(
    "Étape : Contrôle → En cours",
  );
});

test("what a workflow made or could not do is told", () => {
  const made = [
    { object: "m_support:ticket", id: "9", target: "m_support.ticket", labels: { fr: "ticket" } },
  ];
  const last = {
    workflow: { fr: "Installation" },
    from: { fr: "À préparer" },
    to: { fr: "En cours" },
    by: { kind: "button", labels: { fr: "Lancer" } },
    made,
  };
  const line = (kind_: string, table: string, after: object) =>
    describeCommon(
      kind,
      { kind: kind_, changes: [change("1", null, after as never, table)] } as unknown as Event,
      words as never,
    );
  const advanced = line("workflow_instance.advanced", "workflows.instances", { last });
  expect(advanced.records).toEqual([
    { target: "m_support.ticket", id: "9", object: "Ticket, fiche créée" },
  ]);
  const ofTicket = line("workflow_instance.records_made", "workflows.instances", { last });
  expect(ofTicket.verb).toBe(
    "a créé cette fiche depuis le workflow « Installation », à l'étape « En cours »",
  );
  const reason = {
    reason: "action_failed",
    to: { fr: "En cours" },
    step: { fr: "En cours" },
    moment: "enter",
    rank: 2,
    service: { fr: "Créer une fiche" },
    creates: true,
    object: { fr: "Ticket" },
    name: "Livrer la tireuse",
    on: { fr: "Contact" },
    cause: { reason: "required" },
  };
  const failed = line("workflow_failure.created", "workflows.failures", {
    labels: { fr: "Installation" },
    instance_id: null,
    by: { kind: "event" },
    reason,
  });
  expect(failed.verb).toBe("n'a pas pu démarrer le workflow « Installation »");
  expect(failed.details).toEqual([
    "Le passage à « En cours » n'a pas pu se faire. La fiche « Livrer la tireuse » (Ticket) n'a pas été créée. Champ « Contact » : À remplir. Rien n'a été enregistré.",
  ]);
});

test("what a step did later is told, and what it will never do", () => {
  const passage = (kind_: string, last: object) => {
    const changes = [change("1", null, { last } as never, "workflows.instances")];
    const event = { kind: `workflow_instance.${kind_}`, changes } as unknown as Event;
    const { verb, details } = describeCommon(kind, event, words as never);
    return [verb, ...details].map((text) => text.replaceAll("\u00a0", " "));
  };
  const action = {
    service: "crm:create_record",
    labels: { fr: "Créer une fiche" },
    target: { fr: "ticket" },
    name: "Relancer",
  };
  const by = { kind: "timed", after: { amount: 3, unit: "day" }, action };
  const last = { workflow: { fr: "Suivi" }, from: null, to: { fr: "En attente" }, by };
  const why = "Tout seul, après 3 jours à « En attente »";
  expect(passage("acted", last)).toEqual([
    "a fait dans « Suivi » : Créer une fiche : Ticket « Relancer »",
    why,
  ]);
  expect(passage("action_passed_over", { ...last, guard: { fr: "Client" } })).toEqual([
    "a passé une action de « Suivi » : Créer une fiche : Ticket « Relancer »",
    why,
    "Condition non remplie : Client",
  ]);
  const left = { ...last, from: { fr: "En attente" }, to: { fr: "En cours" } };
  const button = { kind: "button", labels: { fr: "Reprendre" } };
  expect(passage("advanced", { ...left, by: button, dropped: 2 }).at(-1)).toBe(
    "2 actions programmées supprimées",
  );
  const kept = [{ fr: "Responsable" }];
  expect(passage("advanced", { ...left, by: button, kept }).at(-1)).toBe(
    "Personne n'a fait ce passage : « Responsable » garde sa valeur",
  );
});

test("the event that a workflow sends links it to the one that it starts", () => {
  const passage = (kind_: string, last: object) => {
    const changes = [change("1", null, { last } as never, "workflows.instances")];
    const event = { kind: `workflow_instance.${kind_}`, changes } as unknown as Event;
    const { verb, details } = describeCommon(kind, event, words as never);
    return [verb, ...details];
  };
  const labels = { fr: "Installation terminée" };
  const ended = {
    workflow: { fr: "Installation" },
    from: { fr: "En cours" },
    to: { fr: "Terminée" },
    by: { kind: "button", labels: { fr: "Terminer" } },
    sent_events: [{ id: "e", labels }],
  };
  expect(passage("advanced", ended)).toEqual([
    "a fait avancer « Installation » : En cours → Terminée",
    "Bouton « Terminer »",
    "A déclenché « Installation terminée »",
  ]);
  const from = { workflow: { fr: "Installation" }, to: { fr: "Terminée" } };
  const by = { kind: "event", name: "event.installation_done", object: { fr: "Suivi" }, labels };
  const started = { workflow: { fr: "Suivi client" }, from: null, to: { fr: "À appeler" } };
  expect(passage("started", { ...started, by: { ...by, from } })).toEqual([
    "a démarré le workflow « Suivi client » à l'étape « À appeler »",
    "Évènement : Suivi · Installation terminée",
    "Déclenché par le workflow « Installation », à l'étape « Terminée »",
  ]);
  // A button of the record sent it.
  expect(passage("started", { ...started, by })).toHaveLength(2);
});

test("how the call of a service by a workflow went is told", () => {
  const line = (kind_: string, more: object) => {
    const after = {
      labels: { fr: "Installation" },
      step: { fr: "En cours" },
      moment: "enter",
      service: { fr: "Envoyer un SMS" },
      reason: null,
      example: false,
      ...more,
    };
    const changes = [change("1", null, after as never, "workflows.calls")];
    const event = { kind: `workflow_call.${kind_}`, changes } as unknown as Event;
    const { verb, details } = describeCommon(kind, event, words as never);
    return [verb, ...details];
  };
  const place = "Installation · en entrant dans « En cours »";
  expect(line("done", {})).toEqual(["a appelé le service « Envoyer un SMS »", place]);
  expect(line("done", { example: true })).toEqual([
    "a appelé le service « Envoyer un SMS »",
    place,
    "En test, rien n'est vraiment parti.",
  ]);
  const verb = "n'a pas pu appeler le service « Envoyer un SMS »";
  const [failed, why, where] = line("failed", { reason: { reason: "service_refuses", status: 503 } });
  expect([failed, where]).toEqual([verb, place]);
  expect(why).toContain("503");
  expect(line("failed", { reason: { reason: "code_stopped" } })[1]).toMatch(/^Ce service est arrêté/);
  expect(line("failed", {})[1]).toBe("Une erreur est survenue dans le CRM.");
});

test("why an event had nothing start is told, without naming another record", () => {
  const refused = (why: object) =>
    describeCommon(
      kind,
      {
        kind: "workflow_refusal.created",
        changes: [
          change(
            "1",
            null,
            {
              labels: { fr: "Installation" },
              by: {
                kind: "event",
                name: "event.requested",
                object: { fr: "Ventes" },
                labels: { fr: "Installation demandée" },
              },
              why,
            } as never,
            "workflows.refusals",
          ),
        ],
      } as unknown as Event,
      words as never,
    );
  const line = refused({ reason: "no_linked", link: { fr: "Compte principal" } });
  expect(line.verb).toBe("n'a pas pu démarrer le workflow « Installation »");
  expect(line.details).toEqual([
    "« Compte principal » est vide sur cette fiche : il n'y a aucune fiche à suivre.",
    "Évènement : Ventes · Installation demandée",
  ]);
  expect(refused({ reason: "not_foreseen", object: { fr: "Contact" } }).details[0]).toBe(
    "Le départ ne dit pas quelle fiche suivre depuis ce type de fiche : Contact.",
  );
  expect(refused({ reason: "archived", link: null }).details[0]).toBe("Cette fiche est archivée.");
});

test("what changes in a specialization is told with the record, not as a line", () => {
  const specialized = { ...words, linked: words.linked.map((one) => ({ ...one, kind: "specialization", host: null })) };
  const changes = [change("1", { x_number: null, x_place: "Brest" }, { x_number: "C-1", x_place: "Lyon" })];
  const event = { kind: "account.updated", changes } as unknown as Event;
  const { details } = describeCommon(kind, event, specialized as never);
  expect(details).toEqual(["Contrats, Numéro : vide → C-1", "Contrats, Lieu : Brest → Lyon"]);
});

test("what changes in the specialization of a row is told with this row", () => {
  const [lines] = words.linked;
  const own = { ...lines!, table: "m_sales.contract__site", labels: { fr: "Chantier" }, kind: "specialization", host: lines!.table };
  const specialized = {
    ...words,
    linked: [...words.linked, own],
    schemas: [...words.schemas, { target: own.table, archived_at: null, fields }],
  };
  const row = { x_number: "C-1", x_place: "Brest" };
  const site = change("9", { row_id: "1", x_number: "S-1" }, { row_id: "1", x_number: "S-2" }, own.table);
  const told = (...changes: object[]) => {
    const event = { kind: "account.updated", changes } as unknown as Event;
    return describeCommon(kind, event, specialized as never).details;
  };
  const both = told(change("1", row, { ...row, x_place: "Lyon" }), site);
  expect(both).toEqual(["C-1, Lyon", "Lieu : Brest → Lyon", "Chantier, Numéro : S-1 → S-2"]);
  // Nothing else changed in the row.
  expect(told(site)).toEqual(["Chantier, Numéro : S-1 → S-2"]);
});

test("what a button asked for is told with the passage", () => {
  const last = { workflow: { fr: "Vente" }, from: { fr: "Ouvert" }, to: { fr: "Perdu" },
    by: { kind: "button", labels: { fr: "Perdre" } } };
  const changes = [
    change("1", { name: "ACME" }, { name: "ACME 2" }, "accounts.accounts"),
    change("2", null, { last }, "workflows.instances"),
  ];
  const event = { kind: "workflow_instance.advanced", changes } as unknown as Event;
  const named = { name: "accounts", one: "account", fields: ["name"], labels: { name: "Nom" } };
  const line = describeCommon(named as unknown as RecordKind<string>, event, {
    ...words,
    own: undefined,
  } as never);
  expect(line.verb).toContain("Perdu");
  expect(line.details.some((one) => one.includes("Nom") && one.includes("ACME 2"))).toBe(true);
});

test("tells how someone of a team was chosen, or why nobody was", () => {
  const one = { field: { fr: "Responsable" }, team: "Ventes", way: "turn", person: "hugo" } as const;
  const tell = (more: Partial<TeamChoice>) => chosenTexts([{ ...one, ...more }], () => "Hugo Petit")[0];
  expect(tell({})).toBe("Responsable : Hugo Petit, à son tour dans « Ventes »");
  expect(tell({ way: "least", count: 8, guard: { fr: "Lead en cours" } })).toBe(
    "Responsable : Hugo Petit, qui a le moins de fiches dans « Ventes » (8, « Lead en cours »)",
  );
  expect(tell({ by_default: true })).toBe("Responsable : Hugo Petit, car personne n'était libre dans « Ventes »");
  expect(tell({ person: null, passed_over: { away: 1, full: 2, barred: 0 } })).toBe(
    "Responsable : personne n'était libre dans « Ventes » (1 absence, 2 au maximum)",
  );
  expect(tell({ team: null, person: null, passed_over: { away: 0, full: 0, barred: 0 } })).toContain("une équipe supprimée");
});
