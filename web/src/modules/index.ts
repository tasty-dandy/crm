import type { ScreenModule } from "../core/module.ts";
import { accounts } from "./accounts/index.tsx";
import { contacts } from "./contacts/index.tsx";
import { events } from "./events/index.tsx";
import { feed } from "./feed/index.tsx";
import { guards } from "./guards/index.tsx";
import { imports } from "./imports/index.tsx";
import { linked } from "./linked/index.tsx";
import { own } from "./own/index.tsx";
import { pages } from "./pages/index.tsx";
import { presets } from "./presets/index.tsx";
import { publicForms } from "./publicForms/index.tsx";
import { refusals } from "./refusals/index.tsx";
import { relations } from "./relations/index.tsx";
import { reports } from "./reports/index.tsx";
import { schemas } from "./schemas/index.tsx";
import { services } from "./services/index.tsx";
import { territories } from "./territories/index.tsx";
import { transactions } from "./transactions/index.tsx";
import { webhooks } from "./webhooks/index.tsx";
import { widgets } from "./widgets/index.tsx";
import { workflows } from "./workflows/index.tsx";

/** The blocks of the CRM, in the order of the menu. */
export const modules: ScreenModule[] = [accounts, contacts, own, linked, pages, refusals, relations, reports, imports, schemas, guards, presets, services, webhooks, transactions, widgets, workflows, events, publicForms, feed, territories];
