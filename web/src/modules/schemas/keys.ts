const plain = (label: string) =>
  label
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "")
    .toLowerCase()
    .replace(/œ/g, "oe")
    .replace(/æ/g, "ae")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 50)
    .replace(/_+$/, "");

function free(base: string, taken: string[]): string {
  let key = base;
  for (let n = 2; taken.includes(key); n++) key = `${base}_${n}`;
  return key;
}

/** Name of a property in the data, made from the one shown to people. */
export function keyFor(label: string, taken: string[]): string {
  const name = plain(label);
  return free(/^[a-z]/.test(name) ? name : `p_${name}`.replace(/_$/, ""), taken);
}

/** The same for a list. */
export const listKeyFor = (label: string, taken: string[]) => free(plain(label) || "list", taken);

/** The same for a norm. */
export const normKeyFor = (label: string, taken: string[]) => free(plain(label) || "norm", taken);

/** The same for a duplicate rule, among those of its table. */
export const ruleKeyFor = (label: string, taken: string[]) => free(plain(label) || "rule", taken);

/** The same for a module. Never made up to be free: the one shown is the one it gets. */
export function moduleKeyFor(label: string): string {
  const name = plain(label) || "module";
  return (/^[a-z]/.test(name) ? name : `m_${name}`).slice(0, 50).replace(/_+$/, "");
}

/**
 * The same for a category of services. Never made up to be free either: it is the same category in
 * every company.
 */
export function categoryKeyFor(label: string): string {
  const name = plain(label);
  return (name === "" || /^[a-z]/.test(name) ? name : `category_${name}`).slice(0, 50).replace(/_+$/, "");
}

/** The same for an object of a module, whose names on the server are longer. */
export const objectKeyFor = (label: string) => moduleKeyFor(label).slice(0, 40).replace(/_+$/, "");

/** The same for a place of a form of widget: the code reads it by that. */
export const placeKeyFor = (label: string, taken: string[]) => free(objectKeyFor(label), taken);

/** The same for a value of a list, that the records will have. */
export const valueKeyFor = (label: string, taken: string[]) => free(plain(label) || "value", taken);

/** Of an object that the tenant made, on the server: in its events and its permissions. */
export const ownObjectName = ({ module, key }: { module: string; key: string }) =>
  `m_${module}:${key}`;
/** The same from the name of its fields in the schemas, or of those of an object of the CRM. */
export const ownObjectOf = (target: string) => target.replace(".", ":");
/** Whether it is the name of the fields of an object, or of a table, that the tenant made. */
export const isOwnTarget = (target: string) => target.startsWith("m_");
/** Whether it is the name of the fields of an event that the tenant made. */
export const isEventTarget = (target: string) => isOwnTarget(target) && target.includes(".event:");
/** The same for its table. */
export const ownTableName = ({ module, key }: { module: string; key: string }) =>
  `m_${module}.${key}`;
