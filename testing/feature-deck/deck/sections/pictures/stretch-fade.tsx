// pictures/stretch-fade: writer/06_images slide 1, moved by 160 px right and 32 px down
import { Picture } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/stretch-fade"
    title="Stretched and faded pictures"
    lookAt="a stretched picture, one with an outer shadow, one turned and linked, one at 60% opacity"
  >
    <Picture frame={moved({ x: 457200, y: 1371600, width: 2743200, height: 1828800 }, 1524000, 304800)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-image1.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: { picLocks: { noChangeAspect: true } } }} />
    <Picture frame={moved({ x: 3657600, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 304800)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-image1.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: { picLocks: { noChangeAspect: true } } }} spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 101600, dir: 2700000, dist: 38100, rotWithShape: false, srgbClr: { alpha: [{ val: 40000 }], val: "000000" } } } }} />
    <Picture frame={moved({ x: 6400800, y: 1371600, width: 1828800, height: 1828800, rotation: 900000 }, 1524000, 304800)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-image1.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: { picLocks: { noChangeAspect: true } }, cNvPr: { hlinkClick: { rId: "https://example.com" } } }} />
    <Picture frame={moved({ x: 1828800, y: 3657600, width: 5486400, height: 1371600 }, 1524000, 304800)} geometry="rect" blipFill={{ blip: { alphaModFix: [{ amt: 60000 }], rEmbed: "media/pictures-image1.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: { picLocks: { noChangeAspect: true } } }} />
  </CheckSlide>
);
