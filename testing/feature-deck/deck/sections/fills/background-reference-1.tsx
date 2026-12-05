// fills/background-reference-1: background-reference slide 1: no shapes, the background by reference
import { CheckSlide } from "../../check";

export default (
  <CheckSlide
    id="fills/background-reference-1"
    title="Background by reference 1"
    lookAt="p:bgRef idx 1001 through the theme's first background fill"
    cSld={{ bg: { bgRef: { idx: 1001, schemeClr: { val: "accent1" } } } }}
    textColor="#FFFFFF"
  />
);
