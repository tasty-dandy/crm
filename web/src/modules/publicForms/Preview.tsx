import { useState } from "react";
import type { Language } from "../../api/types/Language.ts";
import { t } from "../../i18n/index.ts";
import { Dialog, Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Questions } from "../../publicForm/Questions.tsx";
import { usePreview } from "./queries.ts";

/** What a visitor sees, drawn by what draws their page. Nothing is sent from here. */
export function Preview({ id, unsaved, onClose }: { id: string; unsaved: boolean; onClose: () => void }) {
  const texts = t.publicForms;
  const { data, error, refetch } = usePreview(id);
  const [language, setLanguage] = useState<Language | null>(null);
  return (
    <Dialog title={texts.preview} onClose={onClose}>
      <p className="muted">{unsaved ? texts.previewUnsaved : texts.previewHelp}</p>
      {data ? (
        <div className="public-form-preview">
          <Questions
            form={data}
            language={language ?? data.languages[0]!}
            setLanguage={setLanguage}
            title="h3"
          />
        </div>
      ) : error ? (
        <LoadFailure error={error} retry={() => void refetch()} />
      ) : (
        <Loading />
      )}
      <div className="row">
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}
