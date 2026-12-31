import { type ComponentType, lazy, Suspense } from "react";
import type { WorkflowDefinition } from "../../api/types/WorkflowDefinition.ts";
import type { WorkflowRefused } from "../../api/types/WorkflowRefused.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { workflowPath, WORKFLOWS_PATH } from "./address.ts";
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

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const workflow: ObjectLook = { icon: "tree", color: "blue", path: (id) => workflowPath(id) };

const refusal: ObjectLook = {
  icon: "tree",
  color: "orange",
  value: (field, value) =>
    field === "why" && value ? whyText(value as unknown as WorkflowRefused) : undefined,
};

/** The steps that records go through, set by each company in its modules. */
export const workflows: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: WORKFLOWS_PATH, element: shown(List) },
    { path: `${WORKFLOWS_PATH}/nouveau`, element: shown(New) },
    { path: `${WORKFLOWS_PATH}/:id`, element: shown(Edit) },
  ],
  objects: { workflow, workflow_instance: { icon: "tree", color: "blue" }, workflow_refusal: refusal },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const events = useWorkflowEvents().data ?? [];
    return {
      workflow_refusal: refusal,
      workflow: {
        ...workflow,
        value: (field, value) => {
          if (field === "module") {
            const module = modules?.find(({ key }) => key === value);
            return module && named(module.labels);
          }
          if (field === "object") {
            const object = structure && objectsOf(structure).find((one) => one.object === value);
            return object && ownName(object.one);
          }
          if (field !== "definition") return undefined;
          const { starts, steps } = value as unknown as WorkflowDefinition;
          return [
            ...starts.map(({ event }) => t.workflows.start(eventText({ events }, event))),
            ...steps.map(({ labels }) => named(labels)),
          ].join(" → ");
        },
      },
    };
  },
};
