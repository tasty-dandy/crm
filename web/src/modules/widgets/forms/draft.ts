/** A form while someone writes it. */
import type { FormDetail } from "../../../api/types/FormDetail.ts";
import type { FormPlace } from "../../../api/types/FormPlace.ts";
import type { FormPlaceType } from "../../../api/types/FormPlaceType.ts";
import type { FormRight } from "../../../api/types/FormRight.ts";
import type { InformationKind } from "../../../api/types/InformationKind.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import type { WidgetPlug } from "../../../api/types/WidgetPlug.ts";
import { placeKeyFor } from "../../schemas/keys.ts";
import { keyOf } from "../../schemas/objects/naming.ts";

export const RIGHTS: FormRight[] = ["open", "create", "position"];
export const TYPES: FormPlaceType[] = ["text", "number", "date", "boolean"];
/** The same on the server. */
export const MAX_PLACES = 12;

/** What goes in each type of place. The same on the server. */
const TAKES: Record<FormPlaceType, InformationKind[]> = {
  text: ["text", "choice", "country", "list", "tree", "person"],
  number: ["number"],
  date: ["date"],
  boolean: ["boolean"],
};

export interface DraftPlace {
  /** Only here, to tell them apart. */
  id: number;
  /** Once it is saved: it never changes any more. */
  key: string | null;
  labels: Labels;
  type: FormPlaceType;
  required: boolean;
}

export interface FormSettings {
  labels: Labels;
  places: DraftPlace[];
  rights: FormRight[];
  /** Full names of the outside services that it may have called. */
  services: string[];
  /** The code itself. Its file has the key of the form, which may still change. */
  main: string;
  /** The files that it imports, by name. */
  others: Record<string, string>;
}

export const mainOf = (key: string) => `${key}.ts`;

export function settingsOf(form: FormDetail): FormSettings {
  const { key, labels, places, rights, services, files } = form;
  const { [mainOf(key)]: main = "", ...others } = files;
  const drafts = places.map((place, id) => ({ ...place, id }));
  return { labels, places: drafts, rights, services, main, others };
}

/** With their keys, that come from their names in English until they are saved. */
export function placesOf(places: DraftPlace[]): FormPlace[] {
  const taken = places.flatMap(({ key }) => (key === null ? [] : [key]));
  return places.map(({ key, labels, type, required }) => {
    if (key !== null) return { key, labels, type, required };
    const made = keyOf(labels, taken, placeKeyFor);
    if (made) taken.push(made);
    return { key: made, labels, type, required };
  });
}

export const filesOf = (key: string, { main, others }: Pick<FormSettings, "main" | "others">) => ({
  ...others,
  [mainOf(key)]: main,
});

/** What can be put in a place. */
export const choicesFor = ({ type }: Pick<FormPlace, "type">, information: WidgetInformation[]) =>
  information.filter(({ kind, archived }) => !archived && TAKES[type].includes(kind));

/** Something for each place: what was chosen if it still suits, or else what nothing else has. */
export function plugsFor(
  places: FormPlace[],
  information: WidgetInformation[],
  chosen: Record<string, string>,
): Record<string, WidgetPlug[]> {
  const used = new Set<string>();
  const plugs: Record<string, WidgetPlug[]> = {};
  for (const place of places) {
    const suited = choicesFor(place, information);
    const asked = chosen[place.key];
    if (asked === "" && !place.required) continue;
    const found =
      suited.find(({ key }) => key === asked) ??
      suited.find(({ key }) => !used.has(key)) ??
      suited[0];
    if (!found) continue;
    used.add(found.key);
    plugs[place.key] = [{ type: "information", key: found.key }];
  }
  return plugs;
}

/** A form that works, to start from. */
export const STARTER = `import { bar, widget } from "crm";

widget(({ rows }) => {
  for (const row of rows) {
    bar(row.label, row.value);
  }
});
`;

const CODE = /\.(ts|js|mjs)$/;
export const isCode = (name: string) => CODE.test(name);

/** The line and the file that a refusal is about. */
export const fileOf = (field: string | null) =>
  field?.startsWith("files.") ? field.slice("files.".length) : null;
