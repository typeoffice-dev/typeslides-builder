// fills/background-reference-2: background-reference slide 2: no shapes, the background by reference
import { CheckSlide } from "../../check";

export default (
  <CheckSlide
    id="fills/background-reference-2"
    title="Background by reference 2"
    lookAt="p:bgRef idx 1002, a gradient"
    cSld={{ bg: { bgRef: { idx: 1002, schemeClr: { val: "accent2" } } } }}
  />
);
