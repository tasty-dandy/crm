import { describe, expect, it } from "vitest";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import { definitionOf, draftOf, newStep, subjectOf, withoutStep, withStep } from "./draft.ts";

const definition: WorkflowDefinition = {
  multiple: false,
  starts: [{ event: "account.created", guard: null }],
  steps: [
    {
      key: "ready",
      labels: { fr: "À préparer" },
      fields: ["extended.size"],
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
    { key: "closed", labels: { fr: "Clôturé" }, fields: [], transitions: [] },
  ],
};
const draft = draftOf({ labels: { fr: "Installation" }, definition });

describe("a workflow that is being set", () => {
  it("is sent as it was read", () => {
    expect(definitionOf(draft)).toEqual(definition);
  });

  it("gets a step after another one, with a button to go there", () => {
    const step = { ...newStep(draft.steps), key: "check", labels: { fr: "Contrôle" } };
    const { steps } = definitionOf(withStep(draft, step, 0, { fr: "Faire contrôler" }));
    expect(steps.map(({ key }) => key)).toEqual(["ready", "check", "closed"]);
    expect(steps[0]!.transitions.map(({ to }) => to)).toEqual(["closed", "check"]);
    expect(steps[0]!.transitions[1]).toEqual({
      event: null,
      button: { labels: { fr: "Faire contrôler" }, confirm: false },
      guard: null,
      otherwise: null,
      to: "check",
    });
  });

  it("loses a step with what led there", () => {
    const { steps } = definitionOf(withoutStep(draft, 1));
    expect(steps).toHaveLength(1);
    expect(steps[0]!.transitions).toEqual([]);
  });

  it("keeps the passage to a step whose key is typed again", () => {
    const steps = draft.steps.map((step) => (step.id === 1 ? { ...step, key: "done" } : step));
    expect(definitionOf({ ...draft, steps }).steps[0]!.transitions[0]!.to).toBe("done");
  });

  it("shows where the server has a problem", () => {
    expect(subjectOf("definition.steps[0].transitions[0].event", draft)).toEqual({
      type: "way",
      step: 0,
      way: 0,
    });
    expect(subjectOf("definition.steps[1]", draft)).toEqual({ type: "step", step: 1 });
    expect(subjectOf("definition.starts[0].guard", draft)).toEqual({ type: "workflow" });
    expect(subjectOf("labels.fr", draft)).toEqual({ type: "workflow" });
  });
});
