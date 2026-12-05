// Section tables: Tables. One slide per file under sections/tables/, listed here in deck order.
import type { DeckSection } from "../section";
import styles from "./tables/styles";
import stylesTwo from "./tables/styles-2";
import stylesThree from "./tables/styles-3";
import stylesFour from "./tables/styles-4";
import styledItalic from "./tables/styled-italic";
import merging from "./tables/merging";
import rotatedCells from "./tables/rotated-cells";
import centredCells from "./tables/centred-cells";
import cellBevel from "./tables/cell-bevel";
import rowHeightsLinks from "./tables/row-heights-links";
import { tableStyles } from "./tables/table-styles";

const section: DeckSection = {
  name: "Tables",
  slides: [
    styles,
    stylesTwo,
    stylesThree,
    stylesFour,
    styledItalic,
    merging,
    rotatedCells,
    centredCells,
    cellBevel,
    rowHeightsLinks,
  ],
  tableStyles,
};

export default section;
