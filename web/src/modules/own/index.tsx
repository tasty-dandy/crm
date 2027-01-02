import { type ComponentType, useMemo } from "react";
import { useParams } from "react-router";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { ScreenModule } from "../../core/module.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { named } from "../../i18n/names.ts";
import { plural } from "../../i18n/words.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { menuItemOf } from "../records/kind.ts";
import { MERGE } from "../records/merging/address.ts";
import { MergePage } from "../records/merging/MergePage.tsx";
import { ownObjectName } from "../schemas/keys.ts";
import { useOwnObjects } from "../schemas/queries.ts";
import { EditOwn } from "./EditOwn.tsx";
import { kindsOf, type OwnKind } from "./kind.ts";
import { NewOwn } from "./NewOwn.tsx";
import { OwnList } from "./OwnList.tsx";
import { OwnPage } from "./OwnPage.tsx";
import { useKinds } from "./queries.ts";
import { supplied, toldOf } from "./supplied.tsx";

/** A screen of the object in the address. */
function Of({ Page }: { Page: ComponentType<{ kind: OwnKind }> }) {
  const { module, object } = useParams();
  const { data, error, refetch } = useKinds();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const kind = data.find(({ path }) => path === `fiches/${module}/${object}`);
  // Nothing of an object stays on the screen when going to another one.
  return kind ? <Page key={kind.name} kind={kind} /> : <UnknownPage />;
}

const NONE: OwnObject[] = [];

/** The records of the objects that the tenant made: all have the same screens. */
export const own: ScreenModule = {
  // Only known once the tenant is.
  menu: () => [],
  supplied,
  useTenantPart: () => {
    const { data: objects = NONE, isPending } = useOwnObjects();
    return useMemo(() => {
      const known = kindsOf(objects);
      return {
        waiting: isPending,
        // Only the pages of a module are in the menu. Roles and the journal need these names.
        menu: () => known.map((kind) => ({ ...menuItemOf(kind), hidden: true })),
        successor: Object.fromEntries(
          objects.map((object) => [
            ownObjectName(object),
            (count: number) => plural(count, named(object.labels), named(object.plurals)),
          ]),
        ),
        told: Object.fromEntries(known.map((kind) => [kind.name, toldOf(kind)])),
        objects: Object.fromEntries(
          known.map(({ name, icon, color, path }) => [
            name,
            { icon, color, path: (id: string) => `${path}/${id}`, list: path },
          ]),
        ),
      };
    }, [objects, isPending]);
  },
  routes: [
    { path: "fiches/:module/:object", element: <Of Page={OwnList} /> },
    { path: "fiches/:module/:object/nouveau", element: <Of Page={NewOwn} /> },
    { path: "fiches/:module/:object/:id", element: <Of Page={OwnPage} /> },
    { path: "fiches/:module/:object/:id/modifier", element: <Of Page={EditOwn} /> },
    { path: `fiches/:module/:object/:id/${MERGE}`, element: <Of Page={MergePage} /> },
  ],
};
