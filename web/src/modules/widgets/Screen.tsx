import type { UseQueryResult } from "@tanstack/react-query";
import { type ReactNode, useEffect, useId, useRef } from "react";
import { Link, useLocation, useNavigate, useSearchParams } from "react-router";
import type { ItemView } from "../../api/types/ItemView.ts";
import type { LinkView } from "../../api/types/LinkView.ts";
import type { SectionView } from "../../api/types/SectionView.ts";
import type { TabView } from "../../api/types/TabView.ts";
import type { WidgetAddsView } from "../../api/types/WidgetAddsView.ts";
import type { WidgetData } from "../../api/types/WidgetData.ts";
import type { WidgetView } from "../../api/types/WidgetView.ts";
import { BlockContext } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LinkButton, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { ButtonLook, WidgetButton } from "../buttons/WidgetButton.tsx";
import { Exporter } from "../records/Exporter.tsx";
import { addressFrom } from "../records/linked.ts";
import { usePause } from "../records/lock.tsx";
import { type Linked, pageAt } from "./address.ts";
import { ColumnsButton, Still, Title, useArranging } from "./Arranging.tsx";
import { COMPONENTS, useLookOf } from "./components.tsx";
import { FormDrawing } from "./forms/FormDrawing.tsx";
import { ListOnPage } from "./ListOnPage.tsx";
import { PageLinkText } from "./PageLinkText.tsx";
import { type Shown, useScreenPage, useWidgetData } from "./queries.ts";
import { openTab, TAB, withTab } from "./tabs.ts";
import "./widgets.css";

interface Props extends Shown {
  /** Name of a page that the tenant made. */
  name?: string;
  /** The record is shown as it was at some time. */
  past?: boolean;
  /** What the modules supply for this screen, by key. */
  supplied: Record<string, ReactNode>;
  /** Instead of nothing at all. `placed`: there is something that this person does not see. */
  empty?: (placed: boolean) => ReactNode;
}

/** What each part of a screen needs to know of the whole. */
interface Whole extends Shown {
  name: string;
  supplied: Props["supplied"];
  asked: string[];
  /** Address of the screen with one more tab open. */
  opened: (tab: string) => string;
  open: (tab: string) => void;
}

/** A screen as the tenant arranged it. */
export function Screen({ screen, record, name = "", past = false, supplied, empty }: Props) {
  const page = useScreenPage({ screen, record }, past);
  const [params] = useSearchParams();
  const navigate = useNavigate();
  if (!page.data) {
    return page.error ? (
      <LoadFailure error={page.error} retry={() => void page.refetch()} />
    ) : (
      <Loading />
    );
  }
  const { sections, placed } = page.data;
  if (sections.length === 0 && empty) return empty(placed);
  const asked = params.getAll(TAB);
  const opened = (tab: string) => {
    const next = new URLSearchParams(params);
    next.delete(TAB);
    for (const key of withTab(sections, asked, tab)) next.append(TAB, key);
    return `?${next}`;
  };
  // Whoever comes from elsewhere on the screen gets to the tab.
  const open = (tab: string) => void navigate(opened(tab), { state: { [TAB]: tab } });
  return (
    <Sections
      sections={sections}
      whole={{ screen, record, name, supplied, asked, opened, open }}
    />
  );
}

function Sections({ sections, whole }: { sections: SectionView[]; whole: Whole }) {
  return (
    <div className="arranged">
      <div className="top">
        {sections.map((section) => (
          <Section key={section.key} section={section} whole={whole} />
        ))}
      </div>
    </div>
  );
}

function Section({ section, whole }: { section: SectionView; whole: Whole }) {
  const { arrangement, content, labels, tabs, width } = section;
  const id = useId();
  const name = labels && named(labels);
  const Part = name ? "section" : "div";
  return (
    <Part className={`arranged width-${width}`} aria-labelledby={name ? id : undefined}>
      {name && (
        <h2 id={id} className="section-name">
          {name}
        </h2>
      )}
      {arrangement === "tabs" ? (
        <Tabs tabs={tabs} whole={whole} />
      ) : (
        <div className={arrangement}>
          {content.map((item) => (
            <Item key={`${item.type}.${item.key}`} item={item} whole={whole} />
          ))}
        </div>
      )}
    </Part>
  );
}

function Item({ item, whole }: { item: ItemView; whole: Whole }) {
  if (item.type === "section") return <Section section={item} whole={whole} />;
  if (item.type === "link") {
    return (
      <div className="size-small">
        <ToPage link={item} />
      </div>
    );
  }
  // As wide as it can be.
  if (item.type === "list") {
    return (
      <div>
        <ListOnPage list={item} page={whole.name} />
      </div>
    );
  }
  // Of a module that this page does not know yet.
  if (item.type === "supplied" && !whole.supplied[item.key]) return null;
  return (
    <div className={`size-${item.size}`}>
      {item.type === "supplied" ? (
        <BlockContext value={item}>{whole.supplied[item.key]}</BlockContext>
      ) : (
        <Widget widget={item} whole={whole} />
      )}
    </div>
  );
}

/** The page that it opens leads back here. */
function ToPage({ link: { labels, module, page } }: { link: LinkView }) {
  const { path } = useTenant();
  const { pathname, search } = useLocation();
  return (
    <Link
      className="card page-link"
      to={path(pageAt(module, page))}
      state={{ from: pathname + search } satisfies Linked}
    >
      <PageLinkText name={named(labels)} />
    </Link>
  );
}

