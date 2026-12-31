/** What is shown instead of a page that could not be, because of a mistake of the program. */
import { useLocation, useRouteError } from "react-router";
import { t } from "../i18n/index.ts";
import { Button, usePageTitle } from "../ui/controls.tsx";
import { LetterTile } from "../ui/tiles.tsx";
import { Entrance } from "./Entrance.tsx";

/** In the place of the page: the menu is still there. */
export function Crash() {
  usePageTitle(t.core.crashed);
  return (
    <div className="card centered crash" role="alert">
      <LetterTile name="!" color="orange" size="large" />
      <h2>{t.core.crashed}</h2>
      <p>{t.core.crashedHelp}</p>
      <Reload />
      <Details />
    </div>
  );
}

/** When there is not even a menu any more. */
export function WholeCrash() {
  usePageTitle(t.core.crashed);
  return (
    <Entrance title={t.core.crashed} intro={t.core.tagline}>
      <div className="stack crash" role="alert">
        <p>{t.core.crashedHelp}</p>
        <Reload />
        <Details />
      </div>
    </Entrance>
  );
}

const Reload = () => (
  <Button primary onClick={() => window.location.reload()}>
    {t.core.reload}
  </Button>
);

/** For whoever reports it. */
function Details() {
  const error = useRouteError();
  const { pathname } = useLocation();
  const told = error instanceof Error ? (error.stack ?? String(error)) : String(error);
  return (
    <details>
      <summary>{t.core.crashDetails}</summary>
      <pre>
        {pathname}
        {"\n"}
        {told}
      </pre>
    </details>
  );
}
