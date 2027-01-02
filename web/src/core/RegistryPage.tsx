import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { request } from "../api/client.ts";
import type { AllowedRegistry } from "../api/types/AllowedRegistry.ts";
import type { RegistryContent } from "../api/types/RegistryContent.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LOCK_NOTE,
  usePageTitle,
} from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { accessOf, Changes, Silent } from "./Registries.tsx";
import { REGISTRIES_PAGE, registriesQuery, registryQuery } from "./registries.ts";

/** A registry, and the services that come from it. */
export function RegistryPage() {
  const content = useQuery(registryQuery(useParams()["id"]!));
  usePageTitle(content.data?.registry.name ?? t.registries.title);
  return (
    <div className="stack">
      <BackLink to={REGISTRIES_PAGE}>{t.registries.title}</BackLink>
      {content.data ? (
        <Content content={content.data} />
      ) : content.error ? (
        <LoadFailure error={content.error} retry={() => void content.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Content({ content: { registry, uses, silent, changes } }: { content: RegistryContent }) {
  const [removing, setRemoving] = useState(false);
  const used = uses.length > 0;
  return (
    <>
      <div className="row apart">
        <div className="page-title">
          <h1>{registry.name}</h1>
        </div>
        <div className="row">
          <LinkButton to={`${REGISTRIES_PAGE}/${registry.id}/modifier`}>{t.common.edit}</LinkButton>
          <Button locked={used} onClick={() => setRemoving(true)}>
            {t.registries.remove}
          </Button>
        </div>
      </div>
      {used && (
        <p id={LOCK_NOTE} className="muted">
          {t.registries.inUse}
        </p>
      )}
      <Silent count={silent} />
      <section className="card stack">
        <dl className="details">
          <div>
            <dt>{t.registries.address}</dt>
            <dd>{registry.address}</dd>
          </div>
          <div>
            <dt>{t.registries.access}</dt>
            <dd>
              {accessOf(registry)}
              {registry.key_at && ` · ${registry.username} · ${moment(registry.key_at)}`}
            </dd>
          </div>
        </dl>
      </section>
      <section className="card stack">
        <h2>{t.registries.services(uses.length)}</h2>
        {used && (
          <ul className="databases">
            {uses.map((use, index) => (
              <li key={index} className="lines">
                <strong>{named(use.service)}</strong>
                <span className="muted">
                  {use.tenant} · {named(use.module)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
      <Changes changes={changes} />
      {removing && <Remove registry={registry} onClose={() => setRemoving(false)} />}
    </>
  );
}

function Remove({ registry, onClose }: { registry: AllowedRegistry; onClose: () => void }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const remove = useAction({
    mutationFn: () => request("DELETE", `/auth/registries/${registry.id}`),
    onSuccess: () => queryClient.invalidateQueries({ ...registriesQuery, exact: true }),
    onDone: () => void navigate(REGISTRIES_PAGE, { replace: true }),
  });
  return (
    <Dialog title={t.registries.removing(registry.name)} onClose={onClose}>
      <p>{t.registries.removingHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary danger busy={remove.isPending} onClick={() => remove.mutate()}>
          {t.registries.removeThis}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
