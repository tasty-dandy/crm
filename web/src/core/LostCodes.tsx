import { useState } from "react";
import { request } from "../api/client.ts";
import type { CodeRemoval } from "../api/types/CodeRemoval.ts";
import type { RemovedCode } from "../api/types/RemovedCode.ts";
import { useAction } from "../api/useAction.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { Button, Dialog, ErrorNote, TextInput, usePageTitle } from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";

/** For someone who lost their phone and their backup codes. */
export function LostCodes() {
  const texts = t.entrance;
  usePageTitle(texts.lostCodes);
  const [email, setEmail] = useState("");
  const [asking, setAsking] = useState(false);
  const remove = useAction({
    mutationFn: (body: CodeRemoval) =>
      request<RemovedCode>("POST", "/auth/codes/remove", { body }),
    onSuccess: () => setEmail(""),
    onSettled: () => setAsking(false),
  });
  const problem = problemOf(remove.error, "email");
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="key" color="orange" size="large" />
        <h1>{texts.lostCodes}</h1>
      </div>
      <p className="muted">{texts.lostCodesIntro}</p>
      <form
        className="card stack form"
        onSubmit={(event) => {
          event.preventDefault();
          setAsking(true);
        }}
      >
        <p className="banner warm">{texts.checkFirst}</p>
        <TextInput
          label={texts.theirEmail}
          type="email"
          autoComplete="off"
          required
          value={email}
          onChange={(typed) => {
            setEmail(typed);
            if (!remove.isIdle) remove.reset();
          }}
          error={problem}
        />
        {!problem && <ErrorNote error={remove.error} />}
        {remove.data && (
          <output className="banner good">
            {remove.data.told ? texts.removedTold(remove.data.name) : texts.removed(remove.data.name)}
          </output>
        )}
        <div className="row">
          <Button type="submit" danger>
            {texts.removeTheirs}
          </Button>
        </div>
        {asking && (
          <Dialog title={texts.removeTitle(email)} onClose={() => setAsking(false)}>
            <p>{texts.removeHelp}</p>
            <div className="row">
              <Button
                danger
                busy={remove.isPending}
                onClick={() => remove.mutate({ email, language: languageOf(culture) })}
              >
                {texts.removeTheirs}
              </Button>
              <Button onClick={() => setAsking(false)}>{t.common.cancel}</Button>
            </div>
          </Dialog>
        )}
      </form>
    </div>
  );
}
