// Section text-effects: Text effects. One slide per file under sections/text-effects/, listed here in deck order.
import type { DeckSection } from "../section";
import runShadows from "./text-effects/run-shadows";
import underlineStyles from "./text-effects/underline-styles";
import outlinedGlyphs from "./text-effects/outlined-glyphs";
import glowOutline from "./text-effects/glow-outline";
import gradientRuns from "./text-effects/gradient-runs";

const section: DeckSection = {
  name: "Text effects",
  slides: [
    runShadows,
    underlineStyles,
    outlinedGlyphs,
    glowOutline,
    gradientRuns,
  ],
};

export default section;
