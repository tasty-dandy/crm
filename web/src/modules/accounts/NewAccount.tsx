import { useRef, useState } from "react";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ExtendedAccount } from "../../api/types/ExtendedAccount.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { Status } from "../../api/types/Status.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { valuesOf } from "../schemas/values.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { ArchivedTwins, askedOf, CopiedNote, type Copied } from "../records/ArchivedTwins.tsx";
import { labelOf } from "../records/kind.ts";
import { useOwnerOptions } from "../records/owner.tsx";
import { type New, WithNew } from "../records/actions.tsx";
import { RecordLockNote } from "../records/lock.tsx";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { SpecializationParts, useNewSpecializations } from "../records/specializations.tsx";
import { AddingNote } from "../workflows/AddingNote.tsx";
import { useAdding } from "../workflows/adding.ts";
import { CountrySelect } from "./CountrySelect.tsx";
import { ACCOUNTS, statusOptions } from "./kind.ts";
import { useIndustries } from "./industries.ts";
import { useAccountChange } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { tableName } from "../../i18n/names.ts";

/** Only asks for the minimum. The rest is completed on the record. */
export function NewAccount() {
  usePageTitle(t.accounts.list.create);
  const { path } = useTenant();
  const schemas = useSchemas();
  return (
    <div className="stack">
      <BackLink to={path("comptes")}>{tableName(ACCOUNTS.name)}</BackLink>
      <div className="page-title">
        <IconTile icon="building" color="blue" size="large" />
        <h1>{t.accounts.list.create}</h1>
      </div>
      {schemas.data ? (
        <WithPresets target={ACCOUNTS.name}>
          {(presets) => (
            <WithNew kind={ACCOUNTS}>
              {(made) => <Form schemas={schemas.data} presets={presets} made={made} />}
            </WithNew>
          )}
        </WithPresets>
      ) : schemas.error ? (
        <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** Not asked for, unless a preset fills them. */
const OTHERS = ["website", "registration_number", "vat_number"] as const;

function Form({
  schemas,
  presets,
  made: { create: action, usual },
}: {
  schemas: ExtendedSchema[];
  presets: AvailablePreset[];
  made: New;
}) {
  const { tenant, user, perform, path } = useTenant();
  const start = useStart({
    target: ACCOUNTS.name,
    schemas,
    presets,
    usual: {
      name: usual("name"),
      status: usual("status"),
      industry: usual("industry"),
      website: usual("website"),
      country: usual("country"),
      registration_number: usual("registration_number"),
      vat_number: usual("vat_number"),
    },
  });
  const { draft, set, asked } = start;
  const [owner, setOwner] = useState(usual("assigned_user_id"));
  const industries = useIndustries().data ?? [];
  const owners = useOwnerOptions(ACCOUNTS, user.id);
  const [copied, setCopied] = useState<Copied | null>(null);
  const parent = (copied?.copy.values["parent_id"] as string | undefined) ?? null;
  const input: AccountInput = {
    name: draft.name,
    status: draft.status as Status,
    assigned_user_id: owner || null,
    country: draft.country || null,
    registration_number: draft.registration_number || null,
    vat_number: draft.vat_number || null,
    website: draft.website || null,
    industry: draft.industry || null,
    parent_id: parent,
    extended: valuesOf(start.asked, start.extended, schemas),
    specializations: {},
  };
  const specialized = useNewSpecializations({ kind: ACCOUNTS, schemas, record: input });
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(start.typed || specialized.typed, form);
  const adding = useAdding(ACCOUNTS.one, action);
  const leave = ({ id }: { id: string }) =>
    unsaved.leave(adding.back ?? path(`comptes/${id}`), { replace: true });
  const create = useAccountChange(
    (asked: string) =>
      adding.create(async () => {
        const sent = await specialized.sent(input);
        return perform<ExtendedAccount>(action, "POST", `/accounts${asked}`, sent);
      }),
    leave,
    unsaved.release,
  );
  useFocusOnRefusal(create.error, form);
  const locked = action.off !== null;
  const { labels } = ACCOUNTS;
  return (
    <form
      ref={form}
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate(askedOf(copied));
      }}
    >
      {locked && <RecordLockNote what={t.accounts.toCreate} />}
      <AddingNote adding={adding} />
      <CopiedNote copied={copied} along={parent ? [labels.parent_id] : []} />
      {start.choice}
      <TextInput
        label={labels.name}
        required
        value={draft.name}
        onChange={(name) => set({ name })}
        error={problemOf(create.error, "name")}
      />
      <Select
        label={labels.status}
        value={draft.status}
        onChange={(status) => set({ status })}
        options={statusOptions()}
      />
      <Select
        label={labels.assigned_user_id}
        help={t.records.youByDefault}
        value={owner}
        onChange={setOwner}
        options={owners}
        error={problemOf(create.error, "assigned_user_id")}
      />
      {start.shows("industry") && (
        <Select
          label={labels.industry}
          optional
          value={draft.industry}
          onChange={(industry) => set({ industry })}
          options={[
            { value: "", label: t.common.notFilled },
            ...keyOptions(industries, draft.industry),
          ]}
          error={problemOf(create.error, "industry")}
        />
      )}
      <CountrySelect
        value={draft.country}
        onChange={(country) => set({ country })}
        help={draft.country === tenant.country ? t.accounts.countryAtFirst(tenant.name) : undefined}
        error={problemOf(create.error, "country")}
      />
      {OTHERS.filter(start.shows).map((key) => (
        <TextInput
          key={key}
          label={labelOf(ACCOUNTS, key, draft)}
          optional
          value={draft[key]}
          onChange={(value) => set({ [key]: value })}
          error={problemOf(create.error, key)}
        />
      ))}
      <ExtendedInput
        fields={asked}
        drafts={start.extended}
        onChange={start.setExtended}
        schemas={schemas}
        error={create.error}
        path="extended"
        help={t.accounts.askedForEach(tenant.name)}
      />
      <SpecializationParts of={specialized} refused={create.error} />
      <p className="muted">{t.accounts.restLater}</p>
      <Refusal
        kind={ACCOUNTS}
        error={create.error}
        fields={asked}
        record={draft}
        specializations={specialized.all}
      />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          {t.accounts.create}
        </Button>
        <LinkButton to={adding.back ?? path("comptes")}>{t.common.cancel}</LinkButton>
      </div>
      <ArchivedTwins
        kind={ACCOUNTS}
        error={create.error}
        onCreate={() => create.mutate("")}
        onCopy={(copied) => {
          start.complete({ fields: copied.copy.values, extended: copied.copy.extended });
          specialized.complete(copied.copy);
          setCopied(copied);
        }}
        restored={adding.create}
        onRestored={(account) => {
          unsaved.release();
          leave(account);
        }}
        onClose={create.reset}
      />
      {unsaved.dialog}
    </form>
  );
}
