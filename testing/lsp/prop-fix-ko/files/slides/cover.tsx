import { Slide, TextBox, Title } from "@typeslides/components";

export default function Cover() {
  return (
    <Slide layout="title-content" key="cover">
      <Title>SlideGlance 2 분기 보고</Title>
      <TextBox fram={{ x: "2cm", y: "6cm", width: "10cm", height: "2cm" }}>요약</TextBox>
    </Slide>
  );
}
