/** Links and moves between the addresses of the CRM. */
import type { ReactNode } from "react";
import { Link, Navigate, useLocation } from "react-router";
import { Leave, relayed } from "./relay.tsx";
import { tenantOrigin, usePlace } from "./site.ts";

/** Link to a page of the general address, from anywhere. */
export function GeneralLink({
  page,
  label,
  className,
  children,
}: {
  page: string;
  label?: string;
  className?: string;
  children: ReactNode;
}) {
  const place = usePlace();
  const look = { className, "aria-label": label };
  return place.slug && place.site.general ? (
    <a {...look} href={relayed(place.site.general, page, place)}>
      {children}
    </a>
  ) : (
    <Link {...look} to={page}>
      {children}
    </Link>
  );
}

/** From `/norelia/…` to the same page at the address of the tenant. */
export function ToOwnAddress({ slug }: { slug: string }) {
  const { site } = usePlace();
  const { pathname, search } = useLocation();
  const origin = tenantOrigin(site, slug);
  if (!origin || !/^[a-z0-9-]+$/.test(slug)) return <Navigate to="/" replace />;
  return <Leave origin={origin} page={(pathname.slice(slug.length + 1) || "/") + search} />;
}

/** From a former address of a tenant to the same page at the current one. */
export function Moved({ from, to }: { from: string; to: string }) {
  const place = usePlace();
  const { pathname, search } = useLocation();
  if (!place.slug) {
    return <Navigate to={`/${to}${pathname.slice(from.length + 1)}${search}`} replace />;
  }
  const origin = tenantOrigin(place.site, to);
  return origin && <Leave origin={origin} page={pathname + search} />;
}
