import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Navigate, useNavigate } from "react-router";
import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import type { SettingChoice } from "../api/types/SettingChoice.ts";
import type { SettingsUpdateInput } from "../api/types/SettingsUpdateInput.ts";
import type { SettingsUpdatePreview } from "../api/types/SettingsUpdatePreview.ts";
import type { UsedSetting } from "../api/types/UsedSetting.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Radios,
  usePageTitle,
} from "../ui/controls.tsx";
import { SettingChanges } from "./Batch.tsx";
import { WithOne } from "./EnvironmentPage.tsx";
import { Deliveries } from "./Deliveries.tsx";
import {
  environmentName,
  ENVIRONMENTS_PAGE,
  isAhead,
  pageOf,
  versionName,
} from "./environments.ts";
import { useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";

/** What the version of a copy would change in the production, before doing it. */
export function UpdatePage() {
  const { path, production } = useTenant();
  if (production) return <Navigate to={path(ENVIRONMENTS_PAGE)} replace />;
  return (
    <WithOne>
      {(copy, all) =>
        isAhead(copy, all) ? (
          <Update copy={copy} />
        ) : (
          <Navigate to={path(pageOf(copy))} replace />
        )
      }
    </WithOne>
  );
}

function Update({ copy }: { copy: Environment }) {
  const texts = t.environments;
  const { tenant, api, path } = useTenant();
  const navigate = useNavigate();
  const refresh = useRefreshAccess();
  const address = `/environments/${copy.id}/update`;
  const title = texts.putTitle(copy.version ? versionName(copy.version) : "");
  usePageTitle(title);
  const preview = useQuery({
    queryKey: [tenant.id, "settings-update", copy.id],
    queryFn: () => api<SettingsUpdatePreview>("GET", address),
  });
  const [chosen, setChosen] = useState<Record<string, SettingChoice>>({});
  const start = useAction({
    mutationFn: (body: SettingsUpdateInput) => api<Environments>("POST", address, body),
    // Refused if something changed: what is shown is read again.
    onSettled: refresh,
    onDone: () => void navigate(path(ENVIRONMENTS_PAGE), { replace: true }),
  });
  const changes = preview.data?.changes ?? [];
  const choices: Record<string, SettingChoice> = {};
  let missing = false;
  for (const { used, several } of changes) {
    // Someone corrects these records first.
    if (several !== null) missing = true;
    if (!used) continue;
    const choice = choiceOf(used, chosen);
    if (choice) choices[used.id] = choice;
    else missing = true;
  }
  return (
    <>
      <BackLink to={path(pageOf(copy))}>{environmentName(copy)}</BackLink>
      <div className="page-title">
        <h2>{title}</h2>
      </div>
      {!preview.data ? (
        preview.error ? (
          <LoadFailure error={preview.error} retry={() => void preview.refetch()} />
        ) : (
          <Loading />
        )
      ) : (
        <>
          <section className="card stack">
            <h2>{texts.whatChanges}</h2>
            <SettingChanges
              changes={changes}
              below={({ used, several }) => (
                <>
                  {several !== null && (
                    <p className="error">{textOf({ reason: "several_values", count: several })}</p>
                  )}
                  {used && (
                    <Choice
                      used={used}
                      value={choiceOf(used, chosen)}
                      onChange={(choice) => setChosen({ ...chosen, [used.id]: choice })}
                    />
                  )}
                </>
              )}
            />
            {Object.values(choices).includes("keep") && (
              <p className="muted">{texts.keptVersion}</p>
            )}
          </section>
          <Deliveries deliveries={preview.data.deliveries} copy={environmentName(copy)} />
          <section className="card stack">
            <h2>{texts.whatHappens}</h2>
            <ol className="steps">
              {texts.steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
            <ErrorNote error={start.error} />
            <div className="row">
              <Button
                primary
                writes
                busy={start.isPending}
                idle={missing}
                onClick={() => start.mutate({ version: preview.data.to.number, choices })}
              >
                {texts.put}
              </Button>
              <LinkButton to={path(pageOf(copy))}>{t.common.cancel}</LinkButton>
            </div>
          </section>
        </>
      )}
    </>
  );
}

/** Nothing is erased unless someone asks for it. */
const choiceOf = ({ id, can_keep }: UsedSetting, chosen: Record<string, SettingChoice>) =>
  chosen[id] ?? (can_keep ? "keep" : null);

function Choice({
  used: { count, held, can_keep },
  value,
  onChange,
}: {
  used: UsedSetting;
  value: SettingChoice | null;
  onChange: (choice: SettingChoice) => void;
}) {
  const texts = t.environments;
  const profile = held === "profile";
  return (
    <Radios
      label={profile ? texts.profileOf(count) : texts.usedBy(count)}
      value={value}
      onChange={onChange}
      options={[
        {
          value: "keep",
          label: profile ? texts.keepProfile : texts.archive,
          help: !can_keep ? texts.cannotKeep : profile ? texts.keepProfileHelp : texts.archiveHelp,
          disabled: !can_keep,
        },
        {
          value: "erase",
          label: profile ? texts.eraseProfile : texts.erase,
          help: profile
            ? texts.eraseProfileHelp(t.common.member)
            : held === "part"
              ? texts.erasePart(count)
              : texts.eraseValue(count),
        },
      ]}
    />
  );
}
