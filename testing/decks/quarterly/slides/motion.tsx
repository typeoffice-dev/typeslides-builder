import {
  Animate,
  Appear,
  Fade,
  FadeOut,
  FloatIn,
  FlyIn,
  Group,
  Picture,
  R,
  Shape,
  Slide,
  Split,
  TextBox,
  Title,
  Wipe,
  Zoom,
} from "@typeslides/components";

// One shape of each kind, and every preset effect, start and direction the library
// writes. PowerPoint's own save of this slide is testing/powerpoint-probes/effects/
// expected-motion.xml, which the deck test compares with.
export default function Motion() {
  return (
    <Slide layout="title-content" key="motion">
      <Title key="title">진행 순서</Title>
      <TextBox key="plain" frame={{ x: "1cm", y: "5cm", width: "8cm", height: "2cm" }}>채우기 없음</TextBox>
      <TextBox key="filled" frame={{ x: "10cm", y: "5cm", width: "8cm", height: "2cm" }} fill={{ scheme: "accent1" }}>
        <R color={{ scheme: "bg1" }}>채우기 있음</R>
      </TextBox>
      <Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} geometry="rect" fill={{ scheme: "accent2" }} descr="강조 상자" />
      <Picture key="logo" frame={{ x: "1cm", y: "9cm", width: "4cm", height: "4cm" }} src="img/logo.png" descr="SlideGlance 로고" />
      <Group key="pair" frame={{ x: "10cm", y: "9cm", width: "8cm", height: "4cm" }}>
        <Shape key="inner" frame={{ x: "10cm", y: "9cm", width: "4cm", height: "2cm" }} geometry="ellipse" fill={{ scheme: "accent3" }} descr="묶음 안의 타원" />
      </Group>
      <Animate>
        <Fade target="title" />
        <FlyIn target="plain" from="left" start="withPrevious" />
        <Wipe target="filled" from="top" start="afterPrevious" duration={1} />
        <Zoom target="box" />
        <Appear target="logo" start="afterPrevious" delay={0.25} />
        <Split target="plain" />
        <FloatIn target="filled" start="withPrevious" />
        <FlyIn target="title" from="right" />
        <Wipe target="plain" from="left" />
        <FadeOut target="title" />
      </Animate>
    </Slide>
  );
}
