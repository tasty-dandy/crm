import type { ScreenModule } from "../../core/module.ts";
import { StructurePage } from "./StructurePage.tsx";

/** Custom properties. The other blocks show theirs with these components. */
export const schemas: ScreenModule = {
  menu: [],
  routes: [{ path: "proprietes/structures/:id", element: <StructurePage /> }],
};
