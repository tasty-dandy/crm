import { execFileSync, spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DATABASE_URL, EMPTY, NO_ADDRESSES, PROGRAM } from "./environment.ts";

/** An empty CRM of its own, for tests that change what all the others share. Gives what stops it. */
export async function startEmpty(
  name: string,
  address: string,
  settings: Record<string, string> = {},
): Promise<() => Promise<void>> {
  const database = `crm_e2e_${name}`;
  const create = ["-q", "-v", "ON_ERROR_STOP=1", "-v", `name=${database}`, "-f", EMPTY];
  execFileSync("psql", [process.env["DATABASE_URL"]!, ...create]);
  const url = Object.assign(new URL(DATABASE_URL), { pathname: `/${database}` }).href;
  const server = spawn(PROGRAM, ["serve", "--listen", address], {
    env: {
      ...process.env,
      CRM_FILES: join(tmpdir(), "crm-e2e-files"),
      CRM_ADDRESS_URL: NO_ADDRESSES,
      CRM_BACKUPS: join(tmpdir(), "crm-e2e-backups"),
      ...settings,
      DATABASE_URL: url,
      RUST_LOG: "info",
      NO_COLOR: "1",
    },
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
  const ended = new Promise<void>((end) => server.once("exit", () => end()));
  // Its address is free once it has ended.
  return () => {
    server.kill();
    return ended;
  };
}
