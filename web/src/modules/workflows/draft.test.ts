import { describe, expect, it } from "vitest";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import { addPath, placeOf } from "./address.ts";
import {
  addedCase,
  aloneIn,
  changedActions,
  changedCase,
  changedEvent,
  changedStep,
  definitionOf,
  type DraftEvent,
  type DraftRecords,
  type DraftStep,
  draftOf,
  eventLike,
  inTime,
  canExpire,
  linked,
  movedAction,
  movedCase,
  newAction,
  newCase,
  newEvent,
  newRecords,
  newStep,
  placedAt,
  rankOf,
  savedDraft,
  settledIn,
  subjectOf,
  unguardedWay,
  withGuardedWay,
  withoutExit,
  withoutStep,
} from "./draft.ts";
import { keepTyped, withOwnIds } from "../../ui/typing.ts";
import { caseText, happensText, type Known } from "./words.ts";

const definition: WorkflowDefinition = {
  multiple: false,
  starts: [{ event: "account.created", guard: null }],
  steps: [
    {
      key: "ready",
      labels: { fr: "À préparer" },
      fields: ["extended.size"],
      actions: [],
      exit_actions: [
        {
          key: "action_1",
          service: "crm:assign_owner",
          context: { object: "account" },
          guard: null,
          values: { record: { mode: "link", source: "record" } },
        },
      ],
      transitions: [
        {
          event: null,
          button: { labels: { fr: "Lancer" }, confirm: true },
          guard: "client",
          otherwise: { fr: "Pas encore client" },
          to: "closed",
        },
      ],
    },
    { key: "closed", labels: { fr: "Clôturé" }, fields: [], actions: [], transitions: [] },
  ],
};
const draft = draftOf({ labels: { fr: "Installation" }, definition });

