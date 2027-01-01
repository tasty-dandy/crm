import { describe, expect, it } from "vitest";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { textOf } from "../../i18n/messages.ts";
import type { Reason } from "../../i18n/words.ts";
import { targetOf } from "../buttons/effect.ts";
import { hearersWith, sendablesOf } from "./sending.ts";

const workflow = (id: string, name: string, starts: string[], waits: string[] = []) => ({
  object: "workflow" as const,
  id,
  labels: { fr: name },
  definition: {
    multiple: false,
    starts: starts.map((event) => ({ event })),
    steps: [
      {
        key: "one",
        labels: { fr: "À planifier" },
        transitions: waits.map((event) => ({ event, to: "one" })),
      },
    ],
  } as unknown as WorkflowDefinition,
});

const usage = (id: string, name: string) => ({ object: "workflow", id, labels: { fr: name } });

it("only sends the events of the company, named as the buttons do", () => {
  const event = (name: string, module: string | null) =>
    ({ name, module, labels: { fr: name }, object: { fr: "Suivi" } }) as unknown as WorkflowEvent;
  const found = sendablesOf([event("account.created", null), event("event.done", "follow_up")]);
  expect(found.map(({ target }) => target)).toEqual([targetOf({ module: "follow_up", key: "done" })]);
});

describe("who hears an event", () => {
  const event = { key: "done", heard_by: [usage("w1", "Installation"), usage("w2", "Suivi")] };
  const other = workflow("w2", "Suivi", ["event.done"]);

  it("is told with the changes that are not saved", () => {
    const quiet = workflow("w1", "Installation", ["account.created"]);
    expect(hearersWith(event, [other], quiet)).toEqual(["Workflow « Suivi » : démarrage"]);
    const waits = workflow("w1", "Installation", ["account.created"], ["event.done"]);
    expect(hearersWith({ ...event, heard_by: [] }, [quiet], waits)).toEqual([
      "Workflow « Installation » : étape « À planifier »",
    ]);
  });

  it("can be automations, this one too once it starts on it", () => {
    const theirs = { object: "automation", id: "a1", labels: { fr: "Rappeler" } };
    const ours = (...starts: string[]) => ({
      object: "automation" as const,
      id: "",
      labels: { fr: "Relancer" },
      definition: { starts: starts.map((event) => ({ event, guard: null })), steps: [] },
    });
    const heard = { ...event, heard_by: [theirs] };
    expect(hearersWith(heard, [], ours())).toEqual(["Automatisme « Rappeler »"]);
    expect(hearersWith(heard, [], ours("event.done"))).toEqual([
      "Automatisme « Rappeler »",
      "Automatisme « Relancer »",
    ]);
    expect(hearersWith(heard, [], { ...ours(), id: "a1" })).toEqual([]);
  });

  it("can be nobody", () => {
    const quiet = workflow("w1", "Installation", ["account.created"]);
    expect(hearersWith({ ...event, heard_by: [] }, [quiet], quiet)).toEqual([]);
  });
});

it("a loop names the workflows that make it", () => {
  const loop = (more: object) =>
    textOf({ reason: "workflow_loop", to: { fr: "Contrôle" }, ...more } as unknown as Reason);
  expect(loop({ with: [{ fr: "Suivi client" }] })).toMatch(
    /^Ce workflow et « Suivi client » se relancent entre eux sans fin/,
  );
  expect(loop({ with: [] })).toMatch(/^Le workflow se relance lui-même sans fin/);
  // One that was kept before the others were told.
  expect(loop({})).toMatch(/^Le workflow se relance lui-même sans fin/);
});

it("an automation that stops says why", () => {
  const box = (more: object) =>
    textOf({ reason: "box_failed", service: { fr: "Créer une fiche" }, on: null, cause: null, ...more } as unknown as Reason);
  expect(box({ on: { fr: "Dossier" }, cause: { reason: "required" } })).toMatch(
    /^« Créer une fiche » a échoué\. Champ « Dossier » : .+ Rien n'est prévu dans ce cas/,
  );
  const loop = { reason: "automation_loop", automation: { fr: "Premier" }, with: [{ fr: "Second" }] };
  expect(box({ cause: loop })).toContain("L'automatisme « Premier » et « Second » se relancent entre eux sans fin");
  expect(textOf({ ...loop, with: [] } as unknown as Reason)).toMatch(/^L'automatisme « Premier » se relance lui-même/);
});
