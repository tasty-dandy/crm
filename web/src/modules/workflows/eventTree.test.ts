import { expect, it } from "vitest";
import { type ArrivalChoice, arrivalsLike, arrivalTree, openAtFirst } from "./eventTree.ts";

const choice = (key: string, group: string, of?: string, name?: string): ArrivalChoice => ({
  key, label: of ? `${of} · ${name}` : key, group, of, name,
});
const roots = arrivalTree([
  choice("records", "Sur la fiche"),
  choice("ticket.created", "Sur la fiche", "Ticket", "Création"),
  choice("ticket.updated", "Sur la fiche", "Ticket", "Modification"),
  choice("event.part", "De l'entreprise", "Ventes", "Pièce reçue"),
]);

it("puts each event under its type of record, and under where it comes from", () => {
  expect(roots.map(({ label }) => label)).toEqual(["Sur la fiche", "De l'entreprise"]);
  expect(roots[0]!.inside.map(({ label }) => label)).toEqual(["records", "Ticket"]);
  const [created] = roots[0]!.inside[1]!.inside;
  expect(created!.label).toBe("Création");
  expect(created!.above).toEqual([roots[0]!.key, roots[0]!.inside[1]!.key]);
  expect(openAtFirst(roots)).toEqual([roots[0]!.key, roots[1]!.key, roots[0]!.inside[1]!.key]);
});

it("finds an event by its name or by what it is about", () => {
  const found = (search: string) => arrivalsLike(roots, search).map(({ key }) => key);
  expect(found("ticket")).toEqual(["ticket.created", "ticket.updated"]);
  expect(found("modif ticket")).toEqual(["ticket.updated"]);
  expect(found("piece")).toEqual(["event.part"]);
  expect(found("facture")).toEqual([]);
});