describe("a workflow that is being set", () => {
  it("is sent as it was read", () => {
    expect(definitionOf(draft)).toEqual(definition);
  });

  it("does what comes later in the order of time, and sends it as it was added", () => {
    const set = structuredClone(definition);
    const action = set.steps[0]!.exit_actions![0]!;
    const later = (key: string, amount: number, unit: "hour" | "day") => ({
      ...action,
      key,
      after: { amount, unit },
    });
    set.steps[0]!.timed_actions = [later("a", 2, "day"), later("b", 3, "hour"), later("c", 48, "hour")];
    const draft = draftOf({ labels: {}, definition: set });
    expect(definitionOf(draft)).toEqual(set);
    const actions = draft.steps[0]!.actions.during;
    expect(inTime(actions).map(({ key }) => key)).toEqual(["b", "a", "c"]);
    // Only those of a same time change places.
    expect(movedAction(actions, 0, -1)).toBe(actions);
    expect(movedAction(actions, 0, 1).map(({ key }) => key)).toEqual(["c", "b", "a"]);
    expect(subjectOf("definition.steps[0].timed_actions[1].after.amount", draft)).toEqual({
      type: "action",
      step: 0,
      moment: "during",
      action: 1,
    });
    actions[0]!.after = { amount: 1.5, unit: "day" };
    expect(definitionOf(draft).steps[0]!.timed_actions![0]!.after).toEqual({ amount: null, unit: "day" });
  });

  it("keeps the fields that a button has people fill in", () => {
    const set = structuredClone(definition);
    const asks = [{ field: "extended.size", required: true, filled: false }];
    set.steps[0]!.transitions[0]!.button!.asks = asks;
    expect(definitionOf(draftOf({ labels: {}, definition: set })).steps[0]!.transitions[0]!.button!.asks).toEqual(asks);
    // Without any, it is as before.
    const none = draftOf({ labels: {}, definition });
    const without = definitionOf(none).steps[0]!.transitions[0]!.button!;
    expect("asks" in without).toBe(false);
  });

  it("keeps what a button asks and who it is for, the question only while it asks", () => {
    const question = [{ text: "Clôturer " }, { hole: { source: "record.fields.name" } }];
    const set = structuredClone(definition);
    Object.assign(set.steps[0]!.transitions[0]!.button!, { question, roles: ["r1"] });
    const draft = draftOf({ labels: {}, definition: set });
    expect(definitionOf(draft)).toEqual(set);
    draft.steps[0]!.events[0]!.confirm = false;
    expect(definitionOf(draft).steps[0]!.transitions[0]!.button).toEqual({
      labels: { fr: "Lancer" },
      confirm: false,
      roles: ["r1"],
    });
  });

  it("tells the steps that nothing leads to, until something does", () => {
    const step = { ...newStep(draft.steps), key: "check", labels: { fr: "Contrôle" } };
    const more = { ...draft, steps: [...draft.steps, step] };
    expect([...aloneIn(draft)]).toEqual([]);
    expect([...aloneIn(more)]).toEqual([step.id]);
    const button = newEvent([], { by: "button", cases: [newCase([], { to: step.id })] });
    expect([...aloneIn(changedStep(more, 1, { events: [button] }))]).toEqual([]);
    // Leading to each other is not enough.
    const other = { ...newStep(more.steps), key: "again", events: [button] };
    const back = { ...button, cases: [newCase([], { to: other.id })] };
    const loop = { ...more, steps: [...draft.steps, { ...step, events: [back] }, other] };
    expect(aloneIn(loop).size).toBe(2);
  });

  it("gets another way out when an arrow is drawn", () => {
    const [ready, closed] = draft.steps as [DraftStep, DraftStep];
    const event = ready.events[0]!;
    // What can already happen there: one more case, tried before « otherwise ».
    const again = linked(draft, ready, ready.id, { by: "event", event: event.id }, null);
    expect(again.subject).toEqual({ type: "event", step: ready.id, event: event.id });
    expect(again.draft.steps[0]!.events[0]!.cases.map(({ to }) => to)).toEqual([closed.id, ready.id]);
    // The one that led nowhere is used first.
    const lost = withoutStep(again.draft, closed.id);
    const held = changedEvent(lost, lost.steps[0]!, event.id, { cases: [newCase([])] });
    const filled = linked(held, held.steps[0]!, ready.id, { by: "event", event: event.id }, null);
    expect(filled.draft.steps[0]!.events[0]!.cases.map(({ to }) => to)).toEqual([ready.id]);

    const after = { amount: 3, unit: "day" } as const;
    const late = linked(draft, ready, closed.id, { by: "expiration", after }, null).draft;
    expect(definitionOf(late).steps[0]!.expiration).toEqual({ after, to: "closed" });
    // Once, and never to the same step.
    expect(canExpire(ready, closed.id)).toBe(true);
    expect(canExpire(ready, ready.id)).toBe(false);
    expect(canExpire(late.steps[0]!, closed.id)).toBe(false);
  });

  it("has the arrow without a guard tried last, whichever gets the guard", () => {
    const [ready, closed] = draft.steps as [DraftStep, DraftStep];
    const event = newEvent([], { event: "a.b", cases: [newCase([], { to: closed.id })] });
    const led = ({ cases }: Pick<DraftEvent, "cases">) => cases.map(({ to, guard }) => [to, guard]);
    expect(unguardedWay(event)).toBe(event.cases[0]);
    const added = withGuardedWay(event, ready.id, "big", "new");
    expect(led(added.event)).toEqual([[ready.id, "big"], [closed.id, null]]);
    expect(added.event.cases[0]!.id).toBe(added.guarded);
    const other = withGuardedWay(event, ready.id, "big", "there");
    expect(led(other.event)).toEqual([[closed.id, "big"], [ready.id, null]]);
    expect(other.guarded).toBe(event.cases[0]!.id);
    // With a guard already, the next arrow needs none.
    const guarded = { ...event, ...changedCase(event, event.cases[0]!.id, { guard: "big" }) };
    expect(unguardedWay(guarded)).toBeUndefined();
    // The guard goes on the last one: the other takes its place.
    const plain = { ...event, cases: [...event.cases, newCase(event.cases, { to: ready.id })] };
    expect(led(changedCase(plain, plain.cases[1]!.id, { guard: "big" }))).toEqual([
      [ready.id, "big"],
      [closed.id, null],
    ]);
  });

  it("puts a new step where it was asked for, and leaves the others where they are", () => {
    const step = { ...newStep(draft.steps), key: "check" };
    const [one, two] = draft.steps.map(({ key }) => key) as [string, string];
    const moved = { x: 48, y: 48 };
    const more = { ...draft, steps: [...draft.steps, step], places: { [two]: moved } };
    const seen = { [one]: { x: 0, y: 0 }, [two]: { x: 0, y: 96 }, gone: { x: 9, y: 9 } };
    expect(placedAt(more, step.id, { x: 240, y: 0 }, seen).places).toEqual({
      [one]: { x: 0, y: 0 },
      [two]: moved,
      check: { x: 240, y: 0 },
    });
  });

  it("shows the step again once what was added to it is undone", () => {
    const [first, second] = draft.steps.map(({ id }) => id) as [number, number];
    expect(settledIn(draft, { type: "new step" })).toEqual({ type: "step", step: first });
    expect(settledIn(draft, { type: "new event", step: second })).toEqual({ type: "step", step: second });
    const chosen = { type: "event", step: second, event: 1 } as const;
    expect(settledIn(draft, chosen)).toBe(chosen);
  });

  it("loses a step with the cases that led there, and what happened then is to be set", () => {
    const { steps } = definitionOf(withoutStep(draft, 1));
    expect(steps).toHaveLength(1);
    expect(steps[0]!.transitions).toMatchObject([{ button: { labels: { fr: "Lancer" } }, to: "" }]);
  });

  it("keeps the passage to a step whose key is typed again", () => {
    const steps = draft.steps.map((step) => (step.id === 1 ? { ...step, key: "done" } : step));
    expect(definitionOf({ ...draft, steps }).steps[0]!.transitions[0]!.to).toBe("done");
  });

  it("gives each action a key that no other has, and keeps it when it moves", () => {
    const [first, last] = [draft.steps[0]!, draft.steps[1]!];
    const more = { service: "crm:create_record", context: { object: "contact" }, values: {} };
    const one = newAction(draft, last.actions.enter, more);
    let next = changedActions(draft, last, "enter", [one]);
    const two = newAction(next, [one], more);
    next = changedActions(next, last, "enter", movedAction([one, two], two.id, -1));
    expect([one.key, two.key]).toEqual(["action_2", "action_3"]);
    const { steps } = definitionOf(next);
    expect(steps[1]!.actions.map(({ key }) => key)).toEqual(["action_3", "action_2"]);
    // An older version has none: it stays as it was.
    expect("exit_actions" in steps[1]!).toBe(false);
    expect(movedAction(first.actions.exit, 0, 1)).toEqual(first.actions.exit);
  });

  it("expires towards a step, that is not alone then", () => {
    const set = structuredClone(definition);
    Object.assign(set.steps[0]!, {
      transitions: [],
      expiration: { after: { amount: 15, unit: "day" }, to: "closed" },
    });
    const draft = draftOf({ labels: {}, definition: set });
    expect(definitionOf(draft)).toEqual(set);
    expect([...aloneIn(draft)]).toEqual([]);
    // Without the step, where it goes is to be set again.
    const without = definitionOf(withoutStep(draft, 1)).steps[0]!;
    expect(without.expiration).toEqual({ after: { amount: 15, unit: "day" }, to: "" });
    // Emptied, it never does.
    const expiration = { ...draft.steps[0]!.expiration, amount: null };
    const emptied = changedStep(draft, 0, { expiration });
    expect("expiration" in definitionOf(emptied).steps[0]!).toBe(false);
    expect([...aloneIn(emptied)]).toEqual([1]);
  });

  it("shows where the server has a problem", () => {
    expect(subjectOf("definition.steps[0].transitions[0].event", draft)).toEqual({
      type: "event",
      step: 0,
      event: 0,
    });
    expect(subjectOf("definition.steps[0].exit_actions[0].values.user", draft)).toEqual({
      type: "action",
      step: 0,
      moment: "exit",
      action: 0,
    });
    expect(subjectOf("definition.steps[1]", draft)).toEqual({ type: "step", step: 1 });
    expect(subjectOf("definition.starts[0].guard", draft)).toEqual({ type: "workflow" });
    expect(subjectOf("labels.fr", draft)).toEqual({ type: "workflow" });
  });
});

