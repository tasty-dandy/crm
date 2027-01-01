import { MODULE } from "../widgets/roundTrip.ts";

export const TRANSACTIONS_PATH = "objets/transactions";
export const transactionPath = (id: string) => `${TRANSACTIONS_PATH}/${id}`;
export const newTransactionPath = (module: string) =>
  `${TRANSACTIONS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`;
