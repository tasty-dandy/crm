import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { ItsObjects, Side } from "../../schemas/objects/Layout.tsx";
import { ItsWidgets } from "../build/ItsWidgets.tsx";
import { ItsPages } from "./ItsPages.tsx";

interface Known {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
}

/** What is in the module, beside one of its pages. */
export const sideOf = ({ structure, modules }: Known, module: string) => (
  <Side structure={structure} modules={modules} module={module}>
    <ItsObjects structure={structure} modules={modules} module={module} current={null} />
    <ItsWidgets structure={structure} module={module} />
    <ItsPages structure={structure} module={module} />
  </Side>
);
