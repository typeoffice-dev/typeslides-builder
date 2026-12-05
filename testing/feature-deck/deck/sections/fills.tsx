// Section fills: Fills, colour and backgrounds. One slide per file under sections/fills/, listed here in deck order.
import type { DeckSection } from "../section";
import patterns from "./fills/patterns";
import gradientsLinear from "./fills/gradients-linear";
import gradientsPath from "./fills/gradients-path";
import themeColours from "./fills/theme-colours";
import colourTransforms from "./fills/colour-transforms";
import rotation from "./fills/rotation";
import backgroundSolid from "./fills/background-solid";
import backgroundSolidTwo from "./fills/background-solid-2";
import backgroundBlue from "./fills/background-blue";
import backgroundPicture from "./fills/background-picture";
import backgroundPictureTwo from "./fills/background-picture-2";
import backgroundWarm from "./fills/background-warm";
import backgroundReferenceOne from "./fills/background-reference-1";
import backgroundReferenceTwo from "./fills/background-reference-2";
import backgroundReferenceThree from "./fills/background-reference-3";

const section: DeckSection = {
  name: "Fills, colour and backgrounds",
  slides: [
    patterns,
    gradientsLinear,
    gradientsPath,
    themeColours,
    colourTransforms,
    rotation,
    backgroundSolid,
    backgroundSolidTwo,
    backgroundBlue,
    backgroundPicture,
    backgroundPictureTwo,
    backgroundWarm,
    backgroundReferenceOne,
    backgroundReferenceTwo,
    backgroundReferenceThree,
  ],
};

export default section;
