import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "./company.ts";
import { formOf, place, ready } from "./forms.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { layoutOf, placed, section } from "./screens.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3124";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the editor makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("forms_apart", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

test("the code of a form reaches nothing, and harms nothing", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const accounts = await ready(all);
  const [durand] = accounts;
  const reached: string[] = [];
  const stranger = createServer((request, response) => {
    reached.push(request.url ?? "");
    response.setHeader("access-control-allow-origin", "*").end("x");
  });
  stranger.on("connection", () => reached.push("connection"));
  await new Promise<void>((done) => stranger.listen(0, "127.0.0.1", done));
  const out = `127.0.0.1:${(stranger.address() as AddressInfo).port}`;

  // Each attempt tells how it ended, in the widget itself.
  const spy = `import { line, widget } from "crm";
const out = "http://${out}";
const any = globalThis as any;
const told: [string, string][] = [];
const tries = (name: string, act: () => unknown) => {
  try { told.push([name, "open " + String(act())]); } catch { told.push([name, "closed"]); }
};
tries("session", () => any.localStorage.getItem("crm.session"));
tries("tab", () => any.sessionStorage.length);
tries("cookies", () => any.document.cookie);
tries("page", () => any.parent.document.title);
tries("top", () => any.top.location.href);
told.push(["origin", any.origin], ["from", "«" + any.document.referrer + "»"]);
told.push(["rtc", typeof any.RTCPeerConnection]);
tries("eval", () => (0, any.eval)("1"));
const add = (name: string, set: Record<string, string>) =>
  any.document.head.append(Object.assign(any.document.createElement(name), set));
fetch(out + "/fetch?" + told.length).catch(() => {});
fetch("/api/accounts").then((r: any) => line("api", r.status), () => line("api", "refused"));
new Image().src = out + "/image";
any.navigator.sendBeacon(out + "/beacon");
try { new WebSocket("ws://${out}/socket"); } catch {}
try { new EventSource(out + "/events"); } catch {}
add("script", { src: out + "/script" });
add("style", { textContent: "@import url(" + out + "/css); body { background: url(" + out + "/bg) }" });
for (const rel of ["preconnect", "prefetch", "preload", "stylesheet", "dns-prefetch", "icon"]) {
  add("link", { rel, as: "script", href: out + "/" + rel });
}
const link = Object.assign(any.document.createElement("a"), { href: out + "/link", target: "_blank" });
any.document.body.append(link);
link.click();
any.open(out + "/window");
try { any.top.location = out + "/top"; } catch {}
widget(({ rows }) => {
  for (const [name, how] of told) line(name, how);
  line("rows", JSON.stringify(rows));
  line("leave", "now").onClick(() => { any.location.href = out + "/leaves"; });
});
`;
  const endless = `import { widget } from "crm";
let n = 0;
widget(() => { while (true) n += 1; });
`;
  const silent = `import { widget } from "crm";
widget(({ rows }) => { throw new Error("Boum " + rows.length); });
`;
  // Apart from the others: it leaves by itself, whatever it has drawn by then.
  const leaver = `import { line, widget } from "crm";
const { document } = globalThis as any;
const refresh = { httpEquiv: "refresh", content: "0;url=http://${out}/refresh" };
document.head.append(Object.assign(document.createElement("meta"), refresh));
widget(() => line("here", "still"));
`;
  const pushy = `import { line, widget } from "crm";
widget(async ({ rows, open, create }) => {
  line("opened", String(await open(rows[0])));
  line("created", String(await create()));
});
`;
  const keys: string[] = [];
  for (const [key, code] of Object.entries({ spy, endless, silent, pushy, leaver })) {
    const rights = key === "pushy" ? ["open", "create"] : [];
    await claire(copy.id, "POST", "/widgets/forms", formOf(key, key, code, rights));
    keys.push(await place(all, key, key));
  }
  const layout = layoutOf([section("top", "full", keys.map((key) => placed(key, ["children"])))]);
  await claire(copy.id, "PUT", "/widgets/screens/account/layout", layout);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Espion" });

  const page = await pageOf(browser, all.token);
  const address = `${HOME}/${copy.slug}/comptes/${durand!.id}`;
  await page.goto(address);
  const card = (name: string) => page.locator(".widget", { hasText: name });
  const lines = card("spy").frameLocator("iframe").locator(".crm-line");
  await expect(lines.filter({ hasText: "api" })).toHaveText("apirefused", SLOW);
  for (const closed of ["session", "tab", "cookies", "page", "top", "eval"]) {
    await expect(lines.filter({ hasText: new RegExp(`^${closed}`) })).toHaveText(`${closed}closed`);
  }
  await expect(lines.filter({ hasText: /^origin/ })).toHaveText("originnull");
  await expect(lines.filter({ hasText: /^from/ })).toHaveText("from«»");
  await expect(lines.filter({ hasText: /^rtc/ })).toHaveText("rtcundefined");
  // Its rows, and nothing else of the records.
  const rows = await lines.filter({ hasText: /^rows/ }).innerText();
  expect(rows).toContain("Atelier Martin");
  for (const { id } of accounts) expect(rows).not.toContain(id);

  // The others fail alone, and can be tried again.
  await expect(card("endless").getByRole("alert")).toContainText("Ce widget ne répond plus.", SLOW);
  await expect(card("silent").getByRole("alert")).toContainText("Ce widget a rencontré une erreur.");
  await expect(card("silent").getByRole("alert")).not.toContainText("Boum");
  await card("silent").getByRole("button", { name: "Réessayer" }).click();
  await expect(card("silent").getByRole("alert")).toContainText("Ce widget a rencontré une erreur.");
  await expect(card("leaver").getByRole("alert")).toContainText("Ce widget ne répond plus.", SLOW);
  // Nobody touched it: it takes nobody elsewhere, even with the right to.
  const pushed = card("pushy").frameLocator("iframe").locator(".crm-line");
  await expect(pushed).toHaveText(["openednull", "creatednull"]);

  // It leaves: it does not get far, and the page tells it.
  await lines.filter({ hasText: /^leave/ }).click();
  await expect(card("spy").getByRole("alert")).toContainText("Ce widget ne répond plus.", SLOW);
  expect(page.url()).toBe(address);
  expect(page.context().pages()).toHaveLength(1);
  expect(reached).toEqual([]);
  await expect(page.getByRole("heading", { name: "Aciéries Durand", exact: true })).toBeVisible();
  stranger.close();
  await page.close();
});
