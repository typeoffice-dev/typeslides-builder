import { Slide, TextBox, Title } from "@typeslides/components";

export default function Cover() {
  return (
    <Slide layout="title-content" key="cover">
      <Title>SlideGlance 2 분기 보고</Title>
      <Text/*|*/Box frame={{ x: "2cm", y: "6cm", width: "6cm", height: "2cm" }}>
        분기 매출은 지난 분기보다 늘었고, 신규 고객이 처음으로 기존 고객보다 많았습니다.
      </TextBox>
    </Slide>
  );
}
