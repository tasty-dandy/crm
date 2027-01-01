import type { EventObject } from "../api/types/EventObject.ts";
import type { WebhookExposed } from "../api/types/WebhookExposed.ts";
import type { Names } from "../api/types/Names.ts";

/** Without case nor accents. */
export const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();

/** The objects that bear a name, whole, and the others with the events that do. */
export function searched(
  objects: EventObject[],
  search: string,
  nameOf: (names: Names) => string,
): EventObject[] {
  const bears = ({ name, names }: { name: string; names: Names }) =>
    name.includes(search) || plain(nameOf(names)).includes(search);
  return objects
    .map((object) => (bears(object) ? object : { ...object, events: object.events.filter(bears) }))
    .filter((object) => object.events.length > 0);
}

/** The same for the webhook services, with the methods that they expose. */
export function searchedMethods(services: WebhookExposed[], search: string): WebhookExposed[] {
  return services
    .map((service) => {
      if (plain(service.name).includes(search)) return service;
      const methods = service.contract.methods.filter(({ name }) => plain(name).includes(search));
      return { ...service, contract: { ...service.contract, methods } };
    })
    .filter(({ contract }) => contract.methods.length > 0);
}

/** As the server names the event of a method. */
export const kindOf = (
  { contract_key, contract_version }: Pick<WebhookExposed, "contract_key" | "contract_version">,
  method: string,
) => `incoming.${contract_key}/${contract_version}/${method}`;
