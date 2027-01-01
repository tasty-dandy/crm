import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { type Marks, nameOf } from "./structure.ts";
import { PAGE, servicePage } from "./queries.ts";

const service: ObjectLook = {
  icon: "globe",
  color: "orange",
  path: (id) => servicePage(id),
  value: (field, value) => {
    if (field === "exposed") return (value as string[]).join(", ");
    if (field !== "personal") return undefined;
    const marks = Object.entries(value as Marks);
    return marks.map(([key, fields]) => [nameOf(key), ...(fields.length ? [`(${fields.join(", ")})`] : [])].join(" ")).join(", ");
  },
};
const contract: ObjectLook = { icon: "page", color: "orange", path: () => PAGE };

/** What sends data to the company. Its pages are among the settings. */
export const webhooks: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: { webhook_service: service, webhook_contract: contract },
};
