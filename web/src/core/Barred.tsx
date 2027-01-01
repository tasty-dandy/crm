/** A company that does not open with the way the person signed in. */
import { useQuery } from "@tanstack/react-query";
import { t } from "../i18n/index.ts";
import { usePageTitle } from "../ui/controls.tsx";
import { MY_SIGN_IN_PAGE } from "./codes.ts";
import { CreateCode } from "./CreateCode.tsx";
import { Entrance } from "./Entrance.tsx";
import { GeneralLink } from "./moves.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { signInPageQuery } from "./queries.ts";
import { SignOutButton } from "./SignOutButton.tsx";

const Elsewhere = () => (
  <div className="row apart">
    <GeneralLink page="/?choix">{t.core.seeMyTenants}</GeneralLink>
    <SignOutButton />
  </div>
);

/** It requires a code: the person creates theirs, then enters. */
export function CodeMissing({ name, onDone }: { name: string; onDone: () => void }) {
  usePageTitle(name);
  return (
    <Entrance title={name} intro={t.entrance.missingIntro}>
      <div className="stack tight">
        <p>{t.entrance.missing(name)}</p>
        <CreateCode onDone={onDone} />
        <Elsewhere />
      </div>
    </Entrance>
  );
}

/** It only opens with its provider. */
export function ProviderOnly({
  name,
  slug,
  provider,
}: {
  name: string;
  slug: string;
  provider: string;
}) {
  const texts = t.entrance;
  usePageTitle(name);
  const { data: page } = useQuery(signInPageQuery(slug));
  return (
    <Entrance title={name} intro={texts.onlyIntro(provider)}>
      <div className="stack tight">
        <p>{texts.only(name, provider)}</p>
        {page && <ProviderButtons page={page} verb={t.core.continueWith} />}
        {page?.production && (
          <p>
            <GeneralLink page={`/${page.production.slug}`}>
              {t.environments.signInThere(page.production.name)}
            </GeneralLink>
          </p>
        )}
        <p className="muted">
          {texts.rescue(provider)}{" "}
          <GeneralLink page={MY_SIGN_IN_PAGE}>{texts.mine}</GeneralLink>
        </p>
        <Elsewhere />
      </div>
    </Entrance>
  );
}
