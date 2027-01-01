import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import type { WebhookMethodSource } from "../../api/types/WebhookMethodSource.ts";
import type { WebhookProof } from "../../api/types/WebhookProof.ts";
import { t } from "../../i18n/index.ts";
import { type Marks, nameOf } from "./structure.ts";
import { PAGE, servicePage } from "./queries.ts";

const service: ObjectLook = {
  icon: "globe",
  color: "orange",
  path: (id) => servicePage(id),
  value: (field, value) => {
    if (field === "proof") return t.webhooks.proofs[(value as WebhookProof).kind];
    if (field === "method_source") return t.webhooks.methodSources[value as WebhookMethodSource];
    if (field === "exposed") return (value as string[]).join(", ");
    if (field !== "personal") return undefined;
    const marks = Object.entries(value as Marks);
    return marks.map(([key, fields]) => [nameOf(key), ...(fields.length ? [`(${fields.join(", ")})`] : [])].join(" ")).join(", ");
  },
};
const contract: ObjectLook = { icon: "page", color: "orange", path: () => PAGE };
/** What belongs to the address of a service, here only. */
const receiver: ObjectLook = {
  icon: "key",
  color: "orange",
  value: (field, value) => (field === "secret_for" ? t.webhooks.proofs[value as WebhookProof["kind"]] : undefined),
};
const key: ObjectLook = { icon: "globe", color: "orange" };
const incoming: ObjectLook = { icon: "globe", color: "orange" };

/** What sends data to the company. Its pages are among the settings. */
export const webhooks: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: { webhook_service: service, webhook_contract: contract, webhook_key: key, receiver, incoming },
};
