import { BarChart, PieChart, Slide, Title } from "@typeslides/components";

const quarters = ["1분기", "2분기", "3분기", "4분기"];

export default function Charts() {
  return (
    <Slide layout="title-content" key="charts">
      <Title>분기별 매출</Title>
      <BarChart
        key="revenue"
        descr="분기별 제품 매출 막대 차트"
        frame={{ x: "1.27cm", y: "4.45cm", width: "18cm", height: "12.6cm" }}
        title="제품별 매출(억 원)"
        categories={quarters}
        series={[
          { name: "제품 A", values: [12, 15, 18, 21], color: { scheme: "accent1" } },
          { name: "제품 B", values: [8, 9.5, 11, 10] },
        ]}
        dataLabels
      />
      <PieChart
        key="share"
        descr="국내와 해외 매출 비중 도넛 차트"
        frame={{ x: "20cm", y: "4.45cm", width: "12.6cm", height: "12.6cm" }}
        categories={["국내", "해외"]}
        series={[{ name: "비중", values: [64, 36] }]}
        doughnut
      />
    </Slide>
  );
}
