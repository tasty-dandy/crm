import { useQueryClient } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { UnfinishedTenant as Unfinished } from "../api/types/UnfinishedTenant.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { colorOf, LetterTile } from "../ui/tiles.tsx";
import { profileQuery } from "./queries.ts";

/** A tenant that cannot be entered yet, among those that can. */
export function UnfinishedTenant({ tenant, canRetry }: { tenant: Unfinished; canRetry: boolean }) {
  if (tenant.failure) return <FailedTenant tenant={tenant} canRetry={canRetry} />;
  return (
    <output className="choice">
      <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
      <span className="lines grow">
        <strong>{tenant.name}</strong>
        <span className="muted">{t.core.beingCreated}</span>
      </span>
      <span className="spinner" aria-hidden="true" />
    </output>
  );
}

function FailedTenant({ tenant, canRetry }: { tenant: Unfinished; canRetry: boolean }) {
  const queryClient = useQueryClient();
  const path = `/auth/creations/${tenant.id}`;
  // Changed from elsewhere since, if it is refused.
  const refresh = () => queryClient.invalidateQueries({ queryKey: profileQuery.queryKey });
  const show = (profile: Profile) => queryClient.setQueryData(profileQuery.queryKey, profile);
  const retry = useAction({
    mutationFn: () => request<Profile>("POST", `${path}/retry`),
    onSuccess: show,
    onError: refresh,
  });
  const giveUp = useAction({
    mutationFn: () => request<Profile>("DELETE", path),
    onSuccess: show,
    onError: refresh,
  });
  return (
    <div className="card stack tight failed">
      <div className="row" role="alert">
        <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
        <span className="lines grow">
          <strong>{tenant.name}</strong>
          <span>{t.core.creationFailed}</span>
        </span>
      </div>
      <p>
        {tenant.failure === "unreachable" && `${t.core.serverSilent} `}
        {t.core.creationFailedHelp}
      </p>
      <ErrorNote error={retry.error ?? giveUp.error} />
      <div className="row">
        {canRetry && (
          <Button
            primary
            busy={retry.isPending}
            idle={giveUp.isPending}
            onClick={() => retry.mutate()}
          >
            {t.common.retry}
          </Button>
        )}
        <Button busy={giveUp.isPending} idle={retry.isPending} onClick={() => giveUp.mutate()}>
          {t.core.giveUp}
        </Button>
      </div>
    </div>
  );
}
