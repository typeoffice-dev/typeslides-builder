import { SmartArt, Slide, Title } from "@typeslides/components";
import { PlanComment } from "./plan-comment";

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <Title>다음 분기 계획</Title>
      <SmartArt
        key="steps"
        frame={{ x: "1.27cm", y: "4.45cm", width: "20cm", height: "6cm" }}
        layout="process"
        descr="분기 계획의 단계"
        items={["시장 조사", { text: "제품 개선", items: ["품질", "가격"] }, "출시"]}
      />
      <SmartArt
        key="loop"
        frame={{ x: "22cm", y: "4.45cm", width: "10.6cm", height: "10.6cm" }}
        layout="cycle"
        descr="계획과 개선의 순환"
        colors="accent2"
        items={["계획", "실행", "점검", "개선"]}
      />
      <PlanComment />
    </Slide>
  );
}
