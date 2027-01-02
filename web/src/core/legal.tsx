/** The terms of use and the legal notice, as everyone reads them. */
import { queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useEffect, useState } from "react";
import { Link, useSearchParams } from "react-router";
import { request } from "../api/client.ts";
import { ApiError, isRefused } from "../api/error.ts";
import type { AcceptedTerms } from "../api/types/AcceptedTerms.ts";
import type { LegalDocument } from "../api/types/LegalDocument.ts";
import type { LegalPage } from "../api/types/LegalPage.ts";
import type { LegalTexts } from "../api/types/LegalTexts.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { languageName } from "../i18n/words.ts";
import { Checkbox, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { dayAndYearOf } from "../ui/format.ts";
import { blocksOf } from "./legalTexts.ts";

/** At any address of the CRM, for everyone. */
export const TERMS_PAGE = "/conditions-utilisation";
export const NOTICE_PAGE = "/mentions-legales";
/** Where whoever administers the CRM writes them. */
export const LEGAL_PAGE = "/administration/textes-legaux";

const PAGES: Record<LegalDocument, string> = { terms: TERMS_PAGE, notice: NOTICE_PAGE };

export const versionPage = (document: LegalDocument, version: number) =>
  `${PAGES[document]}?version=${version}`;

/** What is published. Nothing at all before a first version. */
export const legalQuery = queryOptions({
  queryKey: ["legal"],
  queryFn: () => request<LegalTexts>("GET", "/auth/legal"),
});

/** In another tab: what was typed here stays. */
export function LegalLink({ document, children }: { document: LegalDocument; children: ReactNode }) {
  return (
    <a href={PAGES[document]} target="_blank" rel="noopener">
      {children}
    </a>
  );
}

/** Under the pages seen before entering a company. */
export function LegalLinks() {
  const { data } = useQuery(legalQuery);
  if (!data?.terms && !data?.notice) return null;
  return (
    <footer className="legal-links">
      {data.terms && <LegalLink document="terms">{t.legal.termsLink}</LegalLink>}
      {data.notice && <LegalLink document="notice">{t.legal.documents.notice.name}</LegalLink>}
    </footer>
  );
}

/**
 * The box to tick to create an account, never ticked beforehand. `null` before a first version.
 * Another version published meanwhile unticks it.
 */
export function useTermsBox(error: unknown) {
  const queryClient = useQueryClient();
  const terms = useQuery(legalQuery).data?.terms;
  const [ticked, setTicked] = useState<number | null>(null);
  const refused =
    isRefused(error, "terms_outdated") || isRefused(error, "terms_not_accepted") ? error : null;
  useEffect(() => {
    if (refused) void queryClient.invalidateQueries(legalQuery);
  }, [refused, queryClient]);
  const isTicked = terms !== undefined && terms !== null && ticked === terms.number;
  const problem = isTicked ? null : problemOf(refused, "terms");
  const accepted: AcceptedTerms | null = isTicked
    ? { version: terms.number, language: languageOf(culture) }
    : null;
  const box = terms ? (
    <div className="lines">
      <Checkbox
        label={
          <span>
            {t.legal.accept} <LegalLink document="terms">{t.legal.acceptLink}</LegalLink>
          </span>
        }
        checked={isTicked}
        onChange={(checked) => setTicked(checked ? terms.number : null)}
      />
      {problem && (
        <span role="alert" className="error">
          {problem}
        </span>
      )}
    </div>
  ) : null;
  /** `told`: the refusal is shown beside the box. */
  return { accepted, box, told: Boolean(terms && refused) };
}

/** Plain text, whatever is in it. */
export function LegalBody({
  text,
  language,
  render = (line) => line,
}: {
  text: string;
  language: string;
  /** What is shown for a part of it. */
  render?: (text: string) => ReactNode;
}) {
  return (
    <div className="legal-body" lang={language}>
      {blocksOf(text).map(({ title, text }, at) =>
        title ? <h2 key={at}>{render(text)}</h2> : <p key={at}>{render(text)}</p>,
      )}
    </div>
  );
}

/** One of the texts, open to everyone. `?version=` shows a former one. */
export function LegalText({ document }: { document: LegalDocument }) {
  const { name } = t.legal.documents[document];
  usePageTitle(name);
  const [search] = useSearchParams();
  const version = search.get("version");
  const language = languageOf(culture);
  const query = new URLSearchParams({ language, ...(version && { version }) });
  const page = useQuery({
    queryKey: ["legal", document, query.toString()],
    queryFn: () => request<LegalPage>("GET", `/auth/legal/${document}?${query}`),
  });
  const missing = page.error instanceof ApiError && [404, 400].includes(page.error.status);
  return (
    <main className="legal-page stack">
      <Link className="legal-brand" to="/">
        CRM
      </Link>
      <h1>{name}</h1>
      {page.data ? (
        <Shown page={page.data} document={document} wanted={language} />
      ) : missing ? (
        <p>{t.legal.notThere}</p>
      ) : page.error ? (
        <LoadFailure error={page.error} retry={() => void page.refetch()} />
      ) : (
        <Loading />
      )}
    </main>
  );
}

function Shown({
  page: { number, published_at, language, body, versions },
  document,
  wanted,
}: {
  page: LegalPage;
  document: LegalDocument;
  wanted: string;
}) {
  const texts = t.legal;
  const last = versions[0]!;
  return (
    <>
      <p className="muted">{texts.versionOf(number, dayAndYearOf(published_at))}</p>
      {number !== last.number && (
        <p className="banner warm">
          <span>
            {texts.former} <Link to={PAGES[document]}>{texts.seeLast}</Link>
          </span>
        </p>
      )}
      {language !== wanted && (
        <p className="banner info">{texts.onlyIn(languageName(language))}</p>
      )}
      <LegalBody text={body} language={language} />
      {versions.length > 1 && (
        <section className="stack tight">
          <h2>{texts.versions}</h2>
          <ul>
            {versions.map((one) => (
              <li key={one.number}>
                <Link
                  to={versionPage(document, one.number)}
                  aria-current={one.number === number ? "page" : undefined}
                >
                  {texts.versionOf(one.number, dayAndYearOf(one.published_at))}
                </Link>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
