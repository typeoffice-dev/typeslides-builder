// pictures/blip-transform: transform-effect slide 2, moved by 160 px right and 14 px down
import { Picture } from "@typeslides/components";
import { Preserved } from "@typeslides/components/preserved";
import { Blip, BlipFillProperties } from "@typeslides/components/primitives/media";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/blip-transform"
    title="Picture transforms"
    lookAt="a plain picture beside four whose blip states a scale, a skew, an offset, and a scale in grey"
  >
    <Picture name="Plain" frame={moved({ x: 381000, y: 1333500, width: 1143000, height: 1143000 }, 1524000, 133350)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-swatch.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="Blip scale" frame={moved({ x: 1714500, y: 1333500, width: 1143000, height: 1143000 }, 1524000, 133350)} geometry="rect" nvPicPr={{ cNvPicPr: true }}>
      <BlipFillProperties stretch={{ fillRect: true }}>
        <Blip rEmbed="media/pictures-swatch.png">
          <Preserved src="preserved/pictures-blip-scale.xml" />
        </Blip>
      </BlipFillProperties>
    </Picture>
    <Picture name="Blip skew" frame={moved({ x: 3048000, y: 1333500, width: 1143000, height: 1143000 }, 1524000, 133350)} geometry="rect" nvPicPr={{ cNvPicPr: true }}>
      <BlipFillProperties stretch={{ fillRect: true }}>
        <Blip rEmbed="media/pictures-swatch.png">
          <Preserved src="preserved/pictures-blip-skew.xml" />
        </Blip>
      </BlipFillProperties>
    </Picture>
    <Picture name="Blip offset" frame={moved({ x: 4381500, y: 1333500, width: 1143000, height: 1143000 }, 1524000, 133350)} geometry="rect" nvPicPr={{ cNvPicPr: true }}>
      <BlipFillProperties stretch={{ fillRect: true }}>
        <Blip rEmbed="media/pictures-swatch.png">
          <Preserved src="preserved/pictures-blip-offset.xml" />
        </Blip>
      </BlipFillProperties>
    </Picture>
    <Picture name="Grey and scaled" frame={moved({ x: 5715000, y: 1333500, width: 1143000, height: 1143000 }, 1524000, 133350)} geometry="rect" nvPicPr={{ cNvPicPr: true }}>
      <BlipFillProperties stretch={{ fillRect: true }}>
        <Blip grayscl={[true]} rEmbed="media/pictures-swatch.png">
          <Preserved src="preserved/pictures-blip-grey-scaled.xml" />
        </Blip>
      </BlipFillProperties>
    </Picture>
  </CheckSlide>
);
