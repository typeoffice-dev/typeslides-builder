// A section of the deck: its name and its slides in order. Each sections/<section>.tsx exports one.
import type { TypeSlidesNode, TableStyleProps } from "@typeslides/components";

export interface DeckSection {
  name: string;
  slides: TypeSlidesNode[];
  /** Table styles the section's tables name; the deck lists every section's in one table style list. */
  tableStyles?: TableStyleProps[];
}
