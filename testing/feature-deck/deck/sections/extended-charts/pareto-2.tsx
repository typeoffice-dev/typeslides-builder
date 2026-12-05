// extended-charts/pareto-2: chartex-pareto.pptx slide 2 (testing/corpus/decks/first-product), written as ExtendedChart on layout check-tall, moved down by 8 px
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { ChartData, ChartStyle, ColorStyle, CxChart, CxPlotArea, Data, ExtendedChart, NumericDimension, NumericLevel, NumericValue, PlotAreaRegion, Series, StringDimension, StringLevel, StringValue } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="extended-charts/pareto-2"
    title="Pareto from categories"
    lookAt="the category columns sorted largest first, the cumulative line and the legend at the top"
    layout="check-tall"
  >
    <AlternateContent>
      <Choice namespaces={{ cx1: "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" }} requires="cx1">
        <ExtendedChart name="Chart 2" frame={moved({ x: 457200, y: 457200, width: 11277600, height: 5943600 }, 0, 76200)}>
          <ChartData>
            <Data id={0}>
              <StringDimension type="cat">
                <StringLevel ptCount={12}>
                  <StringValue idx={0}>
                    {"Scratch"}
                  </StringValue>
                  <StringValue idx={1}>
                    {"Dent"}
                  </StringValue>
                  <StringValue idx={2}>
                    {"Crack"}
                  </StringValue>
                  <StringValue idx={3}>
                    {"Scratch"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"Stain"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"Dent"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"Scratch"}
                  </StringValue>
                  <StringValue idx={7}>
                    {"Chip"}
                  </StringValue>
                  <StringValue idx={8}>
                    {"Scratch"}
                  </StringValue>
                  <StringValue idx={9}>
                    {"Stain"}
                  </StringValue>
                  <StringValue idx={10}>
                    {"Dent"}
                  </StringValue>
                  <StringValue idx={11}>
                    {"Scratch"}
                  </StringValue>
                </StringLevel>
              </StringDimension>
              <NumericDimension type="val">
                <NumericLevel formatCode="General" ptCount={12}>
                  <NumericValue idx={0}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={1}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={2}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={3}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={4}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={5}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={6}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={7}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={8}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={9}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={10}>
                    {"1"}
                  </NumericValue>
                  <NumericValue idx={11}>
                    {"1"}
                  </NumericValue>
                </NumericLevel>
              </NumericDimension>
            </Data>
          </ChartData>
          <CxChart legend={{ align: "ctr", overlay: false, pos: "t" }}>
            <CxPlotArea axis={[{ catScaling: { gapWidth: "0" }, id: 0, tickLabels: true }, { id: 1, majorGridlines: true, tickLabels: true, valScaling: true }, { id: 2, tickLabels: true, units: { unit: "percentage" }, valScaling: { max: "1", min: "0" } }]}>
              <PlotAreaRegion>
                <Series axisId={["0", "1"]} dataId={{ val: 0 }} layoutId="clusteredColumn" layoutPr={{ aggregation: true }} tx={{ txData: { v: ["Count"] } }} />
                <Series axisId={["2"]} layoutId="paretoLine" ownerIdx={0} />
              </PlotAreaRegion>
            </CxPlotArea>
          </CxChart>
          <ChartStyle axisTitle={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} categoryAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 } } }} chartArea={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 }, solidFill: { schemeClr: { val: "bg1" } } } }} dataLabel={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataLabelCallout={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataPoint={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { solidFill: { schemeClr: { val: "lt1" } }, w: 9525 }, solidFill: { schemeClr: { val: "phClr" } } } }} dataPoint3D={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { val: "phClr" } } } }} dataPointLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { cap: "rnd", round: true, solidFill: { schemeClr: { val: "phClr" } }, w: 28575 } } }} dataPointMarker={{ effectRef: { idx: 0 }, fillRef: { idx: 0, styleClr: { val: "auto" } }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { solidFill: { schemeClr: { val: "lt1" } }, w: 9525 }, solidFill: { schemeClr: { val: "phClr" } } } }} dataPointMarkerLayout={{ size: 5, symbol: "circle" }} dataPointWireframe={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} dataTable={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} downBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "dk1" } } } }} dropLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} errorBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} floor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} gridlineMajor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { ln: { algn: "ctr", cap: "flat", cmpd: "sng", round: true, solidFill: { schemeClr: { choice: [{ lumMod: { val: 15000 } }, { lumOff: { val: 85000 } }], val: "tx1" } }, w: 9525 } } }} gridlineMinor={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} hiLoLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} id={395} leaderLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} legend={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} plotArea={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} plotArea3D={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} seriesAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} seriesLine={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} title={{ defRPr: { sz: 1400 }, effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} trendline={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} trendlineLabel={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} upBar={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 }, spPr: { solidFill: { schemeClr: { val: "lt1" } } } }} valueAxis={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} wall={{ effectRef: { idx: 0 }, fillRef: { idx: 0 }, fontRef: { idx: "minor", schemeClr: { choice: [{ lumMod: { val: 65000 } }, { lumOff: { val: 35000 } }], val: "tx1" } }, lnRef: { idx: 0 } }} />
          <ColorStyle id={10} meth="cycle" schemeClr={[{ val: "accent1" }, { val: "accent2" }, { val: "accent3" }, { val: "accent4" }, { val: "accent5" }, { val: "accent6" }]} variation={[true]} />
        </ExtendedChart>
      </Choice>
      <Fallback />
    </AlternateContent>
  </CheckSlide>
);
