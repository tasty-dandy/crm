import { expect, test } from "vitest";
import type { Field } from "../../../api/types/Field.ts";
import type { StoredFile } from "../../../api/types/StoredFile.ts";
import { dayNear, fileSize } from "../../../ui/format.ts";
import { fileText } from "../values.ts";
import { badgeOf, idsOf, isThere, opensHere, refusedFile } from "./files.ts";

const file = (more: Partial<StoredFile> = {}) =>
  ({ id: "a", state: "here", name: "Contrat 2026.pdf", media_type: "application/pdf", image: false, ...more }) as StoredFile;

test("a file is told by its name, and what became of it", () => {
  expect(fileText(file())).toBe("Contrat 2026.pdf");
  expect(fileText(file({ state: "removed" }))).toBe("Contrat 2026.pdf");
  expect(fileText(file({ state: "erased" }))).toBe("Contrat 2026.pdf (effacé)");
  expect(fileText(file({ state: "erased", name: "" }))).toBe("Effacé");
  expect(fileText(file({ state: "not_copied", name: "" }))).toBe("Fichier non copié");
  expect(fileText(undefined)).toBe("…");
  expect(isThere(file({ state: "erased" }))).toBe(false);
});

test("only an image or a PDF opens in the page", () => {
  expect(opensHere(file())).toBe(true);
  expect(opensHere(file({ media_type: "image/png", image: true }))).toBe(true);
  expect(opensHere(file({ media_type: "application/msword" }))).toBe(false);
  expect(badgeOf({ name: "Annexe prix.xlsx" })).toBe("XLSX");
  expect(badgeOf({ name: "sans-fin" })).toBe("…");
});

test("a field has one file or several", () => {
  expect(idsOf(undefined)).toEqual([]);
  expect(idsOf("")).toEqual([]);
  expect(idsOf("a")).toEqual(["a"]);
  expect(idsOf(["a", "b"])).toEqual(["a", "b"]);
});

test("what cannot be accepted is told before it is sent", () => {
  const field = { accepts: "images", max_size: 10 } as Field;
  const why = (field: Field, size: number, type: string) => refusedFile(field, { size, type })?.reason;
  expect(why(field, 10_000_000, "image/png")).toBeUndefined();
  expect(why(field, 10_000_001, "image/png")).toEqual({ reason: "file_too_large", max: 10_000_000 });
  expect(why(field, 1, "application/pdf")).toEqual({ reason: "images_only" });
  // The browser does not know it: the server looks inside.
  expect(why(field, 1, "")).toBeUndefined();
  expect(why({ ...field, accepts: "documents" }, 1, "image/png")).toEqual({ reason: "documents_only" });
});

test("sizes and days are short", () => {
  expect(fileSize(1_240_000).replace(/\s/g, " ")).toBe("1,2 Mo");
  expect(fileSize(84_000).replace(/\s/g, " ")).toBe("84 ko");
  const now = new Date(2026, 0, 5, 9);
  expect(dayNear(new Date(2026, 0, 4, 23).toISOString(), now)).toBe("hier");
  expect(dayNear(new Date(2026, 0, 3, 9).toISOString(), now)).toBe("3 janvier");
});
