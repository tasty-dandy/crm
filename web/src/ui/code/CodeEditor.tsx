/**
 * Shows code, to write it, to read it, or to see what changed in it. It makes its own styles, that
 * the rules of the page refuse: they are in a shadow root, which takes them another way.
 */
import { autocompletion, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { javascript } from "@codemirror/lang-javascript";
import { bracketMatching, indentOnInput } from "@codemirror/language";
import { lintGutter, setDiagnostics } from "@codemirror/lint";
import { unifiedMergeView } from "@codemirror/merge";
import { EditorState } from "@codemirror/state";
import { oneDark } from "@codemirror/theme-one-dark";
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { useEffect, useLayoutEffect, useRef } from "react";
import { t } from "../../i18n/index.ts";

/** Something to write where the cursor is. */
export interface Proposal {
  name: string;
  /** What it is, for people. */
  about?: string | undefined;
  /** What is written instead of its name. */
  insert?: string;
}

export interface Proposals {
  /** Where what they replace begins. */
  from: number;
  /** Only when someone asks: nothing is written yet. */
  asked?: boolean;
  options: Proposal[];
}

export interface CodeEditorProps {
  /** For who does not see it. */
  label: string;
  /** What it starts with. To show another code, it needs another key. */
  value: string;
  /** Nothing can be written without it. */
  onChange?: ((value: string) => void) | undefined;
  /** What is wrong, and where. */
  problem?: { line: number; column?: number | null; text: string } | null | undefined;
  /** What can be written there, from the whole code and the place of the cursor. */
  proposals?: ((code: string, at: number) => Proposals | null) | undefined;
  /** What was there before: what changed is highlighted. */
  before?: string | undefined;
}

const look = EditorView.theme({
  "&": { maxHeight: "60vh", fontSize: "13.5px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "ui-monospace, Menlo, Consolas, monospace", lineHeight: "1.6" },
  ".cm-content": { padding: "10px 0" },
});

export default function CodeEditor({
  label,
  value,
  onChange,
  problem,
  before,
  proposals,
}: CodeEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const change = useRef(onChange);
  const propose = useRef(proposals);
  useLayoutEffect(() => {
    change.current = onChange;
    propose.current = proposals;
  });
  const first = useRef({
    label,
    value,
    before,
    writes: Boolean(onChange),
    proposes: Boolean(proposals),
  });

  useLayoutEffect(() => {
    const element = host.current!;
    const root = element.shadowRoot ?? element.attachShadow({ mode: "open" });
    const { label: name, value: doc, before: original, writes, proposes } = first.current;
    const made = new EditorView({
      root,
      parent: root,
      state: EditorState.create({
        doc,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          javascript({ typescript: true }),
          oneDark,
          look,
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({ "aria-label": name }),
          ...(writes && proposes
            ? [
                autocompletion({
                  override: [
                    ({ state, pos, explicit }) => {
                      const found = propose.current?.(state.doc.toString(), pos);
                      if (!found || (found.asked && !explicit)) return null;
                      return {
                        from: found.from,
                        options: found.options.map(({ name: shown, about, insert }) => ({
                          label: shown,
                          ...(about !== undefined && { detail: about }),
                          ...(insert !== undefined && { apply: insert }),
                        })),
                      };
                    },
                  ],
                  icons: false,
                  // In the order that they are given.
                  compareCompletions: () => 0,
                }),
                keymap.of(completionKeymap),
              ]
            : []),
          // « Tab » goes on to what follows: nobody is held inside.
          keymap.of([...defaultKeymap, ...historyKeymap]),
          EditorState.phrases.of({ "$ unchanged lines": t.forms.unchangedLines("$") }),
          ...(writes
            ? [highlightActiveLine(), lintGutter()]
            : [EditorState.readOnly.of(true)]),
          ...(original === undefined
            ? []
            : [unifiedMergeView({ original, mergeControls: false, collapseUnchanged: {} })]),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) change.current?.(update.state.doc.toString());
          }),
        ],
      }),
    });
    view.current = made;
    return () => {
      made.destroy();
      view.current = null;
    };
  }, []);

  const line = problem?.line;
  const column = problem?.column;
  const text = problem?.text;
  useEffect(() => {
    const shown = view.current;
    if (!shown) return;
    const { state } = shown;
    const at = line && state.doc.line(Math.min(Math.max(line, 1), state.doc.lines));
    // From the character that is wrong to the end of its line: one more may be missing there.
    const from = at && Math.min(at.from + (column ?? 1) - 1, Math.max(at.to - 1, at.from));
    const found =
      at && from !== undefined && text
        ? [{ from, to: at.to, severity: "error" as const, message: text }]
        : [];
    shown.dispatch(setDiagnostics(state, found));
  }, [line, column, text]);

  return <div ref={host} className="code-editor" />;
}
