import { MODULE } from "../widgets/roundTrip.ts";

export const SERVICES_PATH = "objets/services";
export const servicePath = (id: string) => `${SERVICES_PATH}/${id}`;
export const newServicePath = (module: string) =>
  `${SERVICES_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`;

/** Leads to the table that a service fills in. */
export const FILLS_PATH = "objets/remplissages";
export const fillPath = (id: string) => `${FILLS_PATH}/${id}`;

/** What other programs can be asked, in « Modules » too. */
export const CONTRACTS_PATH = "objets/contrats-externes";
export const contractPath = (id: string) => `${CONTRACTS_PATH}/${id}`;
export const newContractPath = (module: string) =>
  `${CONTRACTS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`;
