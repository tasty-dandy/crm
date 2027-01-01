import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import type { Backup } from "../api/types/Backup.ts";
import type { BackupPreview } from "../api/types/BackupPreview.ts";
import type { Environments } from "../api/types/Environments.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../ui/controls.tsx";
import { list, moment, size } from "../ui/format.ts";
import { numberOf, versionName } from "./environments.ts";
import { useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";

/** On the page of the production: how it was each night, and before each update. */
export function Backups({ all }: { all: Environments }) {
  const texts = t.environments;
  const { tenant, api } = useTenant();
  const { update } = all;
  const backups = useQuery({
    // One more once an update is over.
    queryKey: [tenant.id, "backups", update?.started_at, update?.ended_at],
    queryFn: () => api<Backup[]>("GET", "/environments/backups"),
  });
  const [last] = all.versions;
  const wentBack = update?.restored_id && update.ended_at && !update.failure;
  return (
    <section className="card stack">
      <h2>{texts.backups}</h2>
      {backups.data ? (
        backups.data.length === 0 ? (
          <p className="muted">{texts.noBackup}</p>
        ) : (
          <>
            <p className="muted">{texts.backupsHelp}</p>
            <ul className="versions">
              {backups.data.map((backup) => (
                <li key={backup.id} className="row apart">
                  <span className="lines grow">
                    <strong>{moment(backup.made_at)}</strong>
                    <span className="muted">
                      {[reasonOf(backup), size(backup.bytes)].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                  <GoBack id={backup.id} label={texts.goBack} locked={Boolean(update?.step)} />
                </li>
              ))}
            </ul>
            {wentBack && last && last.number > numberOf(all.environments[0]) && (
              <p>{texts.stillThere(last.number)}</p>
            )}
            <p className="muted">{texts.backupsHold}</p>
          </>
        )
      ) : backups.error ? (
        <LoadFailure error={backups.error} retry={() => void backups.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function reasonOf({ nightly, before, before_backup }: Backup): string | null {
  const texts = t.environments;
  if (nightly) return texts.nightly;
  if (before) return texts.beforeVersion(before.number, versionName(before));
  return before_backup && texts.beforeReturn(moment(before_backup));
}

/** Tells what would be lost before doing anything. */
export function GoBack({ id, label, locked }: { id: string; label: string; locked?: boolean }) {
  const [asked, setAsked] = useState(false);
  return (
    <>
      <Button writes idle={locked} onClick={() => setAsked(true)}>
        {label}
      </Button>
      {asked && <Confirm id={id} onClose={() => setAsked(false)} />}
    </>
  );
}

function Confirm({ id, onClose }: { id: string; onClose: () => void }) {
  const texts = t.environments;
  const { tenant, api } = useTenant();
  const refresh = useRefreshAccess();
  const path = `/environments/backups/${id}`;
  const preview = useQuery({
    queryKey: [tenant.id, "backup", id],
    queryFn: () => api<BackupPreview>("GET", path),
    // What was entered a moment ago counts.
    gcTime: 0,
  });
  const goBack = useAction({
    mutationFn: () => api<Environments>("POST", path),
    onSettled: refresh,
    onDone: onClose,
  });
  const { data } = preview;
  return (
    <Dialog title={texts.goBackTitle} onClose={onClose}>
      {data ? (
        <>
          <p>
            <strong>{texts.backupOf(moment(data.made_at))}</strong>
          </p>
          <p>{texts.goBackHelp}</p>
          {data.lost.length > 0 ? (
            <p className="banner grave">
              <span>
                <strong>{texts.lost}</strong>
                <br />
                {texts.lostDetail(list(data.lost.map(countOf)), data.people)}
              </span>
            </p>
          ) : (
            <p>{texts.nothingToLose}</p>
          )}
          <ul className="steps">
            <li>
              {data.from && data.to && data.from.number !== data.to.number
                ? texts.settingsBack(data.from.number, data.to.number)
                : texts.settingsThen}
            </li>
            {texts.goBackSteps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ul>
        </>
      ) : preview.error ? (
        <LoadFailure error={preview.error} retry={() => void preview.refetch()} />
      ) : (
        <Loading />
      )}
      <ErrorNote error={goBack.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary writes idle={!data} busy={goBack.isPending} onClick={() => goBack.mutate()}>
          {texts.goBack}
        </Button>
      </div>
    </Dialog>
  );
}

function countOf({ object_type, count }: BackupPreview["lost"][number]): string {
  const { lostRecords, otherRecords } = t.environments;
  const known: Record<string, ((count: number) => string) | undefined> = lostRecords;
  return (known[object_type] ?? otherRecords)(count);
}