describe("a change that a workflow waits for", () => {
  const change = { field: "extended.headcount", from: 10, to: null };
  const start = { event: "account.updated", change, guard: null };
  const [first] = draftOf({ labels: {}, definition: { ...definition, starts: [start] } }).starts;

  it("is sent as it was read, with its values as they are", () => {
    const sent = definitionOf({ ...draft, starts: [first!] }).starts[0]!;
    expect(sent).toEqual(start);
    expect(first!.change).toEqual({ field: "extended.headcount", from: "10", to: "", as: "number" });
    // Nothing is said of it without any.
    expect("change" in definitionOf(draft).starts[0]!).toBe(false);
  });

  it("is a button's no more", () => {
    const button = draft.steps[0]!.events[0]!;
    const cases = [{ ...button.cases[0]!, change: first!.change }];
    const steps = [{ ...draft.steps[0]!, events: [{ ...button, cases }] }];
    expect("change" in definitionOf({ ...draft, steps }).steps[0]!.transitions[0]!).toBe(false);
  });
});

describe("a way that waits for records", () => {
  const records = {
    object: "m_support.ticket",
    filter: "grave",
    count: { quantity: "at_least", least: 2, guard: "closed" },
    total: { field: "extended.cost", is: "above", value: 10.5 },
  } as const;
  const [ready, closed] = definition.steps as [
    WorkflowDefinition["steps"][0],
    WorkflowDefinition["steps"][0],
  ];
  const withWay = (more: Partial<WorkflowDefinition["steps"][0]["transitions"][0]>) => ({
    ...definition,
    steps: [{ ...ready, transitions: [{ ...ready.transitions[0]!, ...more }] }, closed],
  });
  const again = (definition: WorkflowDefinition) =>
    definitionOf(draftOf({ labels: {}, definition }));

  it("is sent as it was read, with a button or by itself", () => {
    const withButton = withWay({ records });
    expect(again(withButton)).toEqual(withButton);
    const alone = withWay({ records, button: null, guard: null, otherwise: null });
    expect(again(alone)).toEqual(alone);
    expect(draftOf({ labels: {}, definition: alone }).steps[0]!.events[0]!.by).toBe("records");
    const told = withWay({ records, guard: null, otherwise: { fr: "Il en reste" } });
    expect(again(told)).toEqual(told);
  });

  it("asks for what is missing", () => {
    const sent = (more: Partial<DraftRecords>) => {
      const one = newCase([], { records: { ...newRecords("account"), ...more } });
      const event = newEvent([], { by: "records", cases: [one] });
      return definitionOf(changedStep(draft, 0, { events: [event] })).steps[0]!.transitions[0]!;
    };
    expect(sent({})).toEqual({
      event: null,
      button: null,
      guard: null,
      records: {
        object: "account",
        filter: null,
        count: { quantity: "all", least: null, guard: "" },
        total: null,
      },
      otherwise: null,
      to: "",
    });
    // Neither a part of a record nor none at all.
    for (const least of [0, 1.5, -1]) {
      expect(sent({ quantity: "at_least", least }).records!.count!.least).toBeNull();
    }
    expect(sent({ quantity: null }).records).toEqual({
      object: "account",
      filter: null,
      count: null,
      total: { field: "", is: "at_least", value: null },
    });
  });

  it("says what it waits for", () => {
    const labels = (fr: string) => ({ fr, en: fr });
    const known: Known = {
      events: [],
      guards: [{ key: "closed", labels: labels("Clôturé") }],
      values: { objects: [], lists: [] } as unknown as Known["values"],
      objects: [
        {
          object: "m_support.ticket",
          one: labels("Ticket"),
          names: labels("Tickets"),
          told_apart: false, relations: [],
          information: [
            {
              key: "extended.cost",
              labels: labels("Coût"),
              kind: "number",
              several: false,
              archived: false,
            },
          ],
        },
      ],
    };
    const text = (more: Partial<WorkflowDefinition["steps"][0]["transitions"][0]>) => {
      const event = draftOf({ labels: {}, definition: withWay(more) }).steps[0]!.events[0]!;
      return [happensText(known, event), caseText(known, event, event.cases[0]!)];
    };
    expect(text({ records, button: null, guard: null })).toEqual([
      "Les fiches sont prêtes",
      "une fois les fiches prêtes (Ticket : au moins 2 « Clôturé », total de « Coût » plus que 10,5)",
    ]);
    expect(text({ records: { ...records, total: null }, guard: "closed" })).toEqual([
      "Bouton « Lancer »",
      "si « Clôturé », une fois les fiches prêtes (Ticket : au moins 2 « Clôturé »)",
    ]);
  });
});

