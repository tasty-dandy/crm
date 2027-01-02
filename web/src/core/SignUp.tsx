import { useQuery } from "@tanstack/react-query";
import { Link, Navigate } from "react-router";
import { useToken } from "../api/session.ts";
import { usePageTitle } from "../ui/controls.tsx";
import { AccountForm } from "./AccountForm.tsx";
import { Entrance } from "./Entrance.tsx";
import { setupQuery } from "./queries.ts";
import { t } from "../i18n/index.ts";

/** Anyone may create their account. */
export function SignUp() {
  const token = useToken();
  const setup = useQuery(setupQuery);
  usePageTitle(t.core.signUp);
  // The home page asks for what comes next, or for the very first account.
  if (token || setup.data?.needed) return <Navigate to="/" replace />;
  if (setup.isPending) return null;
  return (
    <Entrance title={t.core.signUp} intro={t.core.signUpIntro}>
      <div className="stack">
        <AccountForm
          path="/auth/sign-up"
          passwordLabel={t.core.password}
          action={t.core.signUpAction}
          asksTerms
        />
        <Link to="/">{t.core.alreadySignedUp}</Link>
      </div>
    </Entrance>
  );
}
