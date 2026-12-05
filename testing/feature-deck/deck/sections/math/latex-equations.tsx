// math/latex-equations: writer-11 slide 1 without its title box, moved down by 10 px
import { P, Shape } from "@typeslides/components";
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { MText, M_R, OMath } from "@typeslides/components/primitives/math";
import { TextBody, TextMath } from "@typeslides/components/primitives/text";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="math/latex-equations"
    title="Display equations"
    lookAt="glyph advances rounded to 1/8 pt"
  >
    <Shape frame={moved({ x: 914400, y: 1371600, width: 7315200, height: 1097280 }, 0, 95250)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ anchor: "ctr" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <M_R aRPr={{ lang: "en-US", sz: 2400 }}>
                    <MText>
                      {"x"}
                    </MText>
                  </M_R>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { sz: 2400 }, t: "x = (-b ± √(b² - 4ac)) / 2a" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
    <Shape frame={moved({ x: 914400, y: 2743200, width: 7315200, height: 1097280 }, 0, 95250)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ anchor: "ctr" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <M_R aRPr={{ lang: "en-US", sz: 2800 }}>
                    <MText>
                      {"e"}
                    </MText>
                  </M_R>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { sz: 2800 }, t: "e^(iπ) + 1 = 0" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
    <Shape frame={moved({ x: 914400, y: 3840480, width: 7315200, height: 1097280 }, 0, 95250)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ anchor: "ctr" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <M_R aRPr={{ lang: "en-US", sz: 2400 }}>
                    <MText>
                      {"Σ"}
                    </MText>
                  </M_R>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { sz: 2400 }, t: "Σ 1/n² = π²/6" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
  </CheckSlide>
);
