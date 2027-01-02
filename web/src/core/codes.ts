/** The code asked besides the password. */
import { useState } from "react";
import { isRefused } from "../api/error.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { Profile } from "../api/types/Profile.ts";

export const MY_SIGN_IN_PAGE = "/ma-connexion";

/** How many backup codes are left, told after one was used. */
const LEFT = "crm.codes";

/** What the screens keep of a session that opens. */
export function opened(session: NewSession): Profile {
  const { user, tenants, creations, customers, administers_crm } = session;
  const { terms_to_accept, codes_left } = session;
  if (codes_left === null) sessionStorage.removeItem(LEFT);
  else sessionStorage.setItem(LEFT, String(codes_left));
  return { user, tenants, creations, customers, administers_crm, terms_to_accept };
}

export function codesLeft(): number | null {
  const left = sessionStorage.getItem(LEFT);
  return left === null ? null : Number(left);
}

export const forgetCodesLeft = () => sessionStorage.removeItem(LEFT);

/** Whether the server asked for the code. It stays asked after a wrong one. */
export function useCodeStep() {
  const [asked, setAsked] = useState(false);
  return {
    asked,
    onError: (error: Error) => {
      if (isRefused(error, "code_expected")) setAsked(true);
    },
    leave: () => setAsked(false),
  };
}
