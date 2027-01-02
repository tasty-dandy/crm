/** Where two records are compared before they are merged. */

/** At the end of the address of a record. */
export const MERGE = "fusionner";
/** The other record, when it is already known. */
export const WITH = "avec";

export const mergeAddress = (record: string, other?: string) =>
  `${record}/${MERGE}${other ? `?${new URLSearchParams({ [WITH]: other })}` : ""}`;
