import { MODULE } from "../widgets/roundTrip.ts";

export const PUBLIC_FORMS_PATH = "objets/formulaires";
export const publicFormPath = (id: string) => `${PUBLIC_FORMS_PATH}/${id}`;
export const newPublicFormPath = (module: string) =>
  `${PUBLIC_FORMS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`;
