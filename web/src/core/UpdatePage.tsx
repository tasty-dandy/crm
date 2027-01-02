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
import { problemOf, textOf } from "../i18n/messages.ts";
import { named } from "../i18n/names.ts";
import type { Reason } from "../i18n/words.ts";
import { MergeLink } from "../modules/records/merging/MergeLink.tsx";
import { heldText } from "../modules/schemas/held.ts";
import { KeyMissing, ServiceAcceptance } from "../modules/services/ServiceAcceptance.tsx";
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
import { CodeAcceptance } from "./CodeAcceptance.tsx";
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
import { Sooner } from "./Sooner.tsx";
import { TouchedCard } from "./Touched.tsx";
import { BrokenViews } from "./ViewReaders.tsx";
import { useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";
import { WidgetDeliveries } from "./WidgetDeliveries.tsx";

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
  /** Fingerprints of the code that someone accepted, by setting. */
  const [agreed, setAgreed] = useState<Record<string, string>>({});
  const [chosen, setChosen] = useState<Record<string, SettingChoice>>({});
  /** Of the outside services, for this production only: they are never shown again. */
  const [typedKeys, setTypedKeys] = useState<Record<string, string>>({});
  const start = useAction({
    mutationFn: (body: SettingsUpdateInput) => api<Environments>("POST", address, body),
    // Refused if something changed: what is shown is read again.
    onSettled: refresh,
    onDone: () => void navigate(path(ENVIRONMENTS_PAGE), { replace: true }),
  });
  /** With what the production changed by itself since. */
  const refused = (preview.data?.refused ?? null) as Reason | null;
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
  const code = preview.data?.code ?? [];
  const accepted: Record<string, string> = {};
  for (const { id, fingerprint } of code) {
    // Another code came in since: it is not the one that was read.
    if (agreed[id] === fingerprint) accepted[id] = fingerprint;
  }
  const missingKeys = preview.data?.keys ?? [];
  const keys: Record<string, string> = {};
  for (const { id } of missingKeys) {
    const typed = typedKeys[id]?.trim();
    if (typed) keys[id] = typed;
  }
  const keyFor = (id: string) => ({
    value: typedKeys[id] ?? "",
    onChange: (value: string) => setTypedKeys({ ...typedKeys, [id]: value }),
    error: problemOf(start.error, `keys.${id}`),
  });
  const accept = (id: string, fingerprint: string) => (accepts: boolean) => {
    const { [id]: _, ...rest } = agreed;
    setAgreed({ ...rest, ...(accepts && { [id]: fingerprint }) });
  };
  const toAccept = Object.keys(accepted).length < code.length;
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
          {refused && (
            <p role="alert" className="banner alert">
              <span>
                <strong>{texts.notPut}</strong> {textOf(refused) ?? t.failures.invalid}
              </span>
            </p>
          )}
          <section className="card stack">
            <h2>{texts.whatChanges}</h2>
            <SettingChanges
              changes={changes}
              below={({ used, several, duplicates, adjusted, back, replaces }) => (
                <>
                  {replaces && <p className="muted">{t.relations.replaces}</p>}
                  {several !== null && (
                    <p className="error">{textOf({ reason: "several_values", count: several })}</p>
                  )}
                  {duplicates && (
                    <div className="stack tight">
                      <p className="error">{t.duplicates.some(duplicates.count)}</p>
                      <ul>
                        {duplicates.groups.map(({ records, hidden }) => (
                          <li key={records.map(({ id }) => id).join(" ")}>
                            {[
                              ...records.map(({ name }) => name),
                              ...(hidden > 0 ? [t.duplicates.hidden(hidden)] : []),
                            ].join(", ")}{" "}
                            <MergeLink records={records} />
                          </li>
                        ))}
                      </ul>
                      <p className="muted">{t.duplicates.correctThere}</p>
                    </div>
                  )}
                  {adjusted && adjusted.several > 0 && (
                    <p className="banner warm">{texts.severalTicked(adjusted.several)}</p>
                  )}
                  {adjusted && adjusted.none > 0 && (
                    <p className="banner info">{texts.noneTicked(adjusted.none)}</p>
                  )}
                  {adjusted && adjusted.numbered > 0 && (
                    <p className="banner info">{texts.numbered(adjusted.numbered)}</p>
                  )}
                  {back.length > 0 && (
                    <p className="banner info">
                      <span>{t.removal.comesBack(heldText(back))}</span>
                    </p>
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
          <WidgetDeliveries deliveries={preview.data.widgets} />
          <BrokenViews views={preview.data.views} />
          <Sooner sooner={preview.data.sooner} />
          <TouchedCard messages={preview.data.messages} />
          {code.map((one) =>
            one.sends ? (
              <ServiceAcceptance
                key={`${one.id} ${one.fingerprint}`}
                code={one}
                sends={one.sends}
                accepted={one.id in accepted}
                onAccept={accept(one.id, one.fingerprint)}
                typedKey={missingKeys.some(({ id }) => id === one.id) ? keyFor(one.id) : null}
              />
            ) : (
              <CodeAcceptance
                key={`${one.id} ${one.fingerprint}`}
                code={one}
                accepted={one.id in accepted}
                onAccept={accept(one.id, one.fingerprint)}
              />
            ),
          )}
          {missingKeys
            .filter(({ id }) => !code.some((one) => one.id === id))
            .map(({ id, labels, site }) => (
              <KeyMissing key={id} name={named(labels)} site={site} {...keyFor(id)} />
            ))}
          <section className="card stack">
            <h2>{texts.whatHappens}</h2>
            <ol className="steps">
              {texts.steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
            {toAccept && (
              <p className="muted">
                {code.some((one) => one.sends) ? t.services.toAccept : t.forms.toAccept}
              </p>
            )}
            <ErrorNote error={start.error} />
            <div className="row">
              <Button
                primary
                writes
                busy={start.isPending}
                idle={missing || toAccept || refused !== null}
                onClick={() =>
                  start.mutate({ version: preview.data.to.number, choices, accepted, keys })
                }
              >
                {preview.data.views.length > 0 ? t.readers.applyAnyway : texts.put}
              </Button>
              <LinkButton to={path(pageOf(copy))}>{t.common.cancel}</LinkButton>
            </div>
          </section>
        </>
      )}
    </>
  );
}

/**
 * Nothing is erased unless someone asks for it. What becomes of the records of a whole table is
 * always answered by someone.
 */
const choiceOf = (
  { id, held, can_keep }: UsedSetting,
  chosen: Record<string, SettingChoice>,
) => chosen[id] ?? (can_keep && held !== "records" ? "keep" : null);

function Choice({
  used: { count, held, can_keep, can_erase, archived, tables },
  value,
  onChange,
}: {
  used: UsedSetting;
  value: SettingChoice | null;
  onChange: (choice: SettingChoice) => void;
}) {
  const texts = t.environments;
  if (held === "records") {
    return (
      <Radios
        label={t.removal.contains(heldText(tables))}
        value={value}
        onChange={onChange}
        options={[
          {
            value: "keep",
            label: texts.archive,
            help: can_keep
              ? t.removal.archiveHelp
              : archived
                ? t.removal.alreadyArchived
                : texts.cannotKeep,
            disabled: !can_keep,
          },
          {
            value: "erase",
            label: texts.erase,
            help: can_erase ? t.removal.eraseHelp : t.removal.neverErased,
            disabled: !can_erase,
          },
        ]}
      />
    );
  }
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
