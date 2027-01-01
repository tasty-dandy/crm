/** Where a person says what applications may do for them. */
export const API_ACCESS_PAGE = "acces-api";

/** One of these permissions is enough. For display only: the server checks again. */
export const opensApiAccess = (can: (permission: string) => boolean) =>
  can("api.connect_agent") || can("api.create_key");
