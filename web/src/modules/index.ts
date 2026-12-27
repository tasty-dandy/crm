import type { ScreenModule } from "../core/module.ts";
import { accounts } from "./accounts/index.tsx";
import { contacts } from "./contacts/index.tsx";
import { schemas } from "./schemas/index.tsx";

/** The blocks of the CRM, in the order of the menu. */
export const modules: ScreenModule[] = [accounts, contacts, schemas];
