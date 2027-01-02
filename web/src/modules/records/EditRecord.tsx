import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import { isRefused } from "../../api/error.ts";
import type { Event } from "../../api/types/Event.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { Live } from "../schemas/formula/Live.tsx";
import { WithChanges } from "../schemas/Pending.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { withdrawnIn } from "../schemas/values.ts";
import { actionOf, useRecordActions } from "./actions.tsx";
import { authorOf, differences, same } from "./changes.ts";
import { draftOf, inputOf, isTouched, merge, type RecordDraft } from "./form.ts";
import { type AnyRecord, apiOf, labelOf, propertiesOf, type RecordKind, type Words, writeOf } from "./kind.ts";
import { RecordLockNote, usePause } from "./lock.tsx";
import { useRecord, useSave } from "./queries.ts";
import { Refusal, useFocusOnRefusal } from "./Refusal.tsx";
import { targetOf } from "./kind.ts";
import { OfRecord, useSpecializations } from "./specializations.tsx";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { list } from "../../ui/format.ts";

/** What the own fields of a record are drawn with. */
export interface FormTools<Key extends string, Detail> {
  /** The record as last read. */
  base: Detail;
  draft: RecordDraft<Key>;
  set: (key: Key, value: string) => void;
  /** A line of text, with its label and its error. */
  text: (key: Key, help?: string) => ReactNode;
  problem: (key: Key) => string | null;
}

interface Props<Key extends string, Detail> {
  kind: RecordKind<Key>;
  nameOf: (record: Detail) => string;
  own?: Words<Key>["own"];
  /** Names of its own fields whose value was withdrawn from its list since. */
  toChange?: (draft: RecordDraft<Key>) => string[];
  children: (tools: FormTools<Key, Detail>) => ReactNode;
}

