import { MODULE } from "../widgets/roundTrip.ts";

export const SERVICES_PATH = "objets/services";
export const servicePath = (id: string) => `${SERVICES_PATH}/${id}`;
export const newServicePath = (module: string) =>
  `${SERVICES_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`;

/** Leads to the table that a service fills in. */
export const FILLS_PATH = "objets/remplissages";
export const fillPath = (id: string) => `${FILLS_PATH}/${id}`;
