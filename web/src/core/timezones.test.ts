import { beforeAll, expect, test } from "vitest";
import { load } from "../i18n/index.ts";
import { cityOf, zoneOptions, zoneText } from "./timezones.ts";

beforeAll(() => load("fr-FR"));

const winter = new Date("2027-01-15T12:00:00Z");
const summer = new Date("2027-07-15T12:00:00Z");

test("a time zone is told by its city, with the offset of the moment", () => {
  expect(zoneText("Europe/Paris", winter)).toBe("Paris (UTC+1)");
  expect(zoneText("Europe/Paris", summer)).toBe("Paris (UTC+2)");
  expect(zoneText("Pacific/Marquesas", winter)).toBe("Marquesas (UTC−9:30)");
  expect(cityOf("America/Argentina/Buenos_Aires")).toBe("Buenos Aires");
  expect(zoneText("Mars/Olympus_Mons", winter)).toBe("Olympus Mons");
});

test("the present one is always among the choices, once, under its region", () => {
  const options = zoneOptions("Europe/Paris", winter);
  expect(options.filter(({ value }) => value === "Europe/Paris")).toEqual([
    { value: "Europe/Paris", label: "Paris (UTC+1)", group: "Europe" },
  ]);
  const unknown = zoneOptions("Mars/Olympus_Mons", winter);
  expect(unknown.find(({ value }) => value === "Mars/Olympus_Mons")?.group).toBe("Autres");
  const groups = options.map(({ group }) => group);
  expect(groups).toEqual(groups.toSorted((a, b) => a.localeCompare(b, "fr-FR")));
});
