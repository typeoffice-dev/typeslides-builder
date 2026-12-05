import { BulletList, DataTable, DateTime, Footer, Slide, SlideNumber, Title } from "@typeslides/components";

export default function Summary() {
  return (
    <Slide layout="title-content" key="summary">
      <Title>요약</Title>
      <BulletList
        key="points"
        frame={{ x: "1.27cm", y: "4.45cm", width: "12cm", height: "8cm" }}
        items={["매출 12% 증가", { text: "신규 고객", items: ["국내 40곳", "해외 12곳"] }, "재고 회전 개선"]}
      />
      <DataTable
        key="table"
        descr="분기별 제품 매출 표"
        frame={{ x: "14.5cm", y: "4.45cm", width: "18cm", height: "5cm" }}
        columns={["6cm", "6cm", "6cm"]}
        rows={[
          ["구분", { text: "상반기", colSpan: 2 }],
          [{ text: "제품 A", rowSpan: 2 }, "12", "15"],
          ["18", "21"],
          ["합계", "30", 36],
        ]}
      />
      <DateTime key="date" />
      <Footer key="footer">분기 실적 보고</Footer>
      <SlideNumber key="number" />
    </Slide>
  );
}
