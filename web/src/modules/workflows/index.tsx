import { type ComponentType, lazy, Suspense } from "react";
import type { AutomationDefinition } from "../../api/types/AutomationDefinition.ts";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowRefused } from "../../api/types/WorkflowRefused.ts";
import type { WorkflowTrigger } from "../../api/types/WorkflowTrigger.ts";
import type { WorkflowStart } from "../../api/types/WorkflowStart.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { workflowPath, WORKFLOWS_PATH } from "./address.ts";
import { automationPath, AUTOMATIONS_PATH } from "./automations/address.ts";
import { waitComing } from "./automations/coming.ts";
import { byText } from "./automations/runs.ts";
import { useWorkflowEvents } from "./queries.ts";
import { whyText } from "./refused.ts";
import { eventText } from "./words.ts";

/** They only come when someone sets a workflow. */
const load = () => import("./WorkflowPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const List = lazy(() =>
  import("./WorkflowsPage.tsx").then((page) => ({ default: page.WorkflowList }), failed),
);
const New = lazy(() => load().then((page) => ({ default: page.NewWorkflow }), failed));
const Edit = lazy(() => load().then((page) => ({ default: page.EditWorkflow }), failed));
const Automations = lazy(() =>
  import("./automations/AutomationsPage.tsx").then((page) => ({ default: page.AutomationList }), failed),
);
const loadAutomation = () => import("./automations/AutomationPage.tsx");
const NewAutomation = lazy(() =>
  loadAutomation().then((page) => ({ default: page.NewAutomation }), failed),
);
const EditAutomation = lazy(() =>
  loadAutomation().then((page) => ({ default: page.EditAutomation }), failed),
);

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const workflow: ObjectLook = { icon: "tree", color: "blue", path: (id) => workflowPath(id) };
const automation: ObjectLook = { icon: "tree", color: "teal", path: (id) => automationPath(id) };

const refusal: ObjectLook = {
  icon: "tree",
  color: "orange",
  value: (field, value) =>
    field === "why" && value ? whyText(value as unknown as WorkflowRefused) : undefined,
};

const run: ObjectLook = {
  icon: "tree",
  color: "teal",
  value: (field, value) => {
    if (field === "by" && value) return byText(value as unknown as WorkflowTrigger);
    if (field === "outcome" && value) {
      return t.automations.runs.states[value as keyof typeof t.automations.runs.states];
    }
    return field === "reason" && value ? (textOf(value as unknown as Reason) ?? undefined) : undefined;
  },
};

/** The steps that records go through, set by each company in its modules. */
export const workflows: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: WORKFLOWS_PATH, element: shown(List) },
    { path: `${WORKFLOWS_PATH}/nouveau`, element: shown(New) },
    { path: `${WORKFLOWS_PATH}/:id`, element: shown(Edit) },
    { path: AUTOMATIONS_PATH, element: shown(Automations) },
    { path: `${AUTOMATIONS_PATH}/nouveau`, element: shown(NewAutomation) },
    { path: `${AUTOMATIONS_PATH}/:id`, element: shown(EditAutomation) },
  ],
  objects: {
    workflow,
    automation,
    workflow_instance: { icon: "tree", color: "blue" },
    workflow_refusal: refusal,
    automation_run: run,
  },
  coming: { automation: waitComing },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const events = useWorkflowEvents().data ?? [];
    /** What both have: their module, and the records that they are about. */
    const common = (field: string, value: unknown) => {
      if (field === "module") {
        const module = modules?.find(({ key }) => key === value);
        return module && named(module.labels);
      }
      if (field !== "object") return undefined;
      const object = structure && objectsOf(structure).find((one) => one.object === value);
      return object && ownName(object.one);
    };
    const startsText = (starts: WorkflowStart[]) =>
      starts.map(({ event }) => t.workflows.start(eventText({ events }, event)));
    return {
      workflow_refusal: refusal,
      workflow: {
        ...workflow,
        value: (field, value) => {
          if (field !== "definition") return common(field, value);
          const { starts, steps } = value as unknown as WorkflowDefinition;
          return [...startsText(starts), ...steps.map(({ labels }) => named(labels))].join(" → ");
        },
      },
      automation: {
        ...automation,
        value: (field, value) => {
          if (field !== "definition") return common(field, value);
          const { starts, boxes } = value as unknown as AutomationDefinition;
          return [...startsText(starts), t.automations.boxCount(boxes.length)].join(" → ");
        },
      },
    };
  },
};
