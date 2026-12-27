import { execFileSync, spawn } from "node:child_process";
import { DATABASE_URL, PROGRAM } from "./environment.ts";

/** An empty CRM of its own, for tests that change what all the others share. */
export async function startEmpty(
  name: string,
  address: string,
  settings: Record<string, string> = {},
): Promise<() => void> {
  const database = `crm_e2e_${name}`;
  for (const command of [
    `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`,
    `CREATE DATABASE ${database}`,
  ]) {
    execFileSync("psql", [process.env["DATABASE_URL"]!, "-q", "-c", command]);
  }
  const url = Object.assign(new URL(DATABASE_URL), { pathname: `/${database}` }).href;
  const server = spawn(PROGRAM, ["serve", "--listen", address], {
    env: { ...process.env, ...settings, DATABASE_URL: url, RUST_LOG: "info", NO_COLOR: "1" },
    stdio: ["ignore", "ignore", "pipe"],
  });
  await new Promise<void>((started, failed) => {
    let logs = "";
    server.stderr.on("data", (chunk) => {
      logs += chunk;
      if (logs.includes("server started")) started();
    });
    server.on("exit", () => failed(new Error(logs)));
  });
  return () => void server.kill();
}