describe("what can happen at a step", () => {
  type Way = WorkflowDefinition["steps"][0]["transitions"][0];
  const way = (to: string, more: Partial<Way>): Way => ({
    event: null,
    button: null,
    guard: null,
    otherwise: null,
    to,
    ...more,
  });
  const at = (...transitions: Way[]) => {
    const [ready, closed] = definition.steps as [(typeof definition.steps)[0], (typeof definition.steps)[0]];
    const waiting = { ...closed, key: "waiting", labels: { fr: "En attente" } };
    return { ...definition, steps: [{ ...ready, transitions }, closed, waiting] };
  };
  const eventsOf = (definition: WorkflowDefinition) =>
    draftOf({ labels: {}, definition }).steps[0]!.events;
  const sent = (events: ReturnType<typeof eventsOf>) => {
    const whole = draftOf({ labels: {}, definition: at() });
    return definitionOf(changedStep(whole, 0, { events })).steps[0]!.transitions;
  };
  const close = { labels: { fr: "Clôturer" }, confirm: false };
  const known = { events: [], guards: [] } as unknown as Known;

  it("has the former ways of an event as its cases, in their order", () => {
    const [first, button, last] = [
      way("closed", { event: "a.b", guard: "one", otherwise: { fr: "Une" } }),
      way("closed", { button: close }),
      way("waiting", { event: "a.b", guard: "two", otherwise: { fr: "Deux" } }),
    ];
    const events = eventsOf(at(first, button, last));
    expect(events.map(({ by, cases }) => [by, cases.map(({ guard }) => guard)])).toEqual([
      ["event", ["one", "two"]],
      ["button", [null]],
    ]);
    // Nothing is lost, even a sentence that only one of them has.
    expect(sent(events)).toEqual([first, last, button]);
  });

  it("keeps two buttons apart, and the cases of one together", () => {
    const two = [way("closed", { button: close }), way("waiting", { button: close })];
    expect(eventsOf(at(...two))).toHaveLength(2);
    const key = { ...close, key: "button_1" };
    const one = [way("closed", { button: key, guard: "one" }), way("waiting", { button: key })];
    const events = eventsOf(at(...one));
    expect(events).toHaveLength(1);
    expect(sent(events)).toEqual(one);
    expect(events[0]!.cases.map((each) => caseText(known, events[0]!, each))).toEqual([
      "si « one »",
      "sinon",
    ]);
  });

  it("gives a button a key of its own once it has several cases", () => {
    const [one, other] = eventsOf(
      at(way("closed", { button: close }), way("closed", { button: { ...close, key: "button_1" } })),
    ) as [ReturnType<typeof newEvent>, ReturnType<typeof newEvent>];
    const keys = sent([{ ...one, ...addedCase(one) }, { ...other, ...addedCase(other) }]);
    expect(keys.map(({ button }) => button!.key)).toEqual([
      "button_2",
      "button_2",
      "button_1",
      "button_1",
    ]);
    expect(sent([one])[0]!.button).toEqual(close);
  });

  it("keeps « otherwise » last, whatever is added or moved", () => {
    const [one] = eventsOf(at(way("closed", { button: close })));
    const two = { ...one!, ...addedCase(one!, { guard: "two" }) };
    const three = { ...two, ...addedCase(two, { guard: "three" }) };
    const guards = ({ cases }: Pick<typeof three, "cases">) => cases.map(({ guard }) => guard);
    expect(guards(three)).toEqual(["two", "three", null]);
    expect(guards(movedCase(three, three.cases[0]!.id, 1))).toEqual(["three", "two", null]);
    expect(guards(movedCase(three, three.cases[1]!.id, 1))).toEqual(["two", "three", null]);
    expect(guards(movedCase(three, three.cases[2]!.id, -1))).toEqual(["two", "three", null]);
  });

  it("is never about the same event twice, but for the buttons", () => {
    const whole = draftOf({
      labels: {},
      definition: at(way("closed", { event: "a.b" }), way("closed", { button: close })),
    });
    const step = whole.steps[0]!;
    expect(eventLike(step, { by: "event", event: "a.b" })?.id).toBe(0);
    expect(eventLike(step, { by: "event", event: "a.c" })).toBeUndefined();
    expect(eventLike(step, { by: "button", event: "" })).toBeUndefined();
  });

  it("is found from any of its cases", () => {
    const button = { ...close, key: "button_1" };
    const whole = draftOf({
      labels: {},
      definition: at(
        way("closed", { event: "a.b", guard: "one" }),
        way("waiting", { event: "a.b" }),
        way("closed", { button, guard: "one" }),
        way("waiting", { button }),
      ),
    });
    expect(rankOf(whole.steps[0]!, 1)).toBe(2);
    expect(subjectOf("definition.steps[0].transitions[3].to", whole)).toEqual({
      type: "event",
      step: 0,
      event: 1,
    });
  });
});

