import { expect, test } from "vitest";
import type { Culture } from "../api/types/Culture.ts";
import { bestCulture, cultureIn } from "./culture.ts";

test("the language read by the person is found among those open", () => {
  const open: Culture[] = ["fr-FR", "en-GB", "en-US"];
  expect(bestCulture(open, ["en-US", "fr-FR"])).toBe("en-US");
  expect(bestCulture(open, ["en-AU"])).toBe("en-GB");
  expect(bestCulture(open, ["pt-PT", "fr"])).toBe("fr-FR");
  expect(bestCulture(open, ["pt-PT"])).toBeNull();
});

test("a person keeps their choice as long as it is open", () => {
  const tenant = { culture: "fr-FR", cultures: ["fr-FR", "de-DE"], own_culture: null } as const;
  const cultures: Culture[] = [...tenant.cultures];
  expect(cultureIn({ ...tenant, cultures }, ["de-AT"])).toBe("de-DE");
  expect(cultureIn({ ...tenant, cultures }, ["it-IT"])).toBe("fr-FR");
  expect(cultureIn({ ...tenant, cultures, own_culture: "fr-FR" }, ["de-DE"])).toBe("fr-FR");
  // Closed since: the reference, whatever the browser says.
  expect(cultureIn({ ...tenant, cultures, own_culture: "es-ES" }, ["de-DE"])).toBe("fr-FR");
});
