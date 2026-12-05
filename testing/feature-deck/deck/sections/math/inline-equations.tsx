// math/inline-equations: writer-11 slide 2 without its title box, moved down by 10 px
import { P, Shape } from "@typeslides/components";
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { MText, M_R, OMath } from "@typeslides/components/primitives/math";
import { TextBody, TextMath } from "@typeslides/components/primitives/text";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="math/inline-equations"
    title="Inline equations"
    lookAt="an equation inside a sentence"
  >
    <Shape frame={moved({ x: 914400, y: 1371600, width: 7315200, height: 1097280 }, 0, 95250)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ anchor: "ctr" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <M_R aRPr={{ lang: "en-US", sz: 2000 }}>
                    <MText>
                      {"A"}
                    </MText>
                  </M_R>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { sz: 2000 }, t: "The area of a circle is A = πr²." }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
  </CheckSlide>
);
