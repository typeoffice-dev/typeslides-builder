// ChartCommentary: a wide chart and the points it supports.
import { LineChart, Slide } from "@typeslides/components";
import { ChartCommentary } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="chart-commentary">
      <ChartCommentary design="wide" title="Visits rose after the redesign" points={["The redesign shipped in March", "Visits held after the launch week", "Mobile drove most of the rise"]}>
        <LineChart descr="Visits by month" categories={["Jan", "Feb", "Mar", "Apr", "May"]} series={[{ name: "Visits", values: [120, 118, 160, 172, 181] }]} />
      </ChartCommentary>
    </Slide>
  );
}
