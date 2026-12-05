// pictures/alpha-effects: drawingml slide 2, moved by 160 px right and 64 px down
import { Picture } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/alpha-effects"
    title="Picture alpha effects"
    lookAt="a plain picture beside alpha bi-level, colour replacement, hue and saturation, a red tint and a half-strength blue tint"
  >
    <Picture name="Plain" frame={moved({ x: 381000, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Alpha bi-level" frame={moved({ x: 1714500, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { alphaBiLevel: [{ thresh: 40000 }], rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Colour replacement" frame={moved({ x: 3048000, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { clrRepl: [{ srgbClr: { val: "C00000" } }], rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Hue and saturation" frame={moved({ x: 4381500, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { hsl: [{ hue: 7200000, lum: 10000, sat: 60000 }], rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Tint red" frame={moved({ x: 5715000, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-swatch.png", tint: [{ amt: 100000, hue: 0 }] }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Tint half blue" frame={moved({ x: 7048500, y: 857250, width: 1143000, height: 1143000 }, 1524000, 609600)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-swatch.png", tint: [{ amt: 50000, hue: 14400000 }] }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
  </CheckSlide>
);