/** Nothing is read for a tab before it is opened. */
function Tabs({ tabs, whole }: { tabs: TabView[]; whole: Whole }) {
  const open = openTab(tabs, whole.asked);
  if (!open) return null;
  const sections = <Sections key={open.key} sections={open.sections} whole={whole} />;
  if (tabs.length === 1) return sections;
  return (
    <div className="stack">
      <nav className="tabs" aria-label={t.widgets.tabs}>
        {tabs.map((tab) => (
          <Tab key={tab.key} tab={tab} current={tab === open} to={whole.opened(tab.key)} />
        ))}
      </nav>
      {sections}
    </div>
  );
}

function Tab({ tab, current, to }: { tab: TabView; current: boolean; to: string }) {
  const link = useRef<HTMLAnchorElement>(null);
  const state = useLocation().state as { [TAB]?: string } | null;
  const reached = current && state?.[TAB] === tab.key;
  useEffect(() => {
    if (reached) link.current?.focus();
  }, [reached]);
  return (
    <Link ref={link} to={to} aria-current={current ? "true" : undefined}>
      {named(tab.labels)}
    </Link>
  );
}

/** Reads what it shows by itself: whatever happens to it, the others are there. */
function Widget({ widget, whole }: { widget: WidgetView; whole: Whole }) {
  const data = useWidgetData(whole, widget.key);
  return <WidgetCard widget={widget} data={data} open={whole.open} shown={whole} />;
}

/** Makes one more of the records of a widget, linked to the one of the screen. */
function Add({
  adds: { labels, field, met, otherwise },
  object,
  shown,
}: {
  adds: WidgetAddsView;
  object: string;
  shown: Shown | null;
}) {
  const { path } = useTenant();
  const { pathname, search } = useLocation();
  const locked = usePause();
  const list = useLookOf(object)?.list;
  if (!list) return null;
  if (!met) return <ButtonLook name={named(labels)} met={false} otherwise={otherwise ? named(otherwise) : ""} />;
  const back = pathname.slice(path("").length) + search;
  const link = field && shown?.record ? { field, record: shown.record } : null;
  return (
    <LinkButton writes to={path(addressFrom(`${list}/nouveau`, { back, link }))} locked={locked}>
      <Icon name="plus" />
      {named(labels)}
    </LinkButton>
  );
}

/** Those that show records in lines. */
const EXPORTED = ["list", "table"];

/** A widget with what it shows, once this is read. */
export function WidgetCard({
  widget,
  data,
  open,
  shown = null,
}: {
  widget: WidgetView;
  data: UseQueryResult<WidgetData>;
  open: (tab: string) => void;
  /** Where it is. `null` when it is only tried. */
  shown?: Shown | null;
}) {
  const arranging = useArranging();
  if (data.data?.type === "button") {
    const { button } = data.data;
    const name = named(widget.labels);
    if (shown && !button) return <span className="widget-none" />;
    if (shown && button) {
      return <WidgetButton name={name} widget={widget.key} view={button} shown={shown} />;
    }
    return (
      <div className="widget-button">
        <ButtonLook
          name={name}
          met={button?.met ?? false}
          otherwise={button?.otherwise ? named(button.otherwise) : ""}
        />
      </div>
    );
  }
  // One that a company wrote draws itself, apart from the page.
  const Drawing = widget.form ? FormDrawing : COMPONENTS[widget.component];
  const steps = data.data?.type === "steps" ? data.data.steps : [];
  // While it is being arranged or tried, nobody works with it.
  const exported = shown !== null && !arranging && EXPORTED.includes(widget.component);
  const done = steps.filter(({ state }) => state === "done").length;
  return (
    <section
      className={`card widget widget-${widget.form ? "form" : widget.component}`}
      aria-busy={data.isPending || undefined}
    >
      <div className="row apart">
        <Title>{named(widget.labels)}</Title>
        {steps.length > 0 && (
          <span className="muted">{t.widgets.stepsDone(done, steps.length)}</span>
        )}
        {(widget.adds || arranging?.columns || exported) && (
          <span className="row">
            {exported && (
              <Exporter
                address={`/views/screens/${shown.screen}/widgets/${widget.key}/export${shown.record ? `?${new URLSearchParams({ record: shown.record })}` : ""}`}
                name={named(widget.labels)}
              />
            )}
            {widget.adds && (
              <Still>
                <Add adds={widget.adds} object={widget.object} shown={shown} />
              </Still>
            )}
            <ColumnsButton />
          </span>
        )}
      </div>
      {data.data && Drawing ? (
        arranging?.columns ? (
          <Drawing widget={widget} data={data.data} open={open} />
        ) : (
          <Still>
            <Drawing widget={widget} data={data.data} open={open} />
          </Still>
        )
      ) : data.error || !Drawing ? (
        <div role="alert" className="stack tight">
          <p>{t.widgets.notShown}</p>
          <div>
            <Button busy={data.isFetching} onClick={() => void data.refetch()}>
              {t.common.retry}
            </Button>
          </div>
        </div>
      ) : (
        <Loading />
      )}
    </section>
  );
}
