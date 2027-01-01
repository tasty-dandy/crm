import type { ScreenModule } from "../../core/module.ts";

/** The actions that the rules of the company refuse. Set in « Modules », on each object. */
export const refusals: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: {
    refusal_rule: { icon: "lock", color: "orange", path: () => "objets" },
    refusal_override: { icon: "lock", color: "orange" },
  },
};
