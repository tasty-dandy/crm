import { useRef, useState } from "react";
import { Link, Navigate, NavLink, useParams } from "react-router";
import { ApiError } from "../api/error.ts";
import { perform } from "../api/perform.ts";
import type { LegalDocument } from "../api/types/LegalDocument.ts";
import type { LegalDraft } from "../api/types/LegalDraft.ts";
import type { LegalDraftInput } from "../api/types/LegalDraftInput.ts";
import type { LegalPublication } from "../api/types/LegalPublication.ts";
import type { LegalPublisher } from "../api/types/LegalPublisher.ts";
import type { LegalSetting } from "../api/types/LegalSetting.ts";
import type { LegalSettings } from "../api/types/LegalSettings.ts";
import type { LegalVariable } from "../api/types/LegalVariable.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import { languageName, type Reason } from "../i18n/words.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  Labeled,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { useTyping } from "../ui/typing.ts";
import { LEGAL_PAGE, LegalBody } from "./legal.tsx";
import { LegalFrame, useKeepLegal } from "./LegalTexts.tsx";
import { documentNamed, LEGAL_NAMES, missingIn, piecesOf } from "./legalTexts.ts";
import { withKeys, withNames } from "./variables.ts";

/** One of the texts, in one language. */
export function LegalDraftPage() {
  const { document: name, language } = useParams();
  const document = documentNamed(name);
  if (!document) return <Navigate to={LEGAL_PAGE} replace />;
  return (
    <LegalFrame title={t.legal.documents[document].name} back={LEGAL_PAGE}>
      {(settings) => {
        const draft = settings[document].drafts.find((one) => one.language === language);
        if (!draft) return <Navigate to={LEGAL_PAGE} replace />;
        return (
          <Editor
            key={`${document}/${language}`}
            document={document}
            settings={settings}
            draft={draft}
          />
        );
      }}
    </LegalFrame>
  );
}

function Editor({
  document,
  settings: { publisher, [document]: setting },
  draft: { language, body: saved, standard, save: saving, back: going },
}: {
  document: LegalDocument;
  settings: LegalSettings;
  draft: LegalDraft;
}) {
  const texts = t.legal;
  const names = texts.variables;
  const keep = useKeepLegal();
  const [typed, setTyped] = useState(() => withNames(saved ?? "", names));
  const [leaving, setLeaving] = useState(false);
  const [publishing, setPublishing] = useState<LegalSetting | null>(null);
  const toSave = useRef<HTMLFormElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const body = withKeys(typed, names);
  const changed = body !== (saved ?? "");
  const { dialog } = useUnsavedChanges(changed, toSave);
  const { sends, keeps } = useTyping(typed, setTyped);
  const address = `/auth/legal/settings/${document}/${language}`;
  const onKept = (settings: LegalSettings) => {
    keep(settings);
    const kept = settings[document].drafts.find((one) => one.language === language)?.body;
    keeps(withNames(kept ?? "", names));
  };
  const save = useAction({
    mutationFn: (input: LegalDraftInput) => {
      sends(typed);
      return perform<LegalSettings>(saving, "PUT", address, input);
    },
    onSuccess: onKept,
  });
  const back = useAction({
    mutationFn: () => {
      sends(typed);
      return perform<LegalSettings>(going!, "DELETE", address);
    },
    onSuccess: onKept,
    onDone: () => setLeaving(false),
  });
  const [refused, setRefused] = useState<ApiError | null>(null);
  /** What is missing is told at once, as the server would. */
  const ask = (setting: LegalSetting) => {
    const { off } = setting.publish;
    if (off) setRefused(new ApiError(409, "conflict", null, off as Reason));
    else setPublishing(setting);
  };
  const write = (then?: (setting: LegalSetting) => void) => {
    setRefused(null);
    if (!changed) return then?.(setting);
    save.mutate(
      { body, before: saved },
      { onSuccess: (settings) => then?.(settings[document]) },
    );
  };
  const change = (text: string) => {
    setTyped(text);
    setRefused(null);
    if (!save.isPending) save.reset();
  };
  const insert = (variable: LegalVariable) => {
    const input = area.current;
    const [start, end] = [input?.selectionStart ?? 0, input?.selectionEnd ?? 0];
    const word = `{${names[variable]}}`;
    change(typed.slice(0, start) + word + typed.slice(end));
    // Once the text has changed: typing goes on after the word.
    requestAnimationFrame(() => {
      input?.focus();
      input?.setSelectionRange(start + word.length, start + word.length);
    });
  };
  const french = setting.drafts.find((one) => one.language === "fr")?.body ?? "";
  const problem = problemOf(save.error, "body");
  const isStandard = body === standard;
  return (
    <>
      {dialog}
      <nav className="tabs" aria-label={t.core.language}>
        {setting.drafts.map(({ language }) => (
          <NavLink key={language} to={`${LEGAL_PAGE}/${LEGAL_NAMES[document]}/${language}`}>
            {languageName(language)}
          </NavLink>
        ))}
      </nav>
      <div className="columns">
        <form
          ref={toSave}
          className="card stack wide"
          onSubmit={(event) => {
            event.preventDefault();
            write();
          }}
        >
          {saved === null && <p className="banner info">{texts.noText(languageName(language))}</p>}
          <Labeled label={texts.text} help={texts.textHelp} error={problem}>
            {(attributes) => (
              <textarea
                {...attributes}
                ref={area}
                lang={language}
                rows={18}
                value={typed}
                onChange={(event) => change(event.target.value)}
              />
            )}
          </Labeled>
          <div className="row">
            <span className="muted">{texts.insert}</span>
            {(Object.keys(names) as LegalVariable[]).map((variable) => (
              <Button key={variable} onClick={() => insert(variable)}>
                {names[variable]}
              </Button>
            ))}
          </div>
          {!problem && <ErrorNote error={refused ?? save.error} />}
          <div className="row">
            <Button primary busy={save.isPending} onClick={() => write(ask)}>
              {ownName(setting.publish.names)}…
            </Button>
            <Button type="submit" idle={!changed} busy={save.isPending}>
              {ownName(saving.names)}
            </Button>
            {going && (
              <Button idle={isStandard && !changed} onClick={() => setLeaving(true)}>
                {ownName(going.names)}
              </Button>
            )}
          </div>
          {setting.versions.length > 0 && (
            <Link to={`${LEGAL_PAGE}/${LEGAL_NAMES[document]}/versions`}>{texts.seeVersions}</Link>
          )}
        </form>
        <Preview
          body={body || french}
          language={body ? language : "fr"}
          publisher={publisher}
        />
      </div>
      {leaving && going && (
        <Dialog title={standard === null ? texts.removeTitle : texts.backTitle} onClose={() => setLeaving(false)}>
          <p>{standard === null ? texts.removeHelp(languageName(language)) : texts.backHelp}</p>
          <ErrorNote error={back.error} />
          <div className="row">
            <Button onClick={() => setLeaving(false)}>{t.common.cancel}</Button>
            <Button primary busy={back.isPending} onClick={() => back.mutate()}>
              {ownName(going.names)}
            </Button>
          </div>
        </Dialog>
      )}
      {publishing && (
        <Publish
          document={document}
          setting={publishing}
          onClose={() => setPublishing(null)}
        />
      )}
    </>
  );
}

