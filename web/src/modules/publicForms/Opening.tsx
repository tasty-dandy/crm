/** What a form is in this environment: open or not, where it is, and who can show it. */
import { useRef, useState } from "react";
import type { Action } from "../../api/types/Action.ts";
import type { FormDeed } from "../../api/types/FormDeed.ts";
import type { PublicFormOpening } from "../../api/types/PublicFormOpening.ts";
import type { PublicFormSites } from "../../api/types/PublicFormSites.ts";
import type { PublicFormView } from "../../api/types/PublicFormView.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Button, ErrorNote, Labeled, LoadFailure, Loading } from "../../ui/controls.tsx";
import { CopyField } from "../../ui/CopyField.tsx";
import { saveFile } from "../../ui/files.ts";
import { Scanned } from "../../ui/Scanned.tsx";
import { embedCode } from "./draft.ts";
import { addressOf, useFormAddress, useFormChange } from "./queries.ts";

const deed = (form: PublicFormView, ...keys: FormDeed[]) =>
  form.actions.find(({ key }) => keys.includes(key));

export function Opening({ form }: { form: PublicFormView }) {
  const texts = t.publicForms;
  const { tenant, production, perform } = useTenant();
  const turn = deed(form, "open", "close")!;
  const change = useFormChange((input: PublicFormOpening) =>
    perform(turn, "PUT", `${addressOf(form.id)}/opening`, input),
  );
  return (
    <section className="card stack" aria-label={texts.here}>
      <div className="row apart">
        <h2>{form.open ? texts.states.open : texts.states.closed}</h2>
        <Button
          primary={!form.open}
          locked={turn.off !== null}
          busy={change.isPending}
          onClick={() => change.mutate({ open: !form.open })}
        >
          {ownName(turn.names)}
        </Button>
      </div>
      <p className="muted">{form.open ? texts.openHelp : texts.closedHelp}</p>
      {!form.open && form.lacks.length > 0 && <p className="banner warm">{texts.opensLacking}</p>}
      {/* In a copy, what comes from outside waits while its settings change. */}
      {production && !tenant.settings_locked && <p className="banner warm">{texts.waitsForBatch}</p>}
      <ErrorNote error={change.error} />
      {tenant.is_admin ? <Where form={form} /> : <p className="muted">{texts.adminOnly}</p>}
    </section>
  );
}

function Where({ form }: { form: PublicFormView }) {
  const texts = t.publicForms;
  const { data, error, refetch } = useFormAddress(form.id);
  const picture = useRef<SVGSVGElement>(null);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const address = `${window.location.origin}/f/${data.token}`;
  const name = named(form.labels);
  const code = embedCode(address, name, form.questions.length);
  const download = () => {
    const drawn = new XMLSerializer().serializeToString(picture.current!);
    saveFile(new Blob([drawn], { type: "image/svg+xml" }), `${name}.svg`);
  };
  return (
    <>
      {data.copy && <p className="muted">{texts.inCopy}</p>}
      <CopyField label={texts.link} value={address} />
      <div className="public-form-code">
        <Scanned ref={picture} text={address} label={texts.qrCode} />
        <Button onClick={download}>{texts.download}</Button>
      </div>
      <h3>{texts.inSite}</h3>
      <p className="muted">{texts.sitesHelp}</p>
      <Sites form={form} action={deed(form, "sites")!} />
      {form.sites.length > 0 && <CopyField label={texts.code} value={code} />}
      {data.refused.lately > 0 && <p className="muted">{texts.robots(data.refused.lately)}</p>}
    </>
  );
}

function Sites({ form, action }: { form: PublicFormView; action: Action<FormDeed> }) {
  const texts = t.publicForms;
  const { perform } = useTenant();
  const [site, setSite] = useState("");
  const change = useFormChange(
    (input: PublicFormSites) => perform(action, "PUT", `${addressOf(form.id)}/sites`, input),
    () => setSite(""),
  );
  const locked = action.off !== null;
  return (
    <>
      <ul className="stack tight" aria-label={texts.sites}>
        {form.sites.map((one) => (
          <li key={one} className="row apart">
            <span>{one}</span>
            <Button
              locked={locked}
              aria-label={t.common.removeThis(one)}
              onClick={() => change.mutate({ sites: form.sites.filter((other) => other !== one) })}
            >
              {t.common.remove}
            </Button>
          </li>
        ))}
      </ul>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (site.trim()) change.mutate({ sites: [...form.sites, site.trim()] });
        }}
      >
        <Labeled
          label={texts.addSite}
          help={texts.siteExample}
          error={change.error ? messageOf(change.error) : null}
        >
          {(attributes) => (
            <span className="reach-row">
              <input
                {...attributes}
                placeholder="https://www.example.com"
                spellCheck={false}
                autoCapitalize="off"
                value={site}
                onChange={(event) => setSite(event.target.value)}
              />
              <Button type="submit" locked={locked} busy={change.isPending}>
                {t.common.add}
              </Button>
            </span>
          )}
        </Labeled>
      </form>
    </>
  );
}
