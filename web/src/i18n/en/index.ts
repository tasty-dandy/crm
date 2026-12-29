import type { Texts } from "../index.ts";
import accounts from "./accounts.ts";
import common from "./common.ts";
import contacts from "./contacts.tsx";
import core from "./core.tsx";
import customers from "./customers.ts";
import environments from "./environments.ts";
import { failures, permissions, reasons } from "./errors.ts";
import journal from "./journal.ts";
import members from "./members.ts";
import objects from "./objects.ts";
import providers from "./providers.ts";
import records from "./records.ts";
import roles from "./roles.ts";
import schemas from "./schemas.ts";
import servers from "./servers.ts";

const texts: Texts = { accounts, common, contacts, core, customers, environments, failures, journal, members, objects, permissions, providers, reasons, records, roles, schemas, servers };
export default texts;