/** The page where the fields of a record are changed. */
export function EditRecord<Key extends string, Detail extends AnyRecord>(
  props: Props<Key, Detail>,
) {
  const { kind, nameOf } = props;
  usePageTitle(kind.texts.edit);
  const { id } = useParams();
  const { path } = useTenant();
  const record = useRecord<Detail>(kind, id!);
  const schemas = useSchemas();
  const actions = useRecordActions(kind, id!);
  const error = record.error ?? schemas.error ?? actions.error;
  const ready =
    record.data && schemas.data && actions.data && record.isFetchedAfterMount
      ? { initial: record.data, schemas: schemas.data }
      : null;
  // Only asked when it opens: archived meanwhile, what was typed is still there.
  const [wasOpen, setOpen] = useState(false);
  if (ready && !wasOpen) {
    if (!actionOf(actions.data, "edit")) {
      return <Navigate to={path(`${kind.path}/${id}`)} replace />;
    }
    setOpen(true);
  }
  return (
    <div className="stack">
      <BackLink to={path(`${kind.path}/${id}`)}>
        {record.data ? nameOf(record.data) : t.records.record}
      </BackLink>
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{kind.texts.edit}</h1>
      </div>
      {/* Starts from what the server has now, not from what was read before. */}
      {ready ? (
        <WithChanges kind={kind} id={ready.initial.id}>
          <Form key={id} {...props} {...ready} />
        </WithChanges>
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => {
            void record.refetch();
            void schemas.refetch();
            void actions.refetch();
          }}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** The record saved by someone else during the edit, and who did it. */
interface Conflict<Detail> {
  latest: Detail;
  authors: string[];
}

function Form<Key extends string, Detail extends AnyRecord>({
  kind,
  own,
  toChange,
  children,
  initial,
  schemas,
}: Props<Key, Detail> & { initial: Detail; schemas: ExtendedSchema[] }) {
  const { tenant, api, path, can } = useTenant();
  const { id } = initial;
  const fields = propertiesOf(kind, schemas);

  // The record these changes are made on.
  const [base, setBase] = useState(initial);
  const [draft, setDraft] = useState(() => draftOf(kind, initial, fields, schemas));
  const [conflict, setConflict] = useState<Conflict<Detail> | null>(null);

  const baseDraft = draftOf(kind, base, fields, schemas);
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(!same(baseDraft, draft), form);
  const save = useSave(
    kind,
    id,
    () => unsaved.leave(path(`${kind.path}/${id}`)),
    unsaved.release,
  );
  // Reads what the other person saved.
  const compare = useAction({
    mutationFn: async (): Promise<Conflict<Detail>> => {
      const [latest, history] = await Promise.all([
        api<Detail>("GET", `${apiOf(kind)}/${id}`),
        api<Event[]>("GET", `${apiOf(kind)}/${id}/history`),
      ]);
      const since = Date.parse(base.updated_at);
      // Those that change its version.
      const kinds = ["updated", "archived", "restored"].map((what) => `${kind.one}.${what}`);
      const authors = history
        .filter((event) => Date.parse(event.occurred_at) > since && kinds.includes(event.kind))
        .map(authorOf);
      return { latest, authors: [...new Set(authors)] };
    },
    onSuccess: setConflict,
  });
  useFocusOnRefusal(save.error, form);
  const specialized = useSpecializations({
    target: targetOf(kind),
    schemas,
    record: { ...base, ...inputOf(kind, draft, fields, schemas) },
    drafts: draft.specializations,
    onChange: (specializations) => setDraft({ ...draft, specializations }),
    saved: base.specializations,
  });
  // Some can only change one of its specializations.
  const whole = can(writeOf(kind));
  const nothing = !whole && specialized.active.length === 0;
  const locked = usePause() || nothing;
  const busy = save.isPending || compare.isPending;
  const clash = isRefused(save.error, "record_changed");

  const left = [
    ...((whole && toChange?.(draft)) || []),
    ...(whole ? fields : [])
      .filter((field) => withdrawnIn(field, draft.extended[field.key], schemas).length > 0)
      .map(({ labels }) => named(labels)),
    ...specialized.active.flatMap(({ key, fields }) =>
      fields
        .filter((field) => withdrawnIn(field, draft.specializations[key]?.[field.key], schemas).length > 0)
        .map(({ labels }) => named(labels)),
    ),
  ];

  const set = (key: Key, value: string) => setDraft({ ...draft, [key]: value });
  const problem = (key: Key) => problemOf(save.error, key);
  const text = (key: Key, help?: string) => (
    <TextInput
      label={labelOf(kind, key, draft)}
      help={help}
      optional={!kind.required.includes(key)}
      required={kind.required.includes(key)}
      value={draft[key]}
      onChange={(value) => set(key, value)}
      error={problem(key)}
    />
  );

  return (
    <form
      ref={form}
      className="stack edit"
      onSubmit={(event) => {
        event.preventDefault();
        if (busy || locked || conflict) return;
        save.mutate(
          {
            version: base.version,
            input: () => specialized.sent(inputOf(kind, draft, fields, schemas)),
          },
          {
            onError: (error) => {
              if (isRefused(error, "record_changed")) compare.mutate();
            },
          },
        );
      }}
    >
      {locked && <RecordLockNote what={kind.texts.toEdit} />}
      {conflict && (
        <ConflictNote
          kind={kind}
          conflict={conflict}
          lines={differences(kind, base, conflict.latest, { schemas, fields, own }).map((line) => ({
            ...line,
            touched: isTouched(baseDraft, draft, line.key),
          }))}
          wasArchived={Boolean(base.archived_at)}
          onMerge={() => {
            const theirs = draftOf(kind, conflict.latest, fields, schemas);
            setDraft(merge(kind, baseDraft, draft, theirs));
            setBase(conflict.latest);
            setConflict(null);
            save.reset();
          }}
        />
      )}
      <section className="card stack">
        <h2>{t.records.information}</h2>
        <OfRecord kind={kind}>{children({ base, draft, set, text, problem })}</OfRecord>
      </section>
      {fields.some((field) => !field.archived_at) && (
        <section className="card stack">
          <h2>{t.records.propertiesOf(tenant.name)}</h2>
          <OfRecord kind={kind}>
            <Live target={targetOf(kind)} fields={fields} record={{ ...inputOf(kind, draft, fields, schemas), id }}>
              <ExtendedInput
                fields={fields}
                drafts={draft.extended}
                onChange={(extended) => setDraft({ ...draft, extended })}
                schemas={schemas}
                error={save.error}
                path="extended"
              />
            </Live>
          </OfRecord>
        </section>
      )}
      {specialized.parts.map(({ key, part }) => (
        <section key={key} className="card stack">
          {part(save.error)}
        </section>
      ))}
      <ErrorNote error={specialized.error} />
      {!clash && (
        <Refusal
          kind={kind}
          error={save.error}
          fields={fields}
          record={draft}
          specializations={specialized.all}
        />
      )}
      <ErrorNote error={compare.error} />
      {conflict && <p>{t.records.mergeFirst}</p>}
      {left.length > 0 && !locked && (
        <p className="banner plain">
          {t.records.mayStillSave(list(left.map(t.records.quoted)), left.length)}
        </p>
      )}
      <div className="row">
        <Button type="submit" primary locked={locked} idle={conflict !== null} busy={busy}>
          {t.records.saveRecord}
        </Button>
        <LinkButton to={path(`${kind.path}/${id}`)}>{t.common.cancel}</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}

function ConflictNote({
  kind,
  conflict: { latest, authors },
  lines,
  wasArchived,
  onMerge,
}: {
  kind: RecordKind<string>;
  conflict: Conflict<AnyRecord>;
  lines: { key: string; label: string; text: string; touched: boolean }[];
  wasArchived: boolean;
  onMerge: () => void;
}) {
  const title =
    authors.length === 0
      ? t.records.changedMeanwhile
      : t.records.changedBy(list(authors), authors.length > 1);
  return (
    // Brought into view: the button pressed is at the other end of the page.
    <div
      role="alert"
      className="banner alert"
      ref={(element) => element?.scrollIntoView({ block: "center" })}
    >
      <div>
        <strong>{title}</strong>
        <ul>
          {Boolean(latest.archived_at) !== wasArchived && (
            <li>{latest.archived_at ? kind.texts.nowArchived : kind.texts.nowRestored}</li>
          )}
          {lines.map((line) => (
            <li key={line.key}>
              {line.label}
              {t.common.colon}
              {line.text}
              {line.touched && ` ${t.records.changedByYouToo}`}
            </li>
          ))}
        </ul>
        <p>{t.records.nothingSaved}</p>
      </div>
      <Button onClick={onMerge}>
        {authors.length > 1 ? t.records.mergeSeveral : t.records.mergeOne}
      </Button>
    </div>
  );
}
