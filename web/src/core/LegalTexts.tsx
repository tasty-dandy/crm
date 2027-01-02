/** The legal texts of the CRM: what is published, and who runs it. */
import { queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import { request } from "../api/client.ts";
import { perform } from "../api/perform.ts";
import type { LegalDocument } from "../api/types/LegalDocument.ts";
import type { LegalPublisher } from "../api/types/LegalPublisher.ts";
import type { LegalSettings } from "../api/types/LegalSettings.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  BackLink,
  ErrorNote,
  LoadFailure,
  Loading,
  Opener,
  SaveButton,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { dayAndYearOf } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { useTyping } from "../ui/typing.ts";
import { LEGAL_PAGE, legalQuery, versionPage } from "./legal.tsx";
import { documentNamed, LEGAL_NAMES } from "./legalTexts.ts";

const settingsQuery = queryOptions({
  queryKey: ["legal-settings"],
  queryFn: () => request<LegalSettings>("GET", "/auth/legal/settings"),
  refetchOnWindowFocus: false,
});

/** What the server answers to any change. */
export function useKeepLegal() {
  const queryClient = useQueryClient();
  return (settings: LegalSettings) => {
    queryClient.setQueryData(settingsQuery.queryKey, settings);
    // What everyone reads may have changed too.
    void queryClient.invalidateQueries(legalQuery);
  };
}

export function LegalFrame({
  title,
  back,
  children,
}: {
  title: string;
  back?: string;
  children: (settings: LegalSettings) => ReactNode;
}) {
  usePageTitle(title);
  const settings = useQuery(settingsQuery);
  return (
    <div className="stack">
      {back && <BackLink to={back}>{t.legal.title}</BackLink>}
      <div className="page-title">
        <IconTile icon="page" color="blue" size="large" />
        <h1>{title}</h1>
      </div>
      {settings.data ? (
        children(settings.data)
      ) : settings.error ? (
        <LoadFailure error={settings.error} retry={() => void settings.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

export function LegalTexts() {
  const texts = t.legal;
  return (
    <LegalFrame title={texts.title}>
      {(settings) => (
        <>
          <p className="muted">{texts.intro}</p>
          <ul className="stack tight">
            {(["terms", "notice"] as const).map((document) => {
              const last = settings[document].versions[0];
              return (
                <Line
                  key={document}
                  to={`${LEGAL_NAMES[document]}/fr`}
                  {...texts.documents[document]}
                  chip={last ? "customer" : "inactive"}
                  state={
                    last
                      ? texts.published(last.number, dayAndYearOf(last.published_at))
                      : texts.documents[document].none
                  }
                />
              );
            })}
            <Line
              to="editeur"
              name={texts.publisher}
              help={texts.publisherHelp}
              chip={settings.missing.length ? "to-change" : "customer"}
              state={
                settings.missing.length ? texts.toFill(settings.missing.length) : texts.complete
              }
            />
          </ul>
        </>
      )}
    </LegalFrame>
  );
}

function Line({
  to,
  name,
  help,
  chip,
  state,
}: {
  to: string;
  name: string;
  help: string;
  chip: string;
  state: string;
}) {
  return (
    <li className="card row apart opens">
      <span className="lines grow sentence">
        <strong>
          <Opener to={`${LEGAL_PAGE}/${to}`}>{name}</Opener>
        </strong>
        <span className="muted">{help}</span>
      </span>
      <span className={`chip ${chip}`}>{state}</span>
      <Icon name="right" />
    </li>
  );
}

type Typed = Record<keyof LegalPublisher, string>;

const ABOUT = ["company", "address", "registration", "director", "contact"] as const;
const HOSTING = ["host", "host_address", "data_country", "jurisdiction"] as const;
const FIELDS = [...ABOUT, ...HOSTING];

const typedOf = (publisher: LegalPublisher) =>
  Object.fromEntries(FIELDS.map((field) => [field, publisher[field] ?? ""])) as Typed;

export function LegalPublisherPage() {
  return (
    <LegalFrame title={t.legal.publisher} back={LEGAL_PAGE}>
      {(settings) => <PublisherForm settings={settings} />}
    </LegalFrame>
  );
}

function PublisherForm({ settings: { publisher, save_publisher } }: { settings: LegalSettings }) {
  const texts = t.legal;
  const keep = useKeepLegal();
  const saved = typedOf(publisher);
  const [typed, setTyped] = useState(saved);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = FIELDS.some((field) => typed[field].trim() !== saved[field]);
  const { dialog } = useUnsavedChanges(changed, toSave);
  const { sends, keeps } = useTyping(typed, setTyped);
  const save = useAction({
    mutationFn: (body: LegalPublisher) => {
      sends(typed);
      return perform<LegalSettings>(save_publisher, "PUT", "/auth/legal/settings/publisher", body);
    },
    onSuccess: (settings) => {
      keep(settings);
      keeps(typedOf(settings.publisher));
    },
  });
  const inPlace = FIELDS.some((field) => problemOf(save.error, field));
  const input = (field: keyof Typed) => (
    <TextInput
      key={field}
      label={texts.fields[field]}
      placeholder={texts.fill}
      help={field === "data_country" ? texts.dataCountryHelp : undefined}
      type={field === "contact" ? "email" : "text"}
      value={typed[field]}
      onChange={(value) => {
        setTyped((typed) => ({ ...typed, [field]: value }));
        if (save.error) save.reset();
      }}
      error={problemOf(save.error, field)}
    />
  );
  return (
    <form
      ref={toSave}
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate(typed);
      }}
    >
      {dialog}
      <p className="muted">{texts.publisherNote}</p>
      <div className="columns">
        <section className="card stack narrow">
          <h2>{texts.about}</h2>
          {ABOUT.map(input)}
        </section>
        <section className="card stack narrow">
          <h2>{texts.hosting}</h2>
          {HOSTING.map(input)}
          {!inPlace && <ErrorNote error={save.error} />}
          <div className="row">
            <SaveButton changed={changed} busy={save.isPending} />
          </div>
        </section>
      </div>
    </form>
  );
}

/** What was published, as everyone can still read it. */
export function LegalVersions() {
  const document = documentNamed(useParams()["document"]);
  return document ? <Versions document={document} /> : <Navigate to={LEGAL_PAGE} replace />;
}

function Versions({ document }: { document: LegalDocument }) {
  const texts = t.legal;
  return (
    <LegalFrame title={texts.documents[document].name} back={LEGAL_PAGE}>
      {({ [document]: { versions }, people }) => (
        <section className="card stack">
          <h2>{texts.versions}</h2>
          {versions.length === 0 && <p className="muted">{texts.documents[document].none}</p>}
          <ul className="versions">
            {versions.map(({ number, published_at, published_by, accepted }) => (
              <li key={number} className="row apart">
                <span className="lines grow sentence">
                  <strong>{texts.version(number)}</strong>
                  <span className="muted">
                    {texts.publishedBy(dayAndYearOf(published_at), published_by)}
                  </span>
                </span>
                {accepted !== null && (
                  <span className="chip customer">{texts.accepted(accepted, people)}</span>
                )}
                <a
                  href={versionPage(document, number)}
                  target="_blank"
                  rel="noopener"
                  aria-label={texts.readVersion(number)}
                >
                  {texts.readIt}
                </a>
              </li>
            ))}
          </ul>
        </section>
      )}
    </LegalFrame>
  );
}
