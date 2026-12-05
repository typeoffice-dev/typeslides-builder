// pictures/svg-viewbox: svg-picture-viewbox slide 1, moved by 160 px right and -6 px down
import { Picture } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/svg-viewbox"
    title="SVG pictures"
    lookAt="the blue SVG rectangle alone, the red parts outside its viewBox cut, on the whole frame and stretched with a 10% inset"
  >
    <Picture name="SVG whole frame" frame={moved({ x: 1524000, y: 1524000, width: 1905000, height: 952500 }, 1524000, -57150)} geometry="rect" blipFill={{ blip: { extLst: { ext: [{ svgBlip: { rEmbed: "media/pictures-overflow.svg" }, uri: "{96DAC541-7B7A-43D3-8B79-37D633B846F1}" }] }, rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="SVG stretched inset" frame={moved({ x: 5334000, y: 1524000, width: 1905000, height: 952500 }, 1524000, -57150)} geometry="rect" blipFill={{ blip: { extLst: { ext: [{ svgBlip: { rEmbed: "media/pictures-overflow.svg" }, uri: "{96DAC541-7B7A-43D3-8B79-37D633B846F1}" }] }, rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: { b: 10000, l: 10000, r: 10000, t: 10000 } } }} nvPicPr={{ cNvPicPr: true }} />
  </CheckSlide>
);
