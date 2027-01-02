/** Where the pages that set the CRM have their button to save, and the keys that do the same. */
import {
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import "./saving.css";

interface Top {
  place: HTMLElement | null;
  setPlace: (place: HTMLElement | null) => void;
}

/** The place in the band of a copy, which is above every page. */
const Band = createContext<Top>({ place: null, setPlace: () => undefined });

export function WithSavePlace({ children }: { children: ReactNode }) {
  const [place, setPlace] = useState<HTMLElement | null>(null);
  return <Band value={{ place, setPlace }}>{children}</Band>;
}

/** At the end of the band. Empty on the pages that save where they are. */
export const SavePlace = () => <span ref={useContext(Band).setPlace} className="save-place" />;

/** Where the button goes. `null`: it stays where it is written. */
const Place = createContext<HTMLElement | null>(null);

const PHONE = "(max-width: 800px)";
const isPhone = () => matchMedia(PHONE).matches;
function onPhone(listener: () => void) {
  const query = matchMedia(PHONE);
  query.addEventListener("change", listener);
  return () => query.removeEventListener("change", listener);
}
/** Whether the screen is as narrow as that of a phone. */
export const usePhone = () => useSyncExternalStore(onPhone, isPhone);

/**
 * Takes the button that saves, wherever it is inside, to the top right of the screen. On a phone
 * it stays at the bottom, near the thumb.
 */
export function SavesOnTop({ bar, children }: { bar: boolean; children: ReactNode }) {
  const phone = usePhone();
  const band = useContext(Band).place;
  const [own, setOwn] = useState<HTMLElement | null>(null);
  useSaveKeys();
  return (
    <Place value={phone ? null : (band ?? own)}>
      {bar && !phone && <div ref={setOwn} className="save-place save-bar" />}
      {children}
    </Place>
  );
}

/** What saves the page, for the keys. */
const MARK = "data-saves";
export const SAVES = { [MARK]: true, "aria-keyshortcuts": "Control+S Meta+S" };

/** Ctrl+S and Cmd+S. The browser would save a copy of the page, which is never what is meant. */
function useSaveKeys() {
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const onKey = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== "s" || !(event.ctrlKey || event.metaKey)) return;
      if (event.altKey || event.shiftKey) return;
      event.preventDefault();
      // A question comes first. Held down, it saves once.
      if (event.repeat || document.querySelector("dialog[open]")) return;
      // Some things are only kept once their input is left.
      const typed = document.activeElement;
      if (typed instanceof HTMLInputElement || typed instanceof HTMLTextAreaElement) {
        typed.blur();
        if (typed.isConnected) typed.focus({ preventScroll: true });
      }
      // Once the screen has followed.
      clearTimeout(timer);
      timer = setTimeout(() => {
        const button =
          document.querySelector<HTMLElement>(`[${MARK}]`) ??
          // Something new: what creates it.
          document.querySelector<HTMLElement>(
            ".objects button.primary[type=submit]:not([data-continues])",
          );
        button?.click();
      });
    };
    document.addEventListener("keydown", onKey);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("keydown", onKey);
    };
  }, []);
}

/**
 * A button that saves, at the top when the page has a place there. `children` draws it, with what
 * to do on a click when it is out of its form.
 */
export function Saving({
  submits,
  inactive,
  children,
}: {
  /** It sends the form that it is written in. */
  submits: boolean;
  inactive: boolean;
  children: (submit?: () => void) => ReactNode;
}) {
  const place = useContext(Place);
  const inside = useId();
  if (!place) return children();
  return (
    <>
      {/* Enter still sends the form. */}
      {submits && (
        // oxlint-disable-next-line jsx-a11y/control-has-associated-label -- nobody sees it
        <button
          id={inside}
          type="submit"
          hidden
          onClick={(event) => inactive && event.preventDefault()}
        />
      )}
      {createPortal(children(submits ? () => document.getElementById(inside)?.click() : undefined), place)}
    </>
  );
}

/** Opens the grid when something has to be told there. */
const Reveal = createContext<() => void>(() => undefined);
export const RevealProvider = Reveal.Provider;
export function useReveal(needed: boolean) {
  const reveal = useContext(Reveal);
  const last = useRef(reveal);
  useEffect(() => {
    last.current = reveal;
  });
  useEffect(() => {
    if (needed) last.current();
  }, [needed]);
}
