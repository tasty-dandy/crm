import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import type { RetentionAction } from "../../api/types/RetentionAction.ts";
import type { WebhookMethodSource } from "../../api/types/WebhookMethodSource.ts";
import type { WebhookUnknownVersion } from "../../api/types/WebhookUnknownVersion.ts";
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
    if (field === "version_source") return t.webhooks.methodSources[value as WebhookMethodSource];
    if (field === "unknown_version") return t.webhooks.versions.policies[value as WebhookUnknownVersion];
    if (field === "retention_action") return t.webhooks.retention.actions[value as RetentionAction];
    if (field === "exposed") return (value as string[]).join(", ");
    if (field !== "personal") return undefined;
    const marks = Object.entries(value as Marks);
    return marks.map(([key, fields]) => [nameOf(key), ...(fields.length ? [`(${fields.join(", ")})`] : [])].join(" ")).join(", ");
  },
};
const version: ObjectLook = { icon: "globe", color: "orange", value: service.value! };
const contract: ObjectLook = { icon: "page", color: "orange", path: () => PAGE };
/** What belongs to the address of a service, here only. */
const receiver: ObjectLook = { icon: "key", color: "orange" };
const key: ObjectLook = { icon: "globe", color: "orange" };
const limit: ObjectLook = { icon: "globe", color: "orange", path: () => PAGE };
const incoming: ObjectLook = { icon: "globe", color: "orange" };

/** What sends data to the company. Its pages are among the settings. */
export const webhooks: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: { webhook_service: service, webhook_version: version, webhook_contract: contract, webhook_key: key, webhook_limit: limit, receiver, incoming },
};
