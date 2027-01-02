import { useState } from "react";
import { useNavigate } from "react-router";
import type { ImportSummary } from "../../api/types/ImportSummary.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { LinkButton, LoadFailure, Loading, Opener, usePageTitle } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { importPath, NEW_IMPORT_PATH, runPath } from "./address.ts";
import { FilePicker } from "../../ui/FilePicker.tsx";
import "./imports.css";
import { isUnderway, useImports, useTrial } from "./queries.ts";
import { senderOf } from "./told.ts";

/** What was settled once, to be run again with each new file. */
export function ImportsPage() {
  const texts = t.imports;
  const { path } = useTenant();
  const imports = useImports();
  usePageTitle(texts.title);
  if (!imports.data) {
    if (!imports.error) return <Loading />;
    return <LoadFailure error={imports.error} retry={() => void imports.refetch()} />;
  }
  const { create, imports: all } = imports.data;
  const off = create.off && textOf(create.off as Reason);
  return (
    <div className="stack">
      <div className="row apart">
        <div className="page-title">
          <IconTile icon="rows" color="green" size="large" />
          <div>
            <h1>{texts.title}</h1>
            <p className="muted">{texts.intro}</p>
          </div>
        </div>
        {!off && (
          <LinkButton primary writes to={path(NEW_IMPORT_PATH)}>
            <Icon name="plus" /> {ownName(create.names)}
          </LinkButton>
        )}
      </div>
      {off && <p className="banner warm">{off}</p>}
      {all.length > 0 ? (
        <List imports={all} />
      ) : (
        !off && (
          <div className="card centered">
            <h2>{texts.none}</h2>
            <p className="muted">{texts.noneHelp}</p>
          </div>
        )
      )}
    </div>
  );
}

function List({ imports }: { imports: ImportSummary[] }) {
  const texts = t.imports;
  const { path } = useTenant();
  const [refused, setRefused] = useState<{ id: string; why: string } | null>(null);
  return (
    <div className="card table-card">
      <table aria-label={texts.title}>
        <thead>
          <tr>
            <th scope="col">{texts.import}</th>
            <th scope="col">{texts.fills}</th>
            <th scope="col">{texts.last}</th>
            <th scope="col">
              <span className="visually-hidden">{t.common.actions}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {imports.map((one) => (
            <tr key={one.id} className="opens">
              <th scope="row">
                <Opener to={path(importPath(one.id))}>
                  <strong>{one.name}</strong>
                </Opener>
                {one.trouble && <p className="error">{textOf(one.trouble as Reason)}</p>}
                {refused?.id === one.id && (
                  <p className="error" role="alert">
                    {refused.why}
                  </p>
                )}
              </th>
              <td data-label={texts.fills}>{one.plurals ? ownName(one.plurals) : one.object}</td>
              <td data-label={texts.last}>
                {one.last
                  ? isUnderway(one.last)
                    ? texts.underway
                    : texts.lastTime(moment(one.last.at), senderOf(one.last), one.last.total)
                  : texts.never}
              </td>
              <td className="actions">
                <Again
                  one={one}
                  onStart={() => setRefused(null)}
                  onRefused={(why) => setRefused({ id: one.id, why })}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Tries another file with what is settled. */
export function Again({
  one,
  primary = false,
  onStart,
  onRefused,
}: {
  one: Pick<ImportSummary, "key" | "name" | "actions">;
  primary?: boolean;
  onStart: () => void;
  onRefused: (why: string) => void;
}) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const send = useTrial();
  const trial = useAction({
    mutationFn: (file: File) => send(one, file),
    onDone: ({ id }) => void navigate(path(runPath(id))),
    onError: (error) => onRefused(messageOf(error)),
  });
  const action = one.actions.find(({ key }) => key === "run")!;
  return (
    <FilePicker
      busy={trial.isPending}
      primary={primary}
      off={action.off && textOf(action.off as Reason)}
      label={`${ownName(action.names)}${t.common.colon}${one.name}`}
      onPick={(file) => {
        onStart();
        trial.mutate(file);
      }}
      onRefused={onRefused}
    >
      {trial.isPending ? t.imports.reading : ownName(action.names)}
    </FilePicker>
  );
}
