/**
 * Going from one address of the CRM to another without signing in again (see
 * `handoff.rs`). A link ends with `#relais=<short name>`, the address where the
 * person is signed in, or `#relais` for the general one. The page arriving:
 *
 * 1. makes a secret, and goes to `/relais?vers=…&defi=…` at that address;
 * 2. comes back to its own `/relais#<code>`, or `/relais` without a session;
 * 3. opens its session with the code and the secret, then shows the page.
 */
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import { request } from "../api/client.ts";
import { currentToken } from "../api/session.ts";
import type { Handoff } from "../api/types/Handoff.ts";
import type { HandoffInput } from "../api/types/HandoffInput.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { ReceivedHandoff } from "../api/types/ReceivedHandoff.ts";
import type { SignInPage } from "../api/types/SignInPage.ts";
import { Loading, usePageTitle } from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { type Place, tenantOrigin, usePlace } from "./site.ts";
import { t } from "../i18n/index.ts";

const KEY = "crm.relais";
const PATH = "/relais";
const MARK = "#relais";

interface Pending {
  verifier: string;
  page: string;
}

/** Link to a page at another address, where the person stays signed in. */
export function relayed(origin: string, page: string, from: Place): string {
  return `${origin}${page}${MARK}${from.slug ? `=${from.slug}` : ""}`;
}

const hex = (bytes: Uint8Array) =>
  [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");

/** The origin of a tenant, or null if it is another site of the same host. */
async function knownOrigin(place: Place, slug: string): Promise<string | null> {
  try {
    await request<SignInPage>("GET", `/auth/tenants/${encodeURIComponent(slug)}`);
    return /^[a-z0-9-]+$/.test(slug) ? tenantOrigin(place.site, slug) : null;
  } catch {
    return null;
  }
}

/** Asks for the session if the link says where it is, before showing the page. */
export function Arrival({ children }: { children: ReactNode }) {
  const place = usePlace();
  const [asking, setAsking] = useState(
    () => window.location.hash === MARK || window.location.hash.startsWith(`${MARK}=`),
  );
  const started = useRef(false);
  useEffect(() => {
    if (!asking || started.current) return;
    started.current = true;
    const { hash, pathname, search } = window.location;
    const page = pathname + search;
    void ask(place, hash.slice(MARK.length + 1), page).then((left) => {
      if (left) return;
      window.history.replaceState(null, "", page);
      setAsking(false);
    });
  }, [asking, place]);
  return asking ? null : children;
}

/** Whether another address was asked: this page is then being left. */
async function ask(place: Place, from: string, page: string): Promise<boolean> {
  const source = from ? await knownOrigin(place, from) : place.site.general;
  if (!place.site.host || !source || source === window.location.origin) return false;
  const verifier = hex(crypto.getRandomValues(new Uint8Array(32)));
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier));
  const pending: Pending = { verifier, page };
  sessionStorage.setItem(KEY, JSON.stringify(pending));
  const query = new URLSearchParams({ defi: hex(new Uint8Array(digest)) });
  if (place.slug) query.set("vers", place.slug);
  window.location.replace(`${source}${PATH}?${query}`);
  return true;
}

/** Both ends of the way: gives the session of this address, or receives one. */
export function Relay() {
  usePageTitle(t.core.signIn);
  const [params] = useSearchParams();
  const challenge = params.get("defi");
  return (
    <Entrance title={t.core.signIn} intro={t.core.oneMoment}>
      {challenge ? <Give challenge={challenge} to={params.get("vers")} /> : <Receive />}
      <Loading />
    </Entrance>
  );
}

function Give({ challenge, to }: { challenge: string; to: string | null }) {
  const place = usePlace();
  const navigate = useNavigate();
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void (async () => {
      if (currentToken()) {
        try {
          const body: HandoffInput = { slug: to, challenge };
          const given = await request<Handoff>("POST", "/auth/handoff", { body });
          window.location.replace(`${given.origin}${PATH}#${given.code}`);
          return;
        } catch {
          // Signed out meanwhile, or not an address of the CRM.
        }
      }
      const origin = to ? await knownOrigin(place, to) : place.site.general;
      if (origin) window.location.replace(origin + PATH);
      else await navigate("/", { replace: true });
    })();
  }, [challenge, to, place, navigate]);
  return null;
}

function Receive() {
  const open = useOpenSession();
  const navigate = useNavigate();
  const code = window.location.hash.slice(1);
  // Good once: never sent again.
  const received = useQuery({
    queryKey: ["relay", code],
    queryFn: async () => {
      const stored = sessionStorage.getItem(KEY);
      const pending = stored ? (JSON.parse(stored) as Pending) : null;
      sessionStorage.removeItem(KEY);
      const page = pending?.page ?? "/";
      if (!pending || !code) return { page, session: null };
      const body: ReceivedHandoff = { code, verifier: pending.verifier };
      try {
        return { page, session: await request<NewSession>("POST", "/auth/handoff/open", { body }) };
      } catch {
        // The page asked for then offers to sign in.
        return { page, session: null };
      }
    },
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });
  const done = useRef(false);
  useEffect(() => {
    if (!received.data || done.current) return;
    done.current = true;
    const { page, session } = received.data;
    if (session) open(session);
    void navigate(page, { replace: true });
  }, [received.data, open, navigate]);
  return null;
}

/** Leaves for a page at another address, staying signed in. */
export function Leave({ origin, page }: { origin: string; page: string }) {
  const place = usePlace();
  const target = relayed(origin, page, place);
  useEffect(() => window.location.replace(target), [target]);
  return null;
}
