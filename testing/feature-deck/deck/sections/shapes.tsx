// Section shapes: Shapes and outlines. One slide per file under sections/shapes/, listed here in deck order.
import type { DeckSection } from "../section";
import presets from "./shapes/presets";
import showcase from "./shapes/showcase";
import customGeometry from "./shapes/custom-geometry";
import pathFillModes from "./shapes/path-fill-modes";
import connectors from "./shapes/connectors";
import customDashes from "./shapes/custom-dashes";
import insetLines from "./shapes/inset-lines";
import insetLinesTwo from "./shapes/inset-lines-2";
import rotated from "./shapes/rotated";
import linkRotatingShadow from "./shapes/link-rotating-shadow";

const section: DeckSection = {
  name: "Shapes and outlines",
  slides: [
    presets,
    showcase,
    customGeometry,
    pathFillModes,
    connectors,
    customDashes,
    insetLines,
    insetLinesTwo,
    rotated,
    linkRotatingShadow,
  ],
};

export default section;
