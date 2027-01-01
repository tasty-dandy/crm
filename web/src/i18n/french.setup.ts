/** Unit tests are in French, unless they load something else. */
import { vi } from "vitest";
import { load } from "./index.ts";

// They are about words: the spaces of French have their own test.
vi.mock("./french.ts", () => ({ allBound: <Texts>(texts: Texts) => texts }));

await load("fr-FR");
