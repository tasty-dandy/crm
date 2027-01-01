import { useState } from "react";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { ExtendedReach } from "../../api/types/ExtendedReach.ts";
import type { ReachInput } from "../../api/types/ReachInput.ts";
import type { ContactSummary } from "../../api/types/ContactSummary.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { Button, Dialog, ErrorNote, Opener, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ToChange } from "../schemas/Withdrawn.tsx";
import { AddedInputs, AddedLines, hasWithdrawn, isAboutAdded } from "../records/Added.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { useRecordChange } from "../records/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { valuesOf } from "../schemas/values.ts";
import { typeOptions, useTypeNames, useTypes, useWithdrawnTypes } from "../schemas/typeLists.ts";
import { type Channel, CHANNELS, EMAILS, PHONES } from "./channels.ts";
import { CONTACTS } from "./kind.ts";

/** An e-mail or a phone, opening the right program. */
export function ReachLink({ channel, value }: { channel: Channel; value: string }) {
  if (channel === EMAILS) {
    return <a href={`mailto:${encodeURIComponent(value).replace("%40", "@")}`}>{value}</a>;
  }
  // The « (0) » of an international number is not dialled.
  const dialled = value.replace(/^(\+.*?)\(0\)/, "$1").replace(/[^+\d]/g, "");
  return dialled ? <a href={`tel:${dialled}`}>{value}</a> : <>{value}</>;
}

/** E-mails, then phones, each followed by its type. */
export function ReachLines({ emails, phones }: Pick<ContactSummary, "emails" | "phones">) {
  const names = useNames();
  const reaches = { emails, phones };
  return CHANNELS.flatMap((channel) =>
    reaches[channel.name].map((reach) => (
      <span key={reach.id}>
        <ReachLink channel={channel} value={reach.value} />
        <span className="muted">, {names[channel.name](reach.kind)}</span>
      </span>
    )),
  );
}

/** Names of the types, for each channel. */
export function useNames() {
  return { emails: useTypeNames(EMAILS.types), phones: useTypeNames(PHONES.types) };
}

interface Open {
  channel: Channel;
  reach?: ExtendedReach;
  removing?: boolean;
}

/** How to reach a contact, on its page. */
export function Reaches({
  contact,
  frozen,
  locked,
  schemas,
}: {
  contact: ContactDetail;
  frozen: boolean;
  locked: boolean;
  schemas: ExtendedSchema[];
}) {
  const [open, setOpen] = useState<Open | null>(null);
  const names = useNames();
  const withdrawn = {
    emails: useWithdrawnTypes(EMAILS.types),
    phones: useWithdrawnTypes(PHONES.types),
  };
  const close = () => setOpen(null);
  const title = useBlockTitle(t.contacts.reach);
  return (
    <section className="card stack">
      <h2>{title}</h2>
      {contact.emails.length + contact.phones.length === 0 ? (
        <p className="muted">{t.contacts.noReach}</p>
      ) : (
        <ul className="stack tight">
          {CHANNELS.flatMap((channel) =>
            contact[channel.name].map((reach) => (
              <li key={reach.id} className="row apart opens">
                <span className="identity">
                  <IconTile icon={channel.icon} color={channel.color} />
                  <span className="lines">
                    <span className="muted">
                      {names[channel.name](reach.kind)}
                      {withdrawn[channel.name](reach.kind) && <ToChange />}
                    </span>
                    <strong>
                      <ReachLink channel={channel} value={reach.value} />
                    </strong>
                    <AddedLines target={channel.table} values={reach.extended} schemas={schemas} />
                  </span>
                </span>
                {!frozen && (
                  <span className="actions">
                    {!locked &&
                      (withdrawn[channel.name](reach.kind) ||
                        hasWithdrawn(channel.table, reach.extended, schemas)) && (
                        <Button
                          writes
                          aria-label={t.records.chooseAnotherFor(reach.value)}
                          onClick={() => setOpen({ channel, reach })}
                        >
                          {t.records.chooseAnother}
                        </Button>
                      )}
                    <Button
                      aria-label={t.common.removeThis(reach.value)}
                      locked={locked}
                      onClick={() => setOpen({ channel, reach, removing: true })}
                    >
                      {t.common.remove}
                    </Button>
                    {/* Its name already writes or calls. */}
                    <Opener
                      writes
                      aria-label={t.common.editThis(reach.value)}
                      locked={locked}
                      onOpen={() => setOpen({ channel, reach })}
                    >
                      <Icon name="right" />
                    </Opener>
                  </span>
                )}
              </li>
            )),
          )}
        </ul>
      )}
      {!frozen && (
        <div className="row">
          {CHANNELS.map((channel) => (
            <Button writes key={channel.name} locked={locked} onClick={() => setOpen({ channel })}>
              {channel.texts.add}
            </Button>
          ))}
        </div>
      )}
      {open?.reach && open.removing ? (
        <RemoveReach {...open} contactId={contact.id} reach={open.reach} onClose={close} />
      ) : (
        open && (
          <WithPresets target={open.channel.table} parent={contact.id}>
            {(presets) => (
              <ReachForm
                {...open}
                contactId={contact.id}
                presets={open.reach ? [] : presets}
                schemas={schemas}
                onClose={close}
              />
            )}
          </WithPresets>
        )
      )}
    </section>
  );
}

function ReachForm({
  contactId,
  channel,
  reach,
  presets,
  schemas,
  onClose,
}: Open & {
  contactId: string;
  presets: AvailablePreset[];
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { api } = useTenant();
  const start = useStart({
    target: channel.table,
    schemas,
    presets,
    usual: { kind: reach?.kind ?? "", value: reach?.value ?? "" },
    saved: reach?.extended,
  });
  const { draft, set } = start;
  const types = typeOptions(useTypes(channel.types).data ?? [], reach?.kind);
  const kind = draft.kind || (types[0]?.value ?? "");
  const url = `/contacts/${contactId}/${channel.name}`;
  const save = useRecordChange(
    CONTACTS,
    (input: ReachInput) => (reach ? api("PUT", `${url}/${reach.id}`, input) : api("POST", url, input)),
    onClose,
  );
  const problems = {
    kind: problemOf(save.error, "kind"),
    value: problemOf(save.error, "value"),
  };
  return (
    <Dialog title={reach ? channel.texts.edit : channel.texts.add} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          save.mutate({ kind, value: draft.value, extended: valuesOf(start.properties, start.extended, schemas) });
        }}
      >
        {start.choice}
        <Select
          label={t.common.type}
          value={kind}
          onChange={(kind) => set({ kind })}
          options={types}
          error={problems.kind}
        />
        <TextInput
          label={channel.texts.label}
          type={channel.input}
          required
          value={draft.value}
          onChange={(value) => set({ value })}
          error={problems.value}
        />
        <AddedInputs
          fields={start.properties}
          drafts={start.extended}
          onChange={start.setExtended}
          schemas={schemas}
          error={save.error}
        />
        {!problems.kind && !problems.value && !isAboutAdded(save.error) && (
          <ErrorNote error={save.error} />
        )}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function RemoveReach({
  contactId,
  channel,
  reach,
  onClose,
}: Open & { contactId: string; reach: ExtendedReach; onClose: () => void }) {
  const { api } = useTenant();
  const remove = useRecordChange(
    CONTACTS,
    () => api("DELETE", `/contacts/${contactId}/${channel.name}/${reach.id}`),
    onClose,
  );
  return (
    <Dialog title={channel.texts.removing} onClose={onClose}>
      <p>
        {reach.value}. {t.records.staysInHistory}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {t.common.remove}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
