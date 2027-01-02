/** What is shown in the grid. All of it is in the address of the page. */
export type Place =
  | { kind: "table"; table: string }
  /** `field`: the key of a field of the CRM, or the id of an added one. */
  | { kind: "field"; table: string; field: string }
  /** `group`: the field that it is a part of. */
  | { kind: "newField"; table: string; group: string | null }
  | { kind: "value"; table: string; value: string }
  /** `parent`: the value that it is a part of. */
  | { kind: "newValue"; table: string; parent: string | null }
  /** `rule`: the id of one that refuses duplicates. */
  | { kind: "rule"; table: string; rule: string }
  | { kind: "newRule"; table: string }
  /** `refusal`: the id of a rule that refuses an action on the records of the object. */
  | { kind: "refusal"; refusal: string }
  | { kind: "newRefusal" }
  | { kind: "link"; link: string }
  /** `norm`: its key. It belongs to no table: any object can show it. */
  | { kind: "norm"; norm: string }
  | { kind: "newNorm" }
  /** A table to link to the object. */
  | { kind: "newTable" }
  /** What only some records of the object will have. */
  | { kind: "newSpecialization" }
  /** What only some rows of a table linked to it, or some of its links, will have. */
  | { kind: "newRowSpecialization"; table: string }
  /** A list of values that no field has yet. */
  | { kind: "newList" }
  /** Of an object that the tenant made: what comes with its module. */
  | { kind: "references" }
  | { kind: "reference"; reference: string }
  | { kind: "newReference" };

/** Address of an object, or of a part of it, inside the tenant. */
export function pathTo(object: string, place?: Place): string {
  const parts = place ? partsOf(place) : [];
  return ["objets", object, ...parts].map(encodeURIComponent).join("/");
}

/** Where a list of the CRM is shown, and one of its values that changed. */
export const addressesOfList = (object: string, table: string) => ({
  path: () => pathTo(object, { kind: "table", table }),
  at: ({ id }: { [column: string]: string }) =>
    pathTo(object, id ? { kind: "value", table, value: id } : { kind: "table", table }),
});

/** In the place of an object: no object has such a name. */
export const OWN_MODULES = "nos-modules";
export const NEW_MODULE = "nouveau-module";
/** What is archived, of the modules that the tenant made. */
export const ARCHIVES = "archives";

/** Address of a module that the tenant made. */
export const pathToModule = (key: string) => `objets/${OWN_MODULES}/${encodeURIComponent(key)}`;
/** After the address of a module, for an object to make in it. */
export const NEW_OBJECT = "nouvel-objet";
export const pathToNewObject = (module: string) => `${pathToModule(module)}/${NEW_OBJECT}`;
export const newModulePath = `objets/${NEW_MODULE}`;

function partsOf(place: Place): string[] {
  if (place.kind === "link") return ["liaisons", place.link];
  if (place.kind === "norm") return ["normes", place.norm];
  if (place.kind === "newNorm") return ["nouvelle-norme"];
  if (place.kind === "refusal") return ["refus", place.refusal];
  if (place.kind === "newRefusal") return ["nouveau-refus"];
  if (place.kind === "newTable") return ["nouvelle-table"];
  if (place.kind === "newSpecialization") return ["nouvelle-specialisation"];
  if (place.kind === "newList") return ["nouvelle-liste"];
  if (place.kind === "references") return ["donnees"];
  if (place.kind === "reference") return ["donnees", place.reference];
  if (place.kind === "newReference") return ["nouvelle-donnee"];
  const table = ["tables", place.table];
  switch (place.kind) {
    case "table":
      return table;
    case "field":
      return [...table, "champs", place.field];
    case "newField":
      return [...table, ...(place.group ? ["champs", place.group] : []), "nouveau-champ"];
    case "rule":
      return [...table, "regles", place.rule];
    case "newRule":
      return [...table, "nouvelle-regle"];
    case "newRowSpecialization":
      return [...table, "nouvelle-specialisation"];
    case "value":
      return [...table, "valeurs", place.value];
    case "newValue":
      return [...table, ...(place.parent ? ["valeurs", place.parent] : []), "nouvelle-valeur"];
  }
}

/** What follows the object in the address. `null` when it leads nowhere. */
export function placeOf(rest: string, main: string): Place | null {
  const parts = rest.split("/").filter(Boolean);
  if (parts.length === 0) return { kind: "table", table: main };
  const [what, key, ...after] = parts;
  if (what === "liaisons" && key && after.length === 0) return { kind: "link", link: key };
  if (what === "normes" && key && after.length === 0) return { kind: "norm", norm: key };
  if (what === "nouvelle-norme" && !key) return { kind: "newNorm" };
  if (what === "refus" && key && after.length === 0) return { kind: "refusal", refusal: key };
  if (what === "nouveau-refus" && !key) return { kind: "newRefusal" };
  if (what === "nouvelle-table" && !key) return { kind: "newTable" };
  if (what === "nouvelle-specialisation" && !key) return { kind: "newSpecialization" };
  if (what === "nouvelle-liste" && !key) return { kind: "newList" };
  if (what === "nouvelle-donnee" && !key) return { kind: "newReference" };
  if (what === "donnees" && after.length === 0) {
    return key ? { kind: "reference", reference: key } : { kind: "references" };
  }
  if (what !== "tables" || !key) return null;
  const [next, id, last, ...more] = after;
  if (more.length > 0) return null;
  if (!next) return { kind: "table", table: key };
  if (next === "nouveau-champ" && !id) return { kind: "newField", table: key, group: null };
  if (next === "nouvelle-valeur" && !id) return { kind: "newValue", table: key, parent: null };
  if (next === "nouvelle-regle" && !id) return { kind: "newRule", table: key };
  if (next === "nouvelle-specialisation" && !id) return { kind: "newRowSpecialization", table: key };
  if (next === "regles" && id && !last) return { kind: "rule", table: key, rule: id };
  if (next === "champs" && id) {
    if (!last) return { kind: "field", table: key, field: id };
    if (last === "nouveau-champ") return { kind: "newField", table: key, group: id };
  }
  if (next === "valeurs" && id) {
    if (!last) return { kind: "value", table: key, value: id };
    if (last === "nouvelle-valeur") return { kind: "newValue", table: key, parent: id };
  }
  return null;
}
