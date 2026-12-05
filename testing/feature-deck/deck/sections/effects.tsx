// Section effects: Shape effects and 3-D. One slide per file under sections/effects/, listed here in deck order.
import type { DeckSection } from "../section";
import outerShadows from "./effects/outer-shadows";
import shadowTransform from "./effects/shadow-transform";
import softEdgesShapes from "./effects/soft-edges-shapes";
import softEdgesMixed from "./effects/soft-edges-mixed";
import transform from "./effects/transform";
import threeD from "./effects/three-d";
import cubeCamera from "./effects/cube-camera";
import bevelPatternGlow from "./effects/bevel-pattern-glow";
import sourcePixel from "./effects/source-pixel";

const section: DeckSection = {
  name: "Shape effects and 3-D",
  slides: [
    outerShadows,
    shadowTransform,
    softEdgesShapes,
    softEdgesMixed,
    transform,
    threeD,
    cubeCamera,
    bevelPatternGlow,
    sourcePixel,
  ],
};

export default section;
