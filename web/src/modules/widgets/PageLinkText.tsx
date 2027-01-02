import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";

/** What is seen of a link to a page. */
export const PageLinkText = ({ name }: { name: string }) => (
  <>
    <IconTile icon="page" color="purple" />
    <span className="grow">{name}</span>
    <Icon name="right" size={18} />
  </>
);