describe("a record added to a workflow", () => {
  const back = "comptes/0190";
  const placeIn = (query: Record<string, string>) => placeOf(new URLSearchParams(query));

  it("has its page lead back", () => {
    const [page, query] = addPath("tickets/nouveau", { workflow: "0190-ab", back }).split("?");
    expect(page).toBe("tickets/nouveau");
    expect(placeOf(new URLSearchParams(query))).toEqual({ workflow: "0190-ab", back });
  });

  it("never leads outside", () => {
    expect(placeIn({ workflow: "0190-ab" })).toBeNull();
    expect(placeIn({ workflow: "0190-ab", retour: "https://example.com" })).toBeNull();
    expect(placeIn({ workflow: "0190-ab", retour: "//example.com" })).toBeNull();
    expect(placeIn({ workflow: "../users", retour: back })).toBeNull();
  });
});

describe("an arrow that is deleted", () => {
  const draft = draftOf({ labels: {}, definition });
  const step = draft.steps[0]!;
  const event = { ...step.events[0]!, cases: [newCase([], { to: 1 }), { ...newCase([]), id: 1, to: 0 }] };
  const two = changedStep(draft, step.id, { events: [event], expiration: { amount: 2, unit: "day", to: 1 } });

  it("leaves the other ways out of what happens", () => {
    const next = withoutExit(two, step.id, { event: event.id, case: 0 });
    expect(next.steps[0]!.events[0]!.cases.map(({ id }) => id)).toEqual([1]);
    // What happens goes with the last one.
    expect(withoutExit(next, step.id, { event: event.id, case: 1 }).steps[0]!.events).toEqual([]);
  });

  it("has the step never expire", () => {
    const next = withoutExit(two, step.id, "expiration").steps[0]!;
    expect(next.expiration.amount).toBeNull();
    expect(next.events).toEqual([event]);
  });
});

