import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import { useSupplied } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { usePageTitle } from "../../ui/controls.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import {
  RecordActions,
  RecordMenu,
  RecordNotices,
  RecordPage,
  type RecordProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { propertiesOf } from "../records/kind.ts";
import { MergedChip } from "../records/merging/Merged.tsx";
import { RecordImage } from "../schemas/files/Files.tsx";
import { CustomizeButton } from "../widgets/CustomizeButton.tsx";
import { Screen } from "../widgets/Screen.tsx";
import { Anonymised } from "../records/Anonymised.tsx";
import { useAnonymising } from "./Anonymising.tsx";
import { CONTACTS, fullName } from "./kind.ts";
import { ownWidgets } from "./supplied.tsx";

export function ContactPage() {
  return (
    <RecordPage<ContactDetail> kind={CONTACTS}>
      {(props) => <Contact key={props.record.id} {...props} />}
    </RecordPage>
  );
}

function Contact({ record: contact, at, schemas }: RecordProps<ContactDetail>) {
  const { id } = contact;
  const name = fullName(contact);
  usePageTitle(name);
  const state = useRecordState(CONTACTS, contact, at);
  const { frozen } = state;
  const anonymising = useAnonymising(id, name);
  const supplied = useSupplied({ object: CONTACTS.one, id, name, frozen, at });
  return (
    <>
      {contact.anonymised ? (
        <Anonymised {...contact.anonymised} />
      ) : (
        <RecordNotices kind={CONTACTS} record={contact} at={at} schemas={schemas} state={state} />
      )}
      <section className="card stack">
        <div className="row apart">
          <div className="page-title">
            <RecordImage fields={propertiesOf(CONTACTS, schemas)} values={contact.extended} schemas={schemas} size="large">
              <Avatar name={name} size="large" />
            </RecordImage>
            <div className="row">
              <h1>{name}</h1>
              <MergedChip merged={state.merged} />
              {contact.anonymised && (
                <span className="chip inactive">{t.contacts.anonymising.inactive}</span>
              )}
            </div>
          </div>
          <div className="row">
            {at === null && <CustomizeButton screen={CONTACTS.one} record={id} />}
            <RecordActions kind={CONTACTS} id={id} state={state} />
            {at === null && (
              <RecordMenu
                kind={CONTACTS}
                {...{ id, name, state }}
                more={anonymising.items}
                note={anonymising.note}
              />
            )}
          </div>
        </div>
      </section>
      {anonymising.asking}
      <Screen
        screen={CONTACTS.one}
        record={id}
        past={at !== null}
        supplied={{ ...supplied, ...ownWidgets({ record: contact, at, schemas, frozen }) }}
      />
    </>
  );
}
