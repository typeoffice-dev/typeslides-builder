// Section masters: Masters and layouts. One slide per file under sections/masters/, listed here in deck order.
import type { DeckSection } from "../section";
import lightMaster from "./masters/light-master";
import darkMaster from "./masters/dark-master";

const section: DeckSection = {
  name: "Masters and layouts",
  slides: [
    lightMaster,
    darkMaster,
  ],
};

export default section;
