import { fileURLToPath } from "node:url";

const source = process.env["DATABASE_URL"];
if (!source) throw new Error("DATABASE_URL doit être défini");

/** Next to the development database, and created again for each run. */
export const DATABASE_URL = Object.assign(new URL(source), { pathname: "/crm_e2e" }).href;
export const PUBLIC_URL = "http://127.0.0.1:3100";
export const PROGRAM = fileURLToPath(new URL("../../target/debug/crm", import.meta.url));
export const EMPTY = fileURLToPath(new URL("empty.sql", import.meta.url));
/** Where the addresses are looked for: nothing answers there, and no test asks the public service. */
export const NO_ADDRESSES = "http://127.0.0.1:9/";
