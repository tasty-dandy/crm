import { useState } from "react";
import { useLocation, useNavigate, useParams } from "react-router";
import type { ServiceCategories } from "../../../api/types/ServiceCategories.ts";
import type { ServiceCategory } from "../../../api/types/ServiceCategory.ts";
import { useTenant } from "../../../core/tenant.ts";
import { Uses } from "../../../core/Uses.tsx";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import {
  Button,
  LoadFailure,
  Loading,
  LOCK_NOTE,
  Opener,
  usePageTitle,
} from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { useFieldLock } from "../../schemas/objects/Grid.tsx";
import { lastModule } from "../../schemas/objects/lastModule.ts";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { type Building, useBuilding } from "../../widgets/arrange/queries.ts";
import { CATEGORIES_PATH, categoryPath, NEW_CATEGORY, newCategoryPath } from "../address.ts";
import { DeleteCategory, NewCategory, RenameCategory } from "./CategoryDialogs.tsx";
import { useCategories } from "./queries.ts";
import "../../widgets/build/build.css";
import { useDeleting } from "../../schemas/objects/scope.ts";

/**
 * What the contracts are for, one list for the whole company. The address tells what is open
 * above it: a new one, or one to rename.
 */
export function CategoriesPage() {
  const { data, error, refetch } = useBuilding();
  const categories = useCategories();
  usePageTitle(t.categories.title);
  if (!data || !categories.data) {
    const failed = error ?? categories.error;
    const again = () => void Promise.all([refetch(), categories.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  return <List data={data} all={categories.data} />;
}

function List({ data, all }: { data: Building; all: ServiceCategories }) {
  const texts = t.categories;
  const { tenant, path } = useTenant();
  const { id } = useParams();
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const lock = useFieldLock();
  const [asked, setAsked] = useState<string | null>(null);
  /** From the list on the left: the one of the address. */
  const [asksDelete, setAsksDelete] = useDeleting();
  const { categories, add } = all;
  const open = categories.find((one) => one.id === id);
  // As the list says now: what kept it may be gone since someone asked.
  const deleting = categories.find((one) => one.id === (asksDelete ? id : asked));
  const close = () => void navigate(path(CATEGORIES_PATH));
  const answered = () => {
    setAsked(null);
    if (!asksDelete) return;
    setAsksDelete(false);
    close();
  };
  const create = (
    <Button
      primary
      locked={add.off !== null}
      onClick={() => void navigate(path(newCategoryPath))}
    >
      <Icon name="plus" /> {ownName(add.names)}
    </Button>
  );
  return (
    <Layout
      side={
        <ModuleSide
          structure={data.structure}
          modules={data.modules}
          // They are of no module: the one where someone was stays beside them.
          module={lastModule(tenant.id, data)}
        />
      }
      path={pathname}
    >
      <div className="building stack">
        {lock && (
          <p id={LOCK_NOTE} className="banner warm">
            <span>{lock}</span>
          </p>
        )}
        <div className="row apart">
          <h2>{texts.title}</h2>
          {categories.length > 0 && create}
        </div>
        {categories.length === 0 ? (
          <div className="card centered">
            <h3>{texts.none}</h3>
            <p className="muted">{texts.intro}</p>
            {create}
          </div>
        ) : (
          <>
            <p className="muted">{texts.intro}</p>
            <div className="card">
              <table aria-label={texts.title}>
                <thead>
                  <tr>
                    <th scope="col">{t.common.name}</th>
                    <th scope="col">{t.objects.key}</th>
                    <th scope="col">{t.contracts.title}</th>
                    <th scope="col">
                      <span className="visually-hidden">{texts.actions}</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {categories
                    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture))
                    .map((category) => (
                      <Line
                        key={category.id}
                        category={category}
                        onDelete={() => setAsked(category.id)}
                      />
                    ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </div>
      {id === NEW_CATEGORY && !add.off && <NewCategory action={add} onClose={close} onDone={close} />}
      {open && !asksDelete && !open.rename.off && (
        <RenameCategory key={open.id} category={open} onClose={close} onDone={close} />
      )}
      {deleting && (
        <DeleteCategory
          category={deleting}
          onClose={answered}
          onDone={answered}
        />
      )}
    </Layout>
  );
}

function Line({ category, onDelete }: { category: ServiceCategory; onDelete: () => void }) {
  const { path } = useTenant();
  const { id, key, labels, used_by, rename, delete: remove } = category;
  // Why a category stays is told when someone asks for it to go: its contracts are named.
  const locked = remove.off !== null && remove.off.reason !== "setting_used";
  return (
    <tr className={rename.off ? undefined : "opens"}>
      <th scope="row">
        {rename.off ? named(labels) : <Opener to={path(categoryPath(id))}>{named(labels)}</Opener>}
      </th>
      <td>
        <code>{key}</code>
      </td>
      <td>
        {used_by.length > 0 ? (
          <Uses uses={used_by} />
        ) : (
          <span className="muted">{t.categories.noContract}</span>
        )}
      </td>
      <td className="actions">
        <Button danger locked={locked} onClick={onDelete}>
          {ownName(remove.names)}
        </Button>
      </td>
    </tr>
  );
}
