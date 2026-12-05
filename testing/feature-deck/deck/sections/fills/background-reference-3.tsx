// fills/background-reference-3: background-reference slide 3: no shapes, the background by reference to fill style 2
import { CheckSlide } from "../../check";

export default (
  <CheckSlide
    id="fills/background-reference-3"
    title="Background by reference 3"
    lookAt="p:bgRef idx 2, the theme's second fill style (not a background fill), in accent3"
    cSld={{ bg: { bgRef: { idx: 2, schemeClr: { val: "accent3" } } } }}
  />
);
