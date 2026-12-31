import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { Structure } from "../../api/types/Structure.ts";
import { ItsObjects, Side } from "../schemas/objects/Layout.tsx";
import { ItsServices } from "../services/ItsServices.tsx";
import { ItsWidgets } from "../widgets/build/ItsWidgets.tsx";
import { ItsForms } from "../widgets/forms/ItsForms.tsx";
import { ItsEvents } from "../events/ItsEvents.tsx";
import { ItsWorkflows } from "./ItsWorkflows.tsx";

/** On the left of the pages about the workflows of a module: all that it has. */
export function ModuleSide({
  structure,
  modules,
  module,
}: {
  structure: Structure;
  modules: OwnModule[];
  module: string;
}) {
  return (
    <Side structure={structure} modules={modules} module={module}>
      <ItsObjects structure={structure} modules={modules} module={module} current={null} />
      <ItsWidgets structure={structure} module={module} />
      <ItsForms module={module} />
      <ItsServices module={module} />
      <ItsWorkflows module={module} />
      <ItsEvents module={module} />
    </Side>
  );
}
