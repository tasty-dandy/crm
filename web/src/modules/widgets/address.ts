/** Address of the page that arranges a screen, inside the tenant, with a record to show there. */
export const arrangePath = (screen: string, record: string | null) =>
  ["personnaliser", screen, ...(record === null ? [] : [record])].map(encodeURIComponent).join("/");
