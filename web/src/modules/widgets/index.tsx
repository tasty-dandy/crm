import type { ScreenModule } from "../../core/module.ts";

/** What each company puts on its screens. */
export const widgets: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: {
    widget: { icon: "box", color: "purple" },
    screen_layout: { icon: "sliders", color: "purple" },
  },
};
