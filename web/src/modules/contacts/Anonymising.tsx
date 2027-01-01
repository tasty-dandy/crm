/** Someone asked not to be recognised any more: what goes, before and after. */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import type { ContactAnonymised } from "../../api/types/ContactAnonymised.ts";
import type { ContactAnonymising } from "../../api/types/ContactAnonymising.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, Dialog, ErrorNote } from "../../ui/controls.tsx";
import { dayAndYearOf, list, moment } from "../../ui/format.ts";
import { MenuButton } from "../../ui/Menu.tsx";
import { useCopies } from "../feed/queries.ts";
import { actionOf, useRecordActions } from "../records/actions.tsx";
import { useRecordChange } from "../records/queries.ts";
import { CONTACTS } from "./kind.ts";

/** What the server lets do with a contact, besides the usual. */
export function AnonymiseMenu({ id, name }: { id: string; name: string }) {
  const [asked, setAsked] = useState<ScreenAction | null>(null);
  const anonymise = actionOf(useRecordActions(CONTACTS, id).data, "anonymise");
  const actions = anonymise ? [anonymise] : [];
  const off = anonymise?.off;
  return (
    <>
      <MenuButton
        title={name}
        items={actions.map((action) => ({
          key: action.key,
          label: named(action.names),
          danger: true,
          disabled: action.off !== null,
          onSelect: () => setAsked(action),
        }))}
        note={off && textOf(off as Reason)}
      />
      {asked && <Asking {...{ id, name }} action={asked} onClose={() => setAsked(null)} />}
    </>
  );
}

function Asking({
  id,
  name,
  action,
  onClose,
}: {
  id: string;
  name: string;
  action: ScreenAction;
  onClose: () => void;
}) {
  const texts = t.contacts.anonymising;
  const { tenant, api, path, perform } = useTenant();
  const address = `/contacts/${id}/anonymise`;
  const coming = useQuery({
    queryKey: [tenant.id, CONTACTS.name, id, "anonymise"],
    queryFn: () => api<ContactAnonymising>("GET", address),
    // Others may have come since.
    refetchOnMount: "always",
    gcTime: 0,
  });
  const copies = useCopies("contact");
  const anonymise = useRecordChange(
    CONTACTS,
    () => perform<void>(action, "POST", address),
    onClose,
  );
  const shared = coming.data?.shared ?? [];
  const toMessage = (message: string) => path(`reglages/evenements/${message}`);
  return (
    <Dialog title={texts.title(name)} onClose={onClose}>
      <p>{texts.gone}</p>
      {shared.length > 0 && (
        <div className="banner warm">
          <div>
            <strong>{texts.shared(shared.length)}</strong> {texts.sharedHelp(shared.length)}{" "}
            {shared.length === 1 ? (
              <Link to={toMessage(shared[0]!.id)}>{texts.see}</Link>
            ) : (
              <ul>
                {shared.map((message) => (
                  <li key={message.id}>
                    <Link to={toMessage(message.id)}>
                      {moment(message.received_at)}, {message.sender}
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}
      {copies.data && copies.data.length > 0 && (
        <div className="banner warm">
          <span>
            <strong>{t.feed.copies}</strong>{" "}
            {t.feed.copiesHelp(copies.data.length, list(copies.data))}
          </span>
        </div>
      )}
      <div className="banner grave">
        <span>
          <strong>{texts.final}</strong> {texts.finalHelp}
        </span>
      </div>
      <ErrorNote error={coming.error ?? copies.error ?? anonymise.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button
          danger
          writes
          // Not before they can read what goes with it.
          idle={!coming.data || !copies.data}
          busy={anonymise.isPending}
          onClick={() => anonymise.mutate()}
        >
          {named(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}

/** Instead of what is said above a record that can change. */
export function Anonymised({ at, by }: ContactAnonymised) {
  const texts = t.contacts.anonymising;
  return (
    <output className="banner info">
      <span>
        <strong>{texts.by(dayAndYearOf(at), by)}</strong> {texts.closed}
      </span>
    </output>
  );
}
