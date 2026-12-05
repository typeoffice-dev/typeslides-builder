// extended-charts/sunburst-3: chartex-sunburst.pptx slide 3 (testing/corpus/decks/first-product), written as ExtendedChart on layout check-tall, moved down by 8 px
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { ChartData, ChartStyle, ColorStyle, Data, ExtendedChart, NumericDimension, NumericLevel, NumericValue, StringDimension, StringLevel, StringValue } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="extended-charts/sunburst-3"
    title="Sunburst, uneven depth"
    lookAt="the hierarchy of uneven depth: 2024 in the inner ring, then Q1, Q2 and H2, then the months under Q1 and Q2 beside Q3 and Q4, all in one colour"
    layout="check-tall"
  >
    <AlternateContent>
      <Choice namespaces={{ cx1: "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" }} requires="cx1">
        <ExtendedChart name="Chart 2" frame={moved({ x: 457200, y: 457200, width: 11277600, height: 5943600 }, 0, 76200)} chart={{ plotArea: { plotAreaRegion: { series: [{ dataId: { val: 0 }, dataLabels: { pos: "ctr", visibility: { categoryName: true, seriesName: false, value: false } }, layoutId: "sunburst", tx: { txData: { v: ["Value"] } } }] } } }}>
          <ChartData>
            <Data id={0}>
              <StringDimension type="cat">
                <StringLevel ptCount={7}>
                  <StringValue idx={0}>
                    {"Jan"}
                  </StringValue>
                  <StringValue idx={1}>
                    {"Feb"}
                  </StringValue>
                  <StringValue idx={2}>
                    {"Mar"}
                  </StringValue>
                  <StringValue idx={3}>
                    {"Apr"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"May"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"Q4"}
                  </StringValue>
                </StringLevel>
                <StringLevel ptCount={7}>
                  <StringValue idx={0}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={1}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={2}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={3}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"H2"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"H2"}
                  </StringValue>
                </StringLevel>
                <StringLevel ptCount={7}>
                  <StringValue idx={0}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={1}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={2}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={3}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"2024"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"2024"}
                  </StringValue>
                </StringLevel>
              </StringDimension>
              <NumericDimension type="size">
                <NumericLevel formatCode="General" ptCount={7}>
                  <NumericValue idx={0}>
                    {"10"}
                  </NumericValue>
                  <NumericValue idx={1}>
                    {"12"}
                  </NumericValue>
                  <NumericValue idx={2}>
                    {"8"}
                  </NumericValue>
                  <NumericValue idx={3}>
                    {"15"}
                  </NumericValue>
                  <NumericValue idx={4}>
                    {"9"}
                  </NumericValue>
                  <NumericValue idx={5}>
                    {"30"}
                  </NumericValue>
                  <NumericValue idx={6}>
                    {"25"}
                  </NumericValue>
                </NumericLevel>
              </NumericDimension>
            </Data>
          </ChartData>
          <ChartStyle axisTitle={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} categoryAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 } } }} chartArea={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 }, solidFill: { schemeClr: { val: "bg1" } } } }} dataLabel={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataLabelCallout={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataPoint={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { solidFill: { schemeClr: { val: "lt1" } }, w: 9525 }, solidFill: { schemeClr: { val: "phClr" } } } }} dataPoint3D={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { val: "phClr" } } } }} dataPointLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { cap: "rnd", round: true, solidFill: { schemeClr: { val: "phClr" } }, w: 28575 } } }} dataPointMarker={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { solidFill: { schemeClr: { val: "lt1" } }, w: 9525 }, solidFill: { schemeClr: { val: "phClr" } } } }} dataPointMarkerLayout={{ size: 5, symbol: "circle" }} dataPointWireframe={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataTable={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} downBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "dk1" } } } }} dropLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} errorBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} floor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} gridlineMajor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 } } }} gridlineMinor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} hiLoLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} id={395} leaderLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} legend={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} plotArea={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} plotArea3D={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} seriesAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} seriesLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} title={{ defRPr: { sz: 1400 }, effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} trendline={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} trendlineLabel={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} upBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { val: "lt1" } } } }} valueAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} wall={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} />
          <ColorStyle id={10} meth="cycle" schemeClr={[{ val: "accent1" }, { val: "accent2" }, { val: "accent3" }, { val: "accent4" }, { val: "accent5" }, { val: "accent6" }]} variation={[true]} />
        </ExtendedChart>
      </Choice>
      <Fallback />
    </AlternateContent>
  </CheckSlide>
);
