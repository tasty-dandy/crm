/** Nobody is kept for ever: how long a contact without activity stays, and who goes soon. */
import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { Link } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ContactLeaving } from "../../api/types/ContactLeaving.ts";
import type { ContactRetention } from "../../api/types/ContactRetention.ts";
import type { RetentionAction } from "../../api/types/RetentionAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { ownName } from "../../i18n/names.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  SaveButton,
  Select,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { dayAndYearOf, list } from "../../ui/format.ts";
import { useRecordChange } from "../records/queries.ts";
import { CONTACTS, fullName } from "./kind.ts";

export const RETENTION_PAGE = "reglages/donnees-personnelles";
const ADDRESS = "/contacts/retention";
/** Of contacts shown at once. */
const PAGE = 50;
const YEARS = Array.from({ length: 10 }, (_, index) => index + 1);

/** Those of today, or those that another duration would add. */
function useLeaving(page: number, years?: number) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${page * PAGE}` });
  if (years) query.set("years", `${years}`);
  return useQuery({
    queryKey: [tenant.id, CONTACTS.name, "retention", `${query}`],
    queryFn: () => api<ContactRetention>("GET", `${ADDRESS}?${query}`),
    // Each page follows the one before, without a blank between them.
    placeholderData: (before) => before,
  });
}

const actionOf = (actions: Action<RetentionAction>[], key: RetentionAction) =>
  actions.find((action) => action.key === key);

export function RetentionPage() {
  usePageTitle(t.contacts.retention.title);
  const { tenant, production } = useTenant();
  // The frame of the settings says whom they are for. A copy has nobody to recognise.
  if (!tenant.is_admin) return null;
  return production ? <p className="banner info">{t.contacts.retention.copy}</p> : <Loaded />;
}

function Loaded() {
  const [page, setPage] = useState(0);
  const shown = useLeaving(page);
  if (shown.error) return <LoadFailure error={shown.error} retry={() => void shown.refetch()} />;
  if (!shown.data) return <Loading />;
  // The last ones may have been kept.
  if (page > 0 && shown.data.items.length === 0 && !shown.isFetching) setPage(page - 1);
  return (
    <>
      <Duration key={shown.data.years} {...shown.data} />
      <Soon {...shown.data} page={page} onPage={setPage} />
    </>
  );
}

function Duration({ years, actions }: ContactRetention) {
  const texts = t.contacts.retention;
  const { perform } = useTenant();
  const [wanted, setWanted] = useState(years);
  const [seeing, setSeeing] = useState(false);
  const changed = wanted !== years;
  const action = actionOf(actions, "change");
  // Someone who leaves did not read who goes with a shorter time: they cannot save it then.
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, wanted < years ? null : toSave);
  const save = useRecordChange(
    CONTACTS,
    () => perform<void>(action!, "PUT", ADDRESS, { years: wanted }),
    undefined,
    unsaved.release,
  );
  return (
    <form
      ref={toSave}
      className="card stack form"
      aria-labelledby="retention"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed && !save.isPending) save.mutate();
      }}
    >
      <h2 id="retention">{texts.without}</h2>
      <Select
        label={texts.after}
        help={texts.help}
        value={`${wanted}`}
        disabled={!action || save.isPending}
        onChange={(value) => {
          save.reset();
          setWanted(Number(value));
        }}
        options={YEARS.map((one) => ({ value: `${one}`, label: texts.years(one) }))}
      />
      <div>
        <strong>{texts.activity}</strong>
        <ul className="bullets">
          {texts.activities.map((one) => (
            <li key={one}>{one}</li>
          ))}
        </ul>
        <p className="muted">{texts.reading}</p>
      </div>
      {wanted < years ? (
        <Shorter
          years={wanted}
          busy={save.isPending}
          error={save.error}
          onSave={() => save.mutate()}
          onSee={() => setSeeing(true)}
          onCancel={() => {
            save.reset();
            setWanted(years);
          }}
        />
      ) : (
        <>
          <ErrorNote error={save.error} />
          <div className="row">
            <SaveButton changed={changed} busy={save.isPending} />
          </div>
        </>
      )}
      {seeing && <Added years={wanted} onClose={() => setSeeing(false)} />}
      {unsaved.dialog}
    </form>
  );
}

/** Who would go because of that is told before it is saved. */
function Shorter({
  years,
  busy,
  error,
  onSave,
  onSee,
  onCancel,
}: {
  years: number;
  busy: boolean;
  error: Error | null;
  onSave: () => void;
  onSee: () => void;
  onCancel: () => void;
}) {
  const texts = t.contacts.retention;
  const coming = useLeaving(0, years);
  const count = coming.isPlaceholderData ? undefined : coming.data?.total;
  return (
    <>
      {count !== undefined && count > 0 && (
        <output className="banner warm">
          <span>
            <strong>{texts.shorter(years, count)}</strong> {texts.shorterHelp(count)}
          </span>
        </output>
      )}
      <ErrorNote error={error ?? coming.error} />
      <div className="row">
        <Button onClick={onCancel}>{t.common.cancel}</Button>
        {count !== undefined && count > 0 && <Button onClick={onSee}>{texts.see(count)}</Button>}
        {/* Not before they can read who goes with it. */}
        <Button primary writes idle={count === undefined} busy={busy} onClick={onSave}>
          {texts.change(years)}
        </Button>
      </div>
    </>
  );
}

function Added({ years, onClose }: { years: number; onClose: () => void }) {
  const texts = t.contacts.retention;
  const [page, setPage] = useState(0);
  const shown = useLeaving(page, years);
  return (
    <Dialog title={texts.added(years)} onClose={onClose}>
      <ErrorNote error={shown.error} />
      {shown.data ? (
        <>
          <People {...shown.data} />
          <Pages total={shown.data.total} page={page} onPage={setPage} />
        </>
      ) : (
        !shown.error && <Loading />
      )}
      <div className="row">
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}

function Soon({
  total,
  items,
  actions,
  page,
  onPage,
}: ContactRetention & { page: number; onPage: (page: number) => void }) {
  const texts = t.contacts.retention;
  const { perform } = useTenant();
  const all = actionOf(actions, "keep_all");
  const keepAll = useRecordChange(CONTACTS, (action: Action<RetentionAction>) =>
    perform<void>(action, "POST", `${ADDRESS}/keep`),
  );
  return (
    <section className="card stack" aria-labelledby="leaving">
      <div className="row apart">
        <div className="lines">
          <h2 id="leaving">{texts.soon}</h2>
          <span className="muted">{total === 0 ? texts.nobody : texts.told(total)}</span>
        </div>
        {all && total > 0 && (
          <Button writes busy={keepAll.isPending} onClick={() => keepAll.mutate(all)}>
            {ownName(all.names)}
          </Button>
        )}
      </div>
      <ErrorNote error={keepAll.error} />
      <People items={items} />
      <Pages total={total} page={page} onPage={onPage} />
    </section>
  );
}

function People({ items }: { items: ContactLeaving[] }) {
  if (items.length === 0) return null;
  return (
    <ul className="stack tight">
      {items.map((one) => (
        <Person key={one.id} {...one} />
      ))}
    </ul>
  );
}

function Person({ id, accounts, last_at, due_at, actions, ...names }: ContactLeaving) {
  const texts = t.contacts.retention;
  const { path, perform } = useTenant();
  const keep = actionOf(actions, "keep");
  const keeping = useRecordChange(CONTACTS, (action: Action<RetentionAction>) =>
    perform<void>(action, "POST", `/contacts/${id}/keep`),
  );
  const name = fullName(names);
  const where = accounts.length > 0 ? `${list(accounts)}.` : texts.noAccount;
  return (
    <li className="stack tight">
      <div className="row apart">
        <span className="lines grow sentence">
          <Link to={path(`contacts/${id}`)}>
            <strong>{name}</strong>
          </Link>
          <span className="muted">
            {where} {texts.dates(dayAndYearOf(last_at), dayAndYearOf(due_at))}
          </span>
        </span>
        {keep && (
          <Button
            writes
            busy={keeping.isPending}
            aria-label={`${ownName(keep.names)}${t.common.colon}${name}`}
            onClick={() => keeping.mutate(keep)}
          >
            {ownName(keep.names)}
          </Button>
        )}
      </div>
      <ErrorNote error={keeping.error} />
    </li>
  );
}

function Pages({
  total,
  page,
  onPage,
}: {
  total: number;
  page: number;
  onPage: (page: number) => void;
}) {
  const pages = Math.ceil(total / PAGE);
  if (pages <= 1) return null;
  return (
    <div className="row">
      <Button idle={page === 0} onClick={() => onPage(page - 1)}>
        {t.records.previous}
      </Button>
      <span className="muted">{t.records.page(page + 1, pages)}</span>
      <Button idle={page + 1 >= pages} onClick={() => onPage(page + 1)}>
        {t.records.next}
      </Button>
    </div>
  );
}
