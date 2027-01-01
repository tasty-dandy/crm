import { MODULE } from "../widgets/roundTrip.ts";

export const RELATIONS_PATH = "objets/liaisons";

/** What is open above the list: the id of a type, or `NEW`. */
export const OPEN = "type";
export const NEW = "nouveau";

/** The types of a module. */
export const itsTypesPath = (module: string, open?: string) =>
  `${RELATIONS_PATH}?${new URLSearchParams({ [MODULE]: module, ...(open && { [OPEN]: open }) })}`;
