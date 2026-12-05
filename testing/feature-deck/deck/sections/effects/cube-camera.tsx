// effects/cube-camera: writer-26 slide 2 without its title box, moved down by 42 px so the cube drawn above its frame clears the look-at line; the fixture's F0F2F5 background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/cube-camera"
    title="A cube under its camera"
    lookAt="the cube preset drawn without extrusion"
    background="#F0F2F5"
  >
    <Shape frame={moved({ x: 2286000, y: 1371600, width: 4572000, height: 2743200 }, 0, 400050)} geometry="cube" fill="#4472C4" spPr={{ scene3d: { backdrop: { anchor: { x: 0, y: 0, z: 0 }, norm: { dx: 0, dy: 0, dz: 1 }, up: { dx: 0, dy: 1, dz: 0 } }, camera: { prst: "isometricTopUp", rot: { lat: 1200000, lon: 19800000, rev: 0 } }, lightRig: { dir: "t", rig: "threePt" } }, sp3d: { bevelT: { h: 76200, prst: "circle", w: 76200 }, extrusionClr: { srgbClr: { val: "2E4057" } }, extrusionH: 228600 } }} />
  </CheckSlide>
);
