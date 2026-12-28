import { useQuery } from "@tanstack/react-query";
import type { AddressTest } from "../api/types/AddressTest.ts";
import type { TenantAddress as Address } from "../api/types/TenantAddress.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote, Labeled } from "../ui/controls.tsx";
import { useTenant } from "./tenant.ts";

/** Address of the tenant under the common host, used or not yet. For its administrators. */
export function TenantAddress() {
  const { tenant, api } = useTenant();
  const address = useQuery({
    // It follows the short name.
    queryKey: ["tenant-address", tenant.id, tenant.slug],
    queryFn: () => api<Address>("GET", "/tenant/address"),
  });
  if (!address.data) return <ErrorNote error={address.error} />;
  // The outcome is that of the address shown.
  return <Tested key={address.data.url} address={address.data} />;
}

function Tested({ address: { url, in_use } }: { address: Address }) {
  const { api } = useTenant();
  const test = useAction({
    mutationFn: () => api<AddressTest>("POST", "/tenant/address/test"),
  });
  const obstacle = test.data?.obstacle;
  return (
    <>
      <Labeled
        label={t.core.ownAddress}
        help={!url ? t.core.noOwnAddress : in_use ? undefined : t.core.ownAddressWaiting}
      >
        {(attributes) => (
          <span className="reach-row">
            <input {...attributes} readOnly value={url ?? ""} />
            <Button idle={!url} busy={test.isPending} onClick={() => test.mutate()}>
              {t.core.testAddress}
            </Button>
          </span>
        )}
      </Labeled>
      <ErrorNote error={test.error} />
      {test.isSuccess && (
        <output className={`banner ${obstacle ? "warm" : "good"}`}>
          {obstacle ? t.core.addressObstacles[obstacle] : t.core.addressLeadsHere}
        </output>
      )}
    </>
  );
}
