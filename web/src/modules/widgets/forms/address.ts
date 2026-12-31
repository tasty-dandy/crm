import { MODULE } from "../roundTrip.ts";

export const FORMS_PATH = "objets/formes";
export const formPath = (id: string) => `${FORMS_PATH}/${id}`;
export const newFormPath = (module: string) =>
  `${FORMS_PATH}/nouvelle?${new URLSearchParams({ [MODULE]: module })}`;
