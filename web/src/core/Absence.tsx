/** Until when someone receives no new record from what shares them out. */
import { useState } from "react";
import type { AbsenceInput } from "../api/types/AbsenceInput.ts";
import type { Member } from "../api/types/Member.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { named } from "../i18n/names.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading, Opener, Radios, TextInput, usePageTitle } from "../ui/controls.tsx";
import { calendarDate } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { useMembers, useRefresh } from "./queries.ts";
import { useTenant } from "./tenant.ts";
import { todayIn } from "./timezones.ts";

/** What is about the person, in this company. */
export const MY_PROFILE_PAGE = "mon-profil";

/** « Absence jusqu'au 11 janvier 2027 ». `null` for who receives some. */
export const absenceText = ({ away_until: until }: Pick<Member, "away_until">) =>
  until && t.members.absence.until(calendarDate(until));

/** Their name where one chooses people by hand: nothing keeps from it, but it is told. */
export function nameToChoose(member: Pick<Member, "name" | "away_until">): string {
  const absence = absenceText(member);
  return absence ? t.members.absence.named(member.name, absence) : member.name;
}

/** What to tell of someone who was chosen by hand, by their id. */
export function useAbsences(): (id: string) => string | null {
  const members = useMembers().data;
  return (id) => {
    const member = members?.find((one) => one.id === id);
    return member ? absenceText(member) : null;
  };
}

/** Whether they receive some, and until when they do not. */
function AbsenceForm({
  member,
  onDone,
  onCancel,
}: {
  member: Member;
  onDone: () => void;
  onCancel?: () => void;
}) {
  const texts = t.members.absence;
  const { tenant, user, perform } = useTenant();
  const [receives, setReceives] = useState(!member.away_until);
  const [until, setUntil] = useState(member.away_until ?? "");
  const [today] = useState(() => todayIn(tenant.timezone, new Date()));
  const [tried, setTried] = useState(false);
  const save = useAction({
    mutationFn: (body: AbsenceInput) =>
      perform<Member>(member.set_absence!, "PUT", `/users/${member.id}/absence`, body),
    onSuccess: useRefresh(),
    onDone,
  });
  const problem = problemOf(save.error, "until") ?? (tried && !until ? t.reasons.required : null);
  const isOwn = member.id === user.id;
  return (
    <form
      noValidate
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        setTried(true);
        if (!save.isPending && (receives || until)) save.mutate({ until: receives ? null : until });
      }}
    >
      <Radios
        label={named(member.set_absence!.names)}
        value={receives ? "yes" : "no"}
        onChange={(chosen) => setReceives(chosen === "yes")}
        options={[
          { value: "yes", label: t.common.yes },
          { value: "no", label: t.common.no },
        ]}
      />
      {!receives && (
        <TextInput
          label={texts.day}
          help={isOwn ? texts.mine : texts.theirs}
          type="date"
          required
          min={today}
          max="9999-12-31"
          value={until}
          error={problem}
          onChange={setUntil}
        />
      )}
      {(receives || !problem) && <ErrorNote error={save.error} />}
      <div className="row">
        <Button type="submit" primary busy={save.isPending}>
          {t.common.save}
        </Button>
        {onCancel && <Button onClick={onCancel}>{t.common.cancel}</Button>}
      </div>
    </form>
  );
}

export function AbsenceDialog({ member, onClose }: { member: Member; onClose: () => void }) {
  return (
    <Dialog title={member.name} onClose={onClose}>
      <AbsenceForm member={member} onDone={onClose} onCancel={onClose} />
    </Dialog>
  );
}

/** Of a team: who receives the records that are shared out there. */
export function Receivers({ members }: { members: Member[] }) {
  const texts = t.members.absence;
  const [changing, setChanging] = useState<Member | null>(null);
  return (
    <section className="stack tight" aria-labelledby="receivers">
      <h2 id="receivers">{texts.receivers}</h2>
      {members.length === 0 && <p className="muted">{t.workflows.team.empty}</p>}
      <ul className="stack tight">
        {members.map((member) => (
          <li key={member.id} className="card row apart opens">
            <span className="identity row">
              <Avatar name={member.name} size="medium" />
              <span className="lines grow">
                <strong>
                  {member.set_absence ? (
                    <Opener onOpen={() => setChanging(member)}>{member.name}</Opener>
                  ) : (
                    member.name
                  )}
                </strong>
                <span className="muted">{absenceText(member) ?? texts.receives}</span>
              </span>
            </span>
            {member.set_absence && <Icon name="right" />}
          </li>
        ))}
      </ul>
      <p className="muted">{texts.managers}</p>
      {changing && <AbsenceDialog member={changing} onClose={() => setChanging(null)} />}
    </section>
  );
}

export function MyProfile() {
  const texts = t.members.absence;
  usePageTitle(texts.myProfile);
  const { user } = useTenant();
  const members = useMembers();
  const [saved, setSaved] = useState(false);
  const me = members.data?.find(({ id }) => id === user.id);
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="person" color="teal" size="large" />
        <h1>{texts.myProfile}</h1>
      </div>
      {members.error ? (
        <LoadFailure error={members.error} retry={() => void members.refetch()} />
      ) : !members.data ? (
        <Loading />
      ) : (
        me?.set_absence && (
          <section className="card stack">
            <h2>{texts.title}</h2>
            <p className="muted">{absenceText(me) ?? texts.receives}</p>
            <AbsenceForm member={me} onDone={() => setSaved(true)} />
            {saved && <output className="muted">{t.common.isSaved}</output>}
          </section>
        )
      )}
    </div>
  );
}
