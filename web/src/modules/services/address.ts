import { MODULE } from "../widgets/roundTrip.ts";

export const SERVICES_PATH = "objets/services";
export const servicePath = (id: string) => `${SERVICES_PATH}/${id}`;
/** In the address of a new one: the contract that someone just added for it, by its full name. */
export const CONTRACT = "contrat";
export const newServicePath = (module: string, contract?: string) =>
  `${SERVICES_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module, ...(contract && { [CONTRACT]: contract }) })}`;

/** One that is written in Rust. */
export const RUST_PATH = "objets/services-rust";
export const rustPath = (id: string) => `${RUST_PATH}/${id}`;

/** Leads to the table that a service fills in. */
export const FILLS_PATH = "objets/remplissages";
export const fillPath = (id: string) => `${FILLS_PATH}/${id}`;

/** What other programs can be asked, in « Modules » too. */
export const CONTRACTS_PATH = "objets/contrats-externes";
export const contractPath = (id: string) => `${CONTRACTS_PATH}/${id}`;
/** In the address of a new contract: a service waits for it. */
export const FOR_SERVICE = "service";
export const newContractPath = (module: string, forService = false) =>
  `${CONTRACTS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module, ...(forService && { [FOR_SERVICE]: "nouveau" }) })}`;

/** What the contracts are for, common to the company. */
export const CATEGORIES_PATH = "objets/categories-de-services";
export const categoryPath = (id: string) => `${CATEGORIES_PATH}/${id}`;
/** Instead of the id of one. */
export const NEW_CATEGORY = "nouvelle";
export const newCategoryPath = categoryPath(NEW_CATEGORY);