describe("once it is saved", () => {
  // The last step has another number than its place.
  const before = draftOf({ labels: {}, definition });
  const added = newStep([...before.steps, { ...before.steps[1]!, id: 5 }]);
  const [ready, closed] = before.steps as [DraftStep, DraftStep];
  const sent = {
    ...before,
    steps: [ready, { ...added, key: "late", labels: { fr: "Tard" } }, closed],
  };
  const answer = { labels: {}, definition: definitionOf(sent) };
  const saved = withOwnIds(sent, savedDraft(sent, answer));

  it("keeps the numbers of its steps, and where they lead", () => {
    expect(saved.steps.map(({ id }) => id)).toEqual(sent.steps.map(({ id }) => id));
    expect(definitionOf(saved)).toEqual(answer.definition);
    expect(saved.steps[1]!.saved).toBe(true);
  });

  it("keeps what was typed since, and the key of each step that is there", () => {
    const now = changedStep(sent, added.id, { labels: { fr: "Plus tard" }, key: "later" });
    const kept = keepTyped(sent, saved, now);
    expect(kept.steps[1]).toMatchObject({ key: "late", labels: { fr: "Plus tard" }, saved: true });
    expect(definitionOf(kept).steps[0]!.transitions[0]!.to).toBe("closed");
  });
});
