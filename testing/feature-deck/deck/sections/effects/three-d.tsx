// effects/three-d: three-d slide 1, moved down by 104 px, so the extrusion above the second box clears the look-at line
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/three-d"
    title="Bevels and extrusions"
    lookAt="bevel bands, extrusion sides under oblique cameras, a contour, a camera turn"
  >
    <Shape name="Bevel only" frame={moved({ x: 571500, y: 571500, width: 1714500, height: 1238250 }, 0, 990600)} geometry="roundRect" fill="#4472C4" spPr={{ scene3d: { camera: { prst: "orthographicFront" }, lightRig: { dir: "tl", rig: "threePt" } }, sp3d: { bevelT: { h: 152400, prst: "circle", w: 152400 }, prstMaterial: "metal" } }} />
    <Shape name="Depth only" frame={moved({ x: 2857500, y: 571500, width: 1714500, height: 1238250 }, 0, 990600)} geometry="roundRect" fill="#70AD47" spPr={{ scene3d: { camera: { prst: "obliqueTopLeft" }, lightRig: { dir: "t", rig: "harsh" } }, sp3d: { extrusionClr: { srgbClr: { val: "2F5597" } }, extrusionH: 457200 } }} />
    <Shape name="Bevel and depth" frame={moved({ x: 571500, y: 2476500, width: 1714500, height: 1238250 }, 0, 990600)} geometry="roundRect" fill="#ED7D31" spPr={{ scene3d: { camera: { prst: "obliqueTopLeft" }, lightRig: { dir: "t", rig: "harsh" } }, sp3d: { bevelT: { h: 114300, prst: "angle", w: 114300 }, contourClr: { srgbClr: { val: "1F3864" } }, contourW: 12700, extrusionH: 304800, prstMaterial: "warmMatte" } }} />
    <Shape name="Camera rotation" frame={moved({ x: 2857500, y: 2476500, width: 1714500, height: 1238250 }, 0, 990600)} geometry="roundRect" fill="#A5A5A5" spPr={{ scene3d: { camera: { prst: "orthographicFront", rot: { lat: 1200000, lon: 2400000, rev: 0 } }, lightRig: { dir: "br", rig: "soft" } }, sp3d: { bevelT: { h: 152400, prst: "circle", w: 152400 }, prstMaterial: "metal" } }} />
  </CheckSlide>
);
