/** « Passer de 1.4.0 à 1.5.0 ? »: what the other version takes and gives otherwise, and who uses it. */
import { useContext } from "react";
import type { Action } from "../../../api/types/Action.ts";
import type { RustAction } from "../../../api/types/RustAction.ts";
import type { RustServiceView } from "../../../api/types/RustServiceView.ts";
import type { RustVersionInput } from "../../../api/types/RustVersionInput.ts";
import { Modules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { Button, Dialog, ErrorNote, LinkButton, Loading, Select } from "../../../ui/controls.tsx";
import { useServiceChange } from "../queries.ts";
import { rustAddress, useChanges } from "./queries.ts";
import { changeText } from "./values.ts";

export function VersionDialog({
  service,
  action,
  versions,
  version,
  onLook,
  onClose,
  onDone,
}: {
  service: RustServiceView;
  action: Action<RustAction>;
  /** The other ones, the newest first. */
  versions: string[];
  version: string;
  onLook: (version: string) => void;
  onClose: () => void;
  onDone: (version: string) => void;
}) {
  const texts = t.rust;
  const modules = useContext(Modules);
  const { path } = useTenant();
  const { definition } = service;
  const { data, error, isPlaceholderData } = useChanges(service.id, version);
  const change = useServiceChange<void>(
    ({ perform }) => {
      const input: RustVersionInput = { version, from: definition.digest };
      return perform(action, "PUT", rustAddress(service.id), input);
    },
    { onDone: () => onDone(version) },
  );
  const shown = error ? null : data;
  const used = (shown?.changes ?? []).flatMap(({ used_by }) => used_by);
  // The first thing to correct is one click away.
  const look = used[0] && modules.map(({ objects }) => objects?.[used[0]!.object]).find(Boolean);
  const to = used[0] && look?.path?.(used[0].id);
  const ready = shown && !isPlaceholderData && used.length === 0;
  return (
    <Dialog title={texts.changeTitle(definition.version, version)} onClose={onClose}>
      {versions.length > 1 && (
        <Select
          label={texts.version}
          value={version}
          onChange={(next) => {
            change.reset();
            onLook(next);
          }}
          options={versions.map((one) => ({ value: one, label: one }))}
        />
      )}
      <ErrorNote error={error} />
      {!shown && !error && <Loading />}
      {shown && (
        <section className={`stack tight${isPlaceholderData ? " stale" : ""}`} aria-label={texts.whatChanges}>
          <h3>{texts.whatChanges}</h3>
          {shown.changes.length === 0 ? (
            <p>{texts.nothingChanges}</p>
          ) : (
            <ul className="stack tight rust-changes">
              {shown.changes.map((one) => (
                <li key={`${one.side} ${one.key} ${one.what}`}>
                  <strong>{changeText(one)}</strong>
                  {one.used_by.length > 0 ? (
                    <div className="banner alert">
                      <div className="stack tight">
                        <span>{texts.stillUsed}</span>
                        <Uses uses={one.used_by} />
                      </div>
                    </div>
                  ) : one.completes.length > 0 ? (
                    <div className="banner warm">
                      <div className="stack tight">
                        <span>{texts.toComplete}</span>
                        <Uses uses={one.completes} />
                      </div>
                    </div>
                  ) : (
                    <p className="muted">{texts.safe}</p>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
      <p className="muted">{used.length > 0 ? texts.firstRemove : texts.copyFirst}</p>
      <ErrorNote error={change.error} />
      <div className="row">
        {used.length > 0 && to ? (
          <LinkButton to={path(to)}>{texts.open(named(used[0]!.labels))}</LinkButton>
        ) : (
          <Button primary writes idle={!ready} busy={change.isPending} onClick={() => ready && change.mutate()}>
            {ownName(action.names)}
          </Button>
        )}
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
