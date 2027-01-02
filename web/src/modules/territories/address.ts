export const TERRITORY_PATH = "territoire";
/** A file that waits to be saved. */
export const draftPath = (id: string) => `${TERRITORY_PATH}/fichiers/${id}`;
export const zoneSetPath = (id: string) => `${TERRITORY_PATH}/referentiels/${id}`;
