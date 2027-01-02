import { expect, it } from "vitest";
import type { AutomationPassage } from "../../../api/types/AutomationPassage.ts";
import { byText, endText, isOpen, passageDetails, passageName, stateOf } from "./runs.ts";

const passage: AutomationPassage = {
  id: "p1",
  service: { fr: "Envoyer un SMS" },
  turn: 1,
  asked_at: "2026-12-31T09:42:00Z",
  due_at: null,
  ended_at: "2026-12-31T09:42:00Z",
  outcome: "succeeded",
  reason: null,
  field: null,
  made: null,
  sent: null,
  computed: null,
  launched: null,
  kept: null,
  chosen: null,
  example: false,
};

it("tells each time that a box is done", () => {
  expect(passageName(passage)).toBe("Envoyer un SMS");
  expect(passageName({ ...passage, turn: 2 })).toBe("Envoyer un SMS, 2e fois");
  expect(passageDetails(passage)).toEqual([]);
  const failed = { ...passage, outcome: "failed" as const };
  // Nothing is made up when the CRM itself failed.
  expect(passageDetails(failed)).toEqual(["Une erreur est survenue dans le CRM."]);
  const unknown = passageDetails({ ...failed, reason: { reason: "service_result_unknown" } });
  expect(unknown[0]).toContain("on ne sait pas si le service a agi");
  const field = passageDetails({ ...failed, field: { fr: "Dossier" }, reason: { reason: "required" } });
  expect(field[0]).toMatch(/^Champ « Dossier » : /);
  const launched = { id: "r2", labels: { fr: "Relancer" } };
  expect(passageDetails({ ...passage, launched })).toEqual(["A lancé « Relancer »"]);
  expect(passageDetails({ ...passage, kept: { fr: "Responsable" } })).toEqual([
    "Personne n'était là : « Responsable » garde sa valeur",
  ]);
});

it("knows a wait from a call", () => {
  const open = { ...passage, outcome: null, ended_at: null };
  expect(stateOf(open)).toBe("running");
  const waits = { ...open, due_at: "2026-12-31T10:42:00Z" };
  expect(stateOf(waits)).toBe("waiting");
  expect(passageDetails(waits)[0]).toMatch(/^Reprendra : /);
  expect(stateOf({ ...waits, outcome: "stopped" })).toBe("stopped");
});

it("tells what had it start and why it ended", () => {
  const sender = { kind: "launch" as const, workflow: { fr: "Installation" } };
  expect(byText({ ...sender, to: { fr: "Posée" } })).toBe("Workflow « Installation », étape « Posée »");
  expect(byText({ ...sender, to: null })).toBe("Automatisme « Installation »");
  expect(endText({ outcome: "done", reason: null })).toBeNull();
  expect(endText({ outcome: null, reason: null })).toBeNull();
  expect(endText({ outcome: "stopped", reason: null })).toBe("Un administrateur l'a arrêté.");
  expect(endText({ outcome: "stopped", reason: { reason: "run_archived" } })).toContain("archivée");
  expect([isOpen({ outcome: "done" }, 0), isOpen({ outcome: "done" }, 1), isOpen({ outcome: null }, 3)]).toEqual([true, false, true]);
});