function Publish({
  document,
  setting: { publish: action, versions, revision },
  onClose,
}: {
  document: LegalDocument;
  /** As it was when the person asked: another change since is refused. */
  setting: LegalSetting;
  onClose: () => void;
}) {
  const texts = t.legal;
  const keep = useKeepLegal();
  const last = versions[0]?.number ?? 0;
  const [asks, setAsks] = useState(false);
  const publish = useAction({
    mutationFn: (body: LegalPublication) =>
      perform<LegalSettings>(action, "POST", `/auth/legal/${document}/publication`, body),
    onSuccess: keep,
    onDone: onClose,
  });
  return (
    <Dialog title={texts.publishTitle(last + 1)} onClose={onClose}>
      <p>{last ? texts.stays(last) : texts.firstShown}</p>
      {document === "terms" &&
        (last ? (
          <Checkbox label={texts.asks} help={texts.asksHelp} checked={asks} onChange={setAsks} />
        ) : (
          <p>{texts.firstAsks}</p>
        ))}
      <ErrorNote error={publish.error} />
      <div className="row">
        <Button primary busy={publish.isPending} onClick={() => publish.mutate({ revision, asks })}>
          {ownName(action.names)}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

function Preview({
  body,
  language,
  publisher,
}: {
  body: string;
  language: string;
  publisher: LegalPublisher;
}) {
  const texts = t.legal;
  const missing = missingIn(body, publisher);
  return (
    <section className="stack tight narrow" aria-labelledby="legal-preview">
      <h2 id="legal-preview">{texts.preview}</h2>
      {missing.length > 0 && (
        <p className="banner warm">
          <span>
            {texts.missing(missing.length)}{" "}
            <Link to={`${LEGAL_PAGE}/editeur`}>{texts.fillThem(missing.length)}</Link>
          </span>
        </p>
      )}
      <div className="card legal-preview">
        <LegalBody
          text={body}
          language={language}
          render={(text) =>
            piecesOf(text, publisher).map((piece, at) =>
              typeof piece === "string" ? (
                piece
              ) : (
                <span key={at} className="chip to-change">
                  {texts.toFillIn(texts.variables[piece.missing])}
                </span>
              ),
            )
          }
        />
      </div>
    </section>
  );
}
