/** A type of relation: what it relates, its two names, and what it asks of the records. */
import { type ReactNode, useState } from "react";
import type { RelationType } from "../../api/types/RelationType.ts";
import type { RelationTypeAction } from "../../api/types/RelationTypeAction.ts";
import type { RelationTypeDetail } from "../../api/types/RelationTypeDetail.ts";
import type { RelationTypeForm } from "../../api/types/RelationTypeForm.ts";
import type { RelationTypeInput } from "../../api/types/RelationTypeInput.ts";
import type { RelationTypeUpdate } from "../../api/types/RelationTypeUpdate.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import type { Property } from "../../property-grid/index.ts";
import { Button, Dialog, LoadFailure, Loading, SaveButton } from "../../ui/controls.tsx";
import { Deletion, errorsOf, Grid, LABELS, OtherError } from "../schemas/objects/Grid.tsx";
import { namesToSend } from "../schemas/objects/naming.ts";
import { groupOf, propertyOf } from "../schemas/objects/parameters.ts";
import { choicesIn, type Draft, draftOf, offeredIn, textsIn } from "./draft.ts";
import { TYPES, useObjects, useTypeChange, useTypeForm } from "./queries.ts";
import { useDeleting } from "../schemas/objects/scope.ts";

/** What the grid starts with when it is asked for from somewhere. */
interface From {
  module?: string;
  source?: string;
}

const textIn = (draft: Draft, key: string) => String(draft[key] ?? "") || undefined;

/** Above whatever asks for it: nothing that is being typed there is lost. */
export function NewType({
  from,
  onClose,
  onDone,
}: {
  from: From;
  onClose: () => void;
  onDone: (made: RelationType) => void;
}) {
  const { tenant, perform } = useTenant();
  const [draft, setDraft] = useState<Draft>({
    module: from.module ?? null,
    source: from.source ?? null,
    sources: "many",
    targets: "many",
  });
  const form = useTypeForm(null, {
    module: textIn(draft, "module"),
    source: textIn(draft, "source"),
    target: textIn(draft, "target"),
  } as From);
  const add = useTypeChange(
    async ({ action, draft }: { action: RelationTypeForm["action"]; draft: Draft }) => {
      const input = {
        ...choicesIn(draft),
        module: String(draft.module ?? ""),
        // The one in English makes its key, and the company may not use this language.
        labels: namesToSend(tenant, textsIn(draft, "labels"), LABELS),
        inverse: textsIn(draft, "inverse"),
      } satisfies RelationTypeInput;
      return perform<RelationType>(action, "POST", TYPES, input);
    },
    onDone,
  );
  return (
    <Dialog title={t.relations.newType} onClose={onClose}>
      <Form
        subject="new relation type"
        making
        // Known from where it was asked for.
        without={from.module ? "module" : undefined}
        form={form}
        draft={draft}
        error={add.error}
        onChange={setDraft}
        onSubmit={(action, draft) => !add.isPending && add.mutate({ action, draft })}
        footer={
          <>
            <Button type="submit" primary busy={add.isPending}>
              {t.common.add}
            </Button>
            <Button onClick={onClose}>{t.common.cancel}</Button>
          </>
        }
      />
    </Dialog>
  );
}

