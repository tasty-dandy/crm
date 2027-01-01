export const IMPORTS_PATH = "imports";
export const NEW_IMPORT_PATH = `${IMPORTS_PATH}/nouveau`;
export const importPath = (id: string) => `${IMPORTS_PATH}/${id}`;
export const settingsPath = (id: string) => `${importPath(id)}/reglage`;
/** A file that was sent: its trial, then what it did. */
export const runPath = (id: string) => `${IMPORTS_PATH}/fichiers/${id}`;
