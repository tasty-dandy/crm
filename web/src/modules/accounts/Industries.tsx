import { useState } from "react";
import type { Industry } from "../../api/types/Industry.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Select,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { INDUSTRIES, useIndustries, useIndustryChange } from "./industries.ts";
import { childrenOf, parentOptions, pathName } from "./industryTree.ts";
import { ACCOUNTS } from "./kind.ts";
import { readOf } from "../records/kind.ts";

/** The tree of industries, changed by administrators. */
export function Industries() {
  const { can } = useTenant();
  return can(readOf(ACCOUNTS)) ? <Section /> : null;
}

function Section() {
  const industries = useIndustries();
  const texts = t.accounts.industries;
  return (
    <section className="card stack industries" aria-labelledby="industries">
      <h2 id="industries">{texts.title}</h2>
      <p className="muted">{texts.help}</p>
      {industries.data ? (
        <Tree all={industries.data} />
      ) : industries.error ? (
        <LoadFailure error={industries.error} retry={() => void industries.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

/** What is open above the tree. */
type Open =
  | { what: "add"; parent: string | null }
  | { what: "edit" | "delete"; industry: Industry };

function Tree({ all }: { all: Industry[] }) {
  const { tenant, api } = useTenant();
  const [open, setOpen] = useState<Open | null>(null);
  const change = useIndustryChange((input: { id: string; to: "archive" | "restore" }) =>
    api("POST", `${INDUSTRIES}/${input.id}/${input.to}`),
  );
  const reorder = useIndustryChange((input: { parent_id: string | null; industries: string[] }) =>
    api("PUT", `${INDUSTRIES}/order`, input),
  );
  const texts = t.accounts.industries;
  const settingsLocked = useSettingsLock();
  const locked = !tenant.is_admin || settingsLocked;
  const archived = all.filter((industry) => industry.archived_at);
  const close = () => setOpen(null);

  function setArchived({ id }: Industry, to: "archive" | "restore") {
    reorder.reset();
    change.mutate({ id, to });
  }
  const isFree = (industry: Industry) =>
    !industry.used && childrenOf(all, industry.id).length === 0;
  const deleteButton = (industry: Industry) => (
    <Button
      aria-label={t.common.deleteThis(named(industry.labels))}
      locked={locked}
      onClick={() => setOpen({ what: "delete", industry })}
    >
      {t.common.delete}
    </Button>
  );

  /** Those of a parent, each with its own ones below it. */
  function branch(parent: string | null) {
    const siblings = childrenOf(all, parent).filter((industry) => !industry.archived_at);
    if (siblings.length === 0) return null;
    function move(index: number, by: 1 | -1) {
      const ids = siblings.map(({ id }) => id);
      const [moved] = ids.splice(index, 1);
      ids.splice(index + by, 0, moved!);
      change.reset();
      reorder.mutate({ parent_id: parent, industries: ids });
    }
    return (
      <ul className="tree">
        {siblings.map((industry, index) => {
          const name = named(industry.labels);
          return (
            <li key={industry.id}>
              <div className="row apart">
                <strong className="name">{name}</strong>
                <span className="actions">
                  <Button
                    writes
                    className="square"
                    aria-label={t.common.moveUp(name)}
                    locked={locked}
                    idle={index === 0}
                    busy={reorder.isPending}
                    onClick={() => move(index, -1)}
                  >
                    <Icon name="arrowUp" />
                  </Button>
                  <Button
                    writes
                    className="square"
                    aria-label={t.common.moveDown(name)}
                    locked={locked}
                    idle={index === siblings.length - 1}
                    busy={reorder.isPending}
                    onClick={() => move(index, 1)}
                  >
                    <Icon name="arrowDown" />
                  </Button>
                  <Button
                    writes
                    className="square"
                    aria-label={texts.addIn(name)}
                    title={texts.addIn(name)}
                    locked={locked}
                    onClick={() => setOpen({ what: "add", parent: industry.id })}
                  >
                    <Icon name="plus" />
                  </Button>
                  <Button
                    writes
                    aria-label={t.common.editThis(name)}
                    locked={locked}
                    onClick={() => setOpen({ what: "edit", industry })}
                  >
                    {t.common.edit}
                  </Button>
                  {isFree(industry) ? (
                    deleteButton(industry)
                  ) : (
                    <Button
                      writes
                      aria-label={t.common.archiveThis(name)}
                      locked={locked}
                      busy={change.isPending}
                      onClick={() => setArchived(industry, "archive")}
                    >
                      {t.common.archive}
                    </Button>
                  )}
                </span>
              </div>
              {branch(industry.id)}
            </li>
          );
        })}
      </ul>
    );
  }

  return (
    <>
      <ErrorNote error={reorder.error ?? change.error} />
      {branch(null) ?? <p>{texts.none}</p>}
      <div className="row">
        <Button writes locked={locked} onClick={() => setOpen({ what: "add", parent: null })}>
          <Icon name="plus" />
          {texts.add}
        </Button>
      </div>
      {archived.length > 0 && (
        <>
          <h3>{texts.archived}</h3>
          <p className="muted">{texts.archivedHelp}</p>
          <ul className="stack tight">
            {archived.map((industry) => (
              <li key={industry.id} className="row apart">
                <span className="name">{pathName(all, industry.id)}</span>
                <span className="actions">
                  <Button
                    writes
                    aria-label={t.common.restoreThis(named(industry.labels))}
                    locked={locked}
                    busy={change.isPending}
                    onClick={() => setArchived(industry, "restore")}
                  >
                    {t.common.restore}
                  </Button>
                  {isFree(industry) && deleteButton(industry)}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
      {open?.what === "add" && <IndustryForm all={all} parent={open.parent} onClose={close} />}
      {open?.what === "edit" && (
        <IndustryForm
          all={all}
          industry={open.industry}
          parent={open.industry.parent_id}
          onClose={close}
        />
      )}
      {open?.what === "delete" && <DeleteIndustry industry={open.industry} onClose={close} />}
    </>
  );
}

/** Adds an industry, or renames and moves the given one. */
function IndustryForm({
  all,
  industry,
  parent: initial,
  onClose,
}: {
  all: Industry[];
  industry?: Industry;
  parent: string | null;
  onClose: () => void;
}) {
  const { tenant, api } = useTenant();
  const [labels, setLabels] = useState(industry?.labels ?? {});
  const [parent, setParent] = useState(initial ?? "");
  const save = useIndustryChange(() => {
    const input = { labels, parent_id: parent || null };
    return industry
      ? api("PUT", `${INDUSTRIES}/${industry.id}`, input)
      : api("POST", INDUSTRIES, input);
  }, onClose);
  const texts = t.accounts.industries;
  const aboutParent = problemOf(save.error, "parent_id");
  return (
    <Dialog
      title={industry ? t.common.editing(named(industry.labels)) : texts.add}
      onClose={onClose}
    >
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(undefined);
        }}
      >
        <NameInputs
          help={industry && texts.nameHelp}
          placeholder={texts.example}
          value={labels}
          onChange={setLabels}
          error={save.error}
        />
        <Select
          label={texts.parent}
          help={industry && texts.moveHelp}
          value={parent}
          onChange={setParent}
          options={[{ value: "", label: texts.noParent }, ...parentOptions(all, industry)]}
          error={aboutParent}
        />
        {!isAboutNames(save.error, tenant) && !aboutParent && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function DeleteIndustry({ industry, onClose }: { industry: Industry; onClose: () => void }) {
  const { api } = useTenant();
  const remove = useIndustryChange(
    () => api("DELETE", `${INDUSTRIES}/${industry.id}`),
    onClose,
  );
  const texts = t.accounts.industries;
  return (
    <Dialog title={t.common.deleting(named(industry.labels))} onClose={onClose}>
      <p>
        {texts.unused} {t.common.noWayBack}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {texts.delete}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
