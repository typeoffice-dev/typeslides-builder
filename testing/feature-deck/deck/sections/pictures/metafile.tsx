// pictures/metafile: vector-metafile slide 1, moved by 160 px right and 34 px down
import { Picture } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/metafile"
    title="EMF picture"
    lookAt="the metafile's hairline pens and its frame"
  >
    <Picture name="Vector metafile" frame={moved({ x: 1143000, y: 1143000, width: 3810000, height: 2286000 }, 1524000, 323850)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-vector-metafile.emf" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
  </CheckSlide>
);
