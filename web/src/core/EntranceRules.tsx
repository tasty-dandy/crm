import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { EntranceInput } from "../api/types/EntranceInput.ts";
import type { EntranceRules as Rules } from "../api/types/EntranceRules.ts";
import type { ImposableProvider } from "../api/types/ImposableProvider.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, Checkbox, Dialog, ErrorNote, LoadFailure, Loading } from "../ui/controls.tsx";
import { MY_SIGN_IN_PAGE } from "./codes.ts";
import { GeneralLink } from "./moves.tsx";
import { accessQuery } from "./queries.ts";
import { useTenant } from "./tenant.ts";

const entranceKey = (tenant: string) => [tenant, "entrance"];

export function useEntranceRules() {
  const { tenant, api } = useTenant();
  const queryFn = () => api<Rules>("GET", "/entrance");
  return useQuery({ queryKey: entranceKey(tenant.id), queryFn, enabled: tenant.is_admin });
}

/** What the company asks to whoever enters. */
export function EntranceRules() {
  const texts = t.entrance;
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const rules = useEntranceRules();
  /** What is about to start: the code, or a provider. */
  const [starting, setStarting] = useState<"code" | ImposableProvider | null>(null);
  const save = useAction({
    mutationFn: (body: EntranceInput) => api<Rules>("PUT", "/entrance", body),
    onSuccess: (kept) => {
      queryClient.setQueryData(entranceKey(tenant.id), kept);
      // Whoever requires a code may have none yet.
      return queryClient.invalidateQueries({ queryKey: accessQuery(tenant.id).queryKey });
    },
    onDone: () => setStarting(null),
  });
  if (rules.error) {
    return <LoadFailure error={rules.error} retry={() => void rules.refetch()} />;
  }
  if (!rules.data) return <Loading />;
  const { requires_code, only_provider, providers } = rules.data;
  const change = (part: Partial<EntranceInput>) =>
    save.mutate({ requires_code, only_provider, ...part });
  const open = (what: "code" | ImposableProvider) => {
    save.reset();
    setStarting(what);
  };
  return (
    <section className="card stack tight" aria-labelledby="security">
      <h2 id="security">{texts.security}</h2>
      <Checkbox
        label={texts.requireCode}
        help={texts.requireCodeHelp(tenant.name)}
        checked={requires_code}
        disabled={save.isPending}
        onChange={(checked) => (checked ? open("code") : change({ requires_code: false }))}
      />
      {providers.map((provider) => (
        <Checkbox
          key={provider.id}
          label={texts.impose(provider.name)}
          help={texts.imposeHelp(tenant.name)}
          checked={only_provider === provider.id}
          disabled={save.isPending}
          onChange={(checked) => (checked ? open(provider) : change({ only_provider: null }))}
        />
      ))}
      {providers
        .filter(({ id }) => id === only_provider)
        .map(({ id, name }) => (
          <p key={id} className="banner info">
            {texts.rescue(name)}
          </p>
        ))}
      {!starting && <ErrorNote error={save.error} />}
      {starting === "code" && (
        <Starting
          title={texts.requireCode}
          warning={texts.withoutCode(rules.data.without_code, rules.data.members)}
          error={save.error}
          busy={save.isPending}
          onStart={() => change({ requires_code: true })}
          onClose={() => setStarting(null)}
        />
      )}
      {starting && starting !== "code" &&
        (starting.ready ? (
          <Starting
            title={texts.impose(starting.name)}
            warning={texts.neverUsed(starting.never_used, starting.name)}
            error={save.error}
            busy={save.isPending}
            onStart={() => change({ only_provider: starting.id })}
            onClose={() => setStarting(null)}
          />
        ) : (
          <Dialog title={texts.notYet} onClose={() => setStarting(null)}>
            <p>{texts.notYetHelp(starting.name)}</p>
            <div className="row">
              <Button onClick={() => setStarting(null)}>{t.common.close}</Button>
              <GeneralLink page={MY_SIGN_IN_PAGE}>{texts.mine}</GeneralLink>
            </div>
          </Dialog>
        ))}
    </section>
  );
}

function Starting({
  title,
  warning,
  error,
  busy,
  onStart,
  onClose,
}: {
  title: string;
  /** Who will feel it. Nothing if nobody does. */
  warning: string | null;
  error: Error | null;
  busy: boolean;
  onStart: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={title} onClose={onClose}>
      <p className={warning ? "banner warm" : undefined}>{warning ?? t.entrance.nobodyBlocked}</p>
      <ErrorNote error={error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary writes busy={busy} onClick={onStart}>
          {t.entrance.activate}
        </Button>
      </div>
    </Dialog>
  );
}
