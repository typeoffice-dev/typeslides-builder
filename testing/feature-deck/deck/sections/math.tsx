// Section math: Equations. One slide per file under sections/math/, listed here in deck order.
import type { DeckSection } from "../section";
import ommlStructures from "./math/omml-structures";
import equationWrap from "./math/equation-wrap";
import latexEquations from "./math/latex-equations";
import inlineEquations from "./math/inline-equations";

const section: DeckSection = {
  name: "Equations",
  slides: [
    ommlStructures,
    equationWrap,
    latexEquations,
    inlineEquations,
  ],
};

export default section;
