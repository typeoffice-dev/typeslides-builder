// math/omml-structures: equations slide 1, moved down by 114 px, without the Refused box (a fraction with no denominator, which neither PowerPoint nor TypeSlides draws and typeslides export cannot write)
import { P, Shape } from "@typeslides/components";
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { D, F, M, MR, MText, M_R, Nary, OMath, OMathArg, OMathPara, Rad } from "@typeslides/components/primitives/math";
import { TextBody, TextMath } from "@typeslides/components/primitives/text";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="math/omml-structures"
    title="Equation structures"
    lookAt="fractions, scripts, radicals, n-ary and delimiters"
  >
    <Shape name="Fraction" frame={moved({ x: 571500, y: 381000, width: 3619500, height: 1047750 }, 0, 1085850)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <F>
                    <OMathArg>
                      <M_R>
                        <MText>
                          {"a"}
                        </MText>
                      </M_R>
                      <M_R>
                        <MText>
                          {"+"}
                        </MText>
                      </M_R>
                      <M_R>
                        <MText>
                          {"b"}
                        </MText>
                      </M_R>
                    </OMathArg>
                    <OMathArg>
                      <M_R>
                        <MText>
                          {"2"}
                        </MText>
                      </M_R>
                    </OMathArg>
                  </F>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "(a + b) / 2" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
    <Shape name="Radical" frame={moved({ x: 4953000, y: 381000, width: 3619500, height: 1047750 }, 0, 1085850)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <Rad>
                    <OMathArg>
                      <M_R>
                        <MText>
                          {"3"}
                        </MText>
                      </M_R>
                    </OMathArg>
                    <OMathArg>
                      <M_R>
                        <MText>
                          {"x"}
                        </MText>
                      </M_R>
                      <M_R>
                        <MText>
                          {"+"}
                        </MText>
                      </M_R>
                      <M_R>
                        <MText>
                          {"1"}
                        </MText>
                      </M_R>
                    </OMathArg>
                  </Rad>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "cbrt(x + 1)" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
    <Shape name="Summation" frame={moved({ x: 571500, y: 1714500, width: 3619500, height: 1428750 }, 0, 1085850)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMathPara>
                  <OMath>
                    <Nary naryPr={{ chr: { val: "∑" }, grow: { val: true }, limLoc: { val: "undOvr" } }}>
                      <OMathArg>
                        <M_R>
                          <MText>
                            {"i=1"}
                          </MText>
                        </M_R>
                      </OMathArg>
                      <OMathArg>
                        <M_R>
                          <MText>
                            {"n"}
                          </MText>
                        </M_R>
                      </OMathArg>
                      <OMathArg>
                        <M_R>
                          <MText>
                            {"i"}
                          </MText>
                        </M_R>
                      </OMathArg>
                    </Nary>
                  </OMath>
                </OMathPara>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "sum i=1..n of i" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
    <Shape name="Matrix" frame={moved({ x: 4953000, y: 1714500, width: 3619500, height: 1428750 }, 0, 1085850)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }}>
      <TextBody bodyPr={{ bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }} lstStyle={true}>
        <P pPr={{ algn: "ctr" }}>
          <AlternateContent>
            <Choice requires="a14">
              <TextMath>
                <OMath>
                  <D>
                    <OMathArg>
                      <M mPr={{ mcs: { mc: [{ mcPr: { count: { val: 2 }, mcJc: { val: "center" } } }] } }}>
                        <MR>
                          <OMathArg>
                            <M_R>
                              <MText>
                                {"1"}
                              </MText>
                            </M_R>
                          </OMathArg>
                          <OMathArg>
                            <M_R>
                              <MText>
                                {"2"}
                              </MText>
                            </M_R>
                          </OMathArg>
                        </MR>
                        <MR>
                          <OMathArg>
                            <M_R>
                              <MText>
                                {"3"}
                              </MText>
                            </M_R>
                          </OMathArg>
                          <OMathArg>
                            <M_R>
                              <MText>
                                {"4"}
                              </MText>
                            </M_R>
                          </OMathArg>
                        </MR>
                      </M>
                    </OMathArg>
                  </D>
                </OMath>
              </TextMath>
            </Choice>
            <Fallback r={[{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "((1, 2), (3, 4))" }]} />
          </AlternateContent>
        </P>
      </TextBody>
    </Shape>
  </CheckSlide>
);
