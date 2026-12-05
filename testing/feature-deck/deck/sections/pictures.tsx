// Section pictures: Pictures. One slide per file under sections/pictures/, listed here in deck order.
import type { DeckSection } from "../section";
import stretchFade from "./pictures/stretch-fade";
import geometry from "./pictures/geometry";
import blipTransform from "./pictures/blip-transform";
import svgViewbox from "./pictures/svg-viewbox";
import metafile from "./pictures/metafile";
import alphaEffects from "./pictures/alpha-effects";

const section: DeckSection = {
  name: "Pictures",
  slides: [
    stretchFade,
    geometry,
    blipTransform,
    svgViewbox,
    metafile,
    alphaEffects,
  ],
};

export default section;