export function EditType({ type, onClose }: { type: RelationTypeDetail; onClose: () => void }) {
  const { perform } = useTenant();
  const [draft, setDraft] = useState<Draft>(() => draftOf(type));
  const [typed, setTyped] = useState(false);
  const [deleting, setDeleting] = useDeleting();
  const form = useTypeForm(type.id, {
    source: textIn(draft, "source"),
    target: textIn(draft, "target"),
  } as From);
  const url = `${TYPES}/${type.id}`;
  const save = useTypeChange(
    async ({ action, draft }: { action: RelationTypeForm["action"]; draft: Draft }) => {
      const input: RelationTypeUpdate = {
        ...choicesIn(draft),
        labels: textsIn(draft, "labels"),
        inverse: textsIn(draft, "inverse"),
      };
      await perform(action, "PUT", url, input);
    },
    onClose,
  );
  const actionOf = (key: RelationTypeAction) => type.actions.find((one) => one.key === key);
  const [archive, restore, remove] = [actionOf("archive"), actionOf("restore"), actionOf("delete")];
  const move = useTypeChange(async () => {
    if (archive) await perform(archive, "POST", `${url}/archive`);
    else if (restore) await perform(restore, "POST", `${url}/restore`);
  }, onClose);
  const erase = useTypeChange(async () => {
    if (remove) await perform(remove, "DELETE", url);
  }, onClose);
  const archived = type.archived_at !== null;
  const texts = t.relations;
  const name = named(type.labels);
  return (
    <>
      <Dialog title={name} onClose={onClose}>
        <Form
          subject={type.id}
          form={form}
          draft={draft}
          readOnly={archived}
          about={
            archived
              ? texts.archivedType
              : type.used
                ? type.count > 0
                  ? texts.usedHelp(texts.used(type.count))
                  : texts.usedBeforeHelp
                : texts.neverUsed
          }
          error={save.error ?? move.error}
          onChange={(next) => {
            setDraft(next);
            setTyped(true);
          }}
          onSubmit={(action, draft) => !save.isPending && save.mutate({ action, draft })}
          footer={
            <>
              {!archived && <SaveButton changed={typed} busy={save.isPending} locked={false} />}
              {(archive ?? restore) && (
                <Button
                  locked={(archive ?? restore)!.off !== null}
                  busy={move.isPending}
                  onClick={() => move.mutate()}
                >
                  {ownName((archive ?? restore)!.names)}
                </Button>
              )}
              {/* One that is used is archived instead. */}
              {remove && !type.used && (
                <Button danger locked={remove.off !== null} onClick={() => setDeleting(true)}>
                  {ownName(remove.names)}
                </Button>
              )}
              <Button onClick={onClose}>{t.common.cancel}</Button>
            </>
          }
        />
      </Dialog>
      {deleting && remove && !type.used && (
        <Deletion
          name={name}
          what={texts.deleteType}
          off={remove.off}
          error={erase.error}
          busy={erase.isPending}
          onConfirm={() => erase.mutate()}
          onClose={() => setDeleting(false)}
        >
          {texts.neverUsed}
        </Deletion>
      )}
    </>
  );
}

function Form({
  subject,
  making = false,
  without,
  form,
  draft,
  readOnly = false,
  about,
  error,
  onChange,
  onSubmit,
  footer,
}: {
  subject: string;
  making?: boolean;
  /** A line that is not asked. */
  without?: string | undefined;
  form: ReturnType<typeof useTypeForm>;
  draft: Draft;
  readOnly?: boolean;
  about?: string;
  error: unknown;
  onChange: (draft: Draft) => void;
  onSubmit: (action: RelationTypeForm["action"], draft: Draft) => void;
  footer: ReactNode;
}) {
  const objects = useObjects();
  const { data, isPlaceholderData } = form;
  if (!data) {
    const retry = () => void form.refetch();
    return form.error ? <LoadFailure error={form.error} retry={retry} /> : <Loading />;
  }
  const { action, groups, parameters } = data;
  const { off } = action;
  const locked = readOnly || off !== null;
  const shown = parameters
    .filter(({ key }) => key !== without)
    .map((one): Property => {
      const property = propertyOf(one, locked);
      const guard = property.type === "choice" && one.key.endsWith("guard");
      return guard ? { ...property, none: t.relations.noCondition } : property;
    });
  const values = isPlaceholderData ? draft : offeredIn(draft, shown);
  const nameOf = (key: string) => {
    const names = objects(String(values[key] ?? ""))?.names;
    return names && ownName(names);
  };
  const [source, target] = [nameOf("source"), nameOf("target")];
  /** What the two numbers mean, in a sentence about these objects. */
  const properties = shown.map((one): Property => {
    if (!source || !target) return one;
    const many = (key: string) => values[key] === "many";
    if (one.key === "targets") return { ...one, help: t.relations.can(source, target, many("targets")) };
    if (one.key === "sources") return { ...one, help: t.relations.can(target, source, many("sources")) };
    return one;
  });
  return (
    <Grid
      subject={subject}
      making={making}
      title={t.relations.type}
      {...(about && { about })}
      {...(off && { lock: textOf(off as Reason) ?? t.failures.forbidden })}
      groups={groups.map(groupOf)}
      properties={properties}
      values={values}
      errors={errorsOf(error, properties)}
      onChange={(key, value) => onChange({ ...draft, [key]: value })}
      {...(!locked && { onSubmit: () => !isPlaceholderData && onSubmit(action, values) })}
      footer={
        <>
          <OtherError error={error} properties={properties} />
          {footer}
        </>
      }
    />
  );
}
