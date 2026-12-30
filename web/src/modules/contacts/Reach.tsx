import { useState } from "react";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { Reach } from "../../api/types/Reach.ts";
import type { ReachInput } from "../../api/types/ReachInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { Button, Dialog, ErrorNote, Opener, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useRecordChange } from "../records/queries.ts";
import { typeOptions, useTypeNames, useTypes } from "../schemas/typeLists.ts";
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
export function ReachLines({ emails, phones }: Pick<ContactDetail, "emails" | "phones">) {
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
  reach?: Reach;
  removing?: boolean;
}

/** How to reach a contact, on its page. */
export function Reaches({
  contact,
  frozen,
  locked,
}: {
  contact: ContactDetail;
  frozen: boolean;
  locked: boolean;
}) {
  const [open, setOpen] = useState<Open | null>(null);
  const names = useNames();
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <h2>{t.contacts.reach}</h2>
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
                    <span className="muted">{names[channel.name](reach.kind)}</span>
                    <strong>
                      <ReachLink channel={channel} value={reach.value} />
                    </strong>
                  </span>
                </span>
                {!frozen && (
                  <span className="actions">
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
        open && <ReachForm {...open} contactId={contact.id} onClose={close} />
      )}
    </section>
  );
}

function ReachForm({
  contactId,
  channel,
  reach,
  onClose,
}: Open & { contactId: string; onClose: () => void }) {
  const { api } = useTenant();
  const [draft, setDraft] = useState<ReachInput>({
    kind: reach?.kind ?? "",
    value: reach?.value ?? "",
  });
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
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate({ kind, value: draft.value });
        }}
      >
        <Select
          label={t.common.type}
          value={kind}
          onChange={(kind) => setDraft({ ...draft, kind })}
          options={types}
          error={problems.kind}
        />
        <TextInput
          label={channel.texts.label}
          type={channel.input}
          required
          value={draft.value}
          onChange={(value) => setDraft({ ...draft, value })}
          error={problems.value}
        />
        {!problems.kind && !problems.value && <ErrorNote error={save.error} />}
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
}: Open & { contactId: string; reach: Reach; onClose: () => void }) {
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
