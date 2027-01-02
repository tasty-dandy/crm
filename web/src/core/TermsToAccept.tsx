import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { isRefused } from "../api/error.ts";
import { perform } from "../api/perform.ts";
import { useToken } from "../api/session.ts";
import type { AcceptedTerms } from "../api/types/AcceptedTerms.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { TermsToAccept } from "../api/types/TermsToAccept.ts";
import { useAction } from "../api/useAction.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { ownName } from "../i18n/names.ts";
import { Button, Dialog, ErrorNote, usePageTitle } from "../ui/controls.tsx";
import { dayAndYearOf } from "../ui/format.ts";
import { browserCulture } from "./culture.ts";
import { Entrance } from "./Entrance.tsx";
import { LEGAL_PAGE, LegalLink } from "./legal.tsx";
import { GeneralLink } from "./moves.tsx";
import { profileQuery } from "./queries.ts";
import { SignOutButton } from "./SignOutButton.tsx";
import { WithCulture } from "./WithCulture.tsx";

/**
 * Around the pages of someone signed in: as long as they have terms of use to accept, they
 * accept them or sign out. The server refuses the rest. Whoever was already working keeps
 * the page underneath, with what they typed.
 */
export function WithTerms({ children }: { children: ReactNode }) {
  const token = useToken();
  const profile = useQuery({ ...profileQuery, enabled: token !== null });
  const due = token ? profile.data?.terms_to_accept : null;
  const [working, setWorking] = useState<string | null>(null);
  if (token !== working && (!token || (profile.data && !due))) setWorking(token);
  // The page tells by itself what keeps the profile from being read.
  if (!token || (!due && (profile.data || profile.error))) return children;
  if (!due || !profile.data) return null;
  const ask = <Ask due={due} administers={profile.data.administers_crm} />;
  const { title, intro } = textsOf(due);
  if (token !== working) {
    return (
      <WithCulture culture={browserCulture()}>
        <First title={title()} intro={intro()}>
          {ask}
        </First>
      </WithCulture>
    );
  }
  return (
    <>
      {children}
      {/* Browsers close a dialog at the second Escape, whatever it says. */}
      <div
        role="presentation"
        onKeyDown={(event) => event.key === "Escape" && event.preventDefault()}
      >
        <Dialog title={title()} onClose={() => {}}>
          <p>{intro()}</p>
          {ask}
        </Dialog>
      </div>
    </>
  );
}

/** Read once the texts of the language are there. */
const textsOf = ({ again, published_at }: TermsToAccept) => ({
  title: () => (again ? t.legal.changed : t.legal.first),
  intro: () => (again ? t.legal.changedIntro(dayAndYearOf(published_at)) : t.legal.firstIntro),
});

function First({ title, intro, children }: { title: string; intro: string; children: ReactNode }) {
  usePageTitle(title);
  return (
    <Entrance title={title} intro={intro}>
      {children}
    </Entrance>
  );
}

function Ask({ due, administers }: { due: TermsToAccept; administers: boolean }) {
  const queryClient = useQueryClient();
  const accept = useAction({
    mutationFn: (body: AcceptedTerms) =>
      perform<Profile>(due.accept, "POST", "/auth/legal/terms/acceptance", body),
    onSuccess: (profile) => {
      queryClient.setQueryData(profileQuery.queryKey, profile);
      // Whatever was refused meanwhile.
      void queryClient.invalidateQueries();
    },
    onError: (error) => {
      if (isRefused(error, "terms_outdated")) void queryClient.invalidateQueries(profileQuery);
    },
  });
  return (
    <div className="stack tight">
      <p>
        <LegalLink document="terms">{t.legal.read}</LegalLink>
      </p>
      <ErrorNote error={accept.error} />
      <div className="row">
        <Button
          primary
          busy={accept.isPending}
          onClick={() => accept.mutate({ version: due.number, language: languageOf(culture) })}
        >
          {ownName(due.accept.names)}
        </Button>
        <SignOutButton />
      </div>
      <p className="muted">{t.legal.nothingLost}</p>
      {administers && <GeneralLink page={LEGAL_PAGE}>{t.legal.correct}</GeneralLink>}
    </div>
  );
}
