// extended-charts/box-3: chartex-box.pptx slide 3 (testing/corpus/decks/first-product), written as ExtendedChart on layout check-tall, moved down by 8 px
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";
import { ChartData, ChartStyle, ColorStyle, Data, ExtendedChart, NumericDimension, NumericLevel, NumericValue, StringDimension, StringLevel, StringValue } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="extended-charts/box-3"
    title="Box and whisker, two series"
    lookAt="the North and South boxes side by side in each quarter, their outliers and the legend"
    layout="check-tall"
  >
    <AlternateContent>
      <Choice namespaces={{ cx1: "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" }} requires="cx1">
        <ExtendedChart name="Chart 2" frame={moved({ x: 457200, y: 457200, width: 11277600, height: 5943600 }, 0, 76200)} chart={{ legend: { align: "ctr", overlay: false, pos: "b" }, plotArea: { axis: [{ catScaling: { gapWidth: "1" }, id: 0, tickLabels: true }, { id: 1, majorGridlines: true, tickLabels: true, valScaling: true }], plotAreaRegion: { series: [{ dataId: { val: 0 }, layoutId: "boxWhisker", layoutPr: { statistics: { quartileMethod: "exclusive" }, visibility: { meanLine: false, meanMarker: true, nonoutliers: false, outliers: true } }, tx: { txData: { v: ["North"] } } }, { dataId: { val: 1 }, layoutId: "boxWhisker", layoutPr: { statistics: { quartileMethod: "exclusive" }, visibility: { meanLine: false, meanMarker: true, nonoutliers: false, outliers: true } }, tx: { txData: { v: ["South"] } } }] } } }}>
          <ChartData>
            <Data id={0}>
              <StringDimension type="cat">
                <StringLevel ptCount={27}>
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
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={7}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={8}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={9}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={10}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={11}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={12}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={13}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={14}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={15}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={16}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={17}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={18}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={19}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={20}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={21}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={22}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={23}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={24}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={25}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={26}>
                    {"Q3"}
                  </StringValue>
                </StringLevel>
              </StringDimension>
              <NumericDimension type="val">
                <NumericLevel formatCode="General" ptCount={27}>
                  <NumericValue idx={0}>
                    {"8"}
                  </NumericValue>
                  <NumericValue idx={1}>
                    {"11"}
                  </NumericValue>
                  <NumericValue idx={2}>
                    {"12"}
                  </NumericValue>
                  <NumericValue idx={3}>
                    {"14"}
                  </NumericValue>
                  <NumericValue idx={4}>
                    {"15"}
                  </NumericValue>
                  <NumericValue idx={5}>
                    {"17"}
                  </NumericValue>
                  <NumericValue idx={6}>
                    {"19"}
                  </NumericValue>
                  <NumericValue idx={7}>
                    {"24"}
                  </NumericValue>
                  <NumericValue idx={8}>
                    {"41"}
                  </NumericValue>
                  <NumericValue idx={9}>
                    {"9"}
                  </NumericValue>
                  <NumericValue idx={10}>
                    {"12"}
                  </NumericValue>
                  <NumericValue idx={11}>
                    {"14"}
                  </NumericValue>
                  <NumericValue idx={12}>
                    {"16"}
                  </NumericValue>
                  <NumericValue idx={13}>
                    {"18"}
                  </NumericValue>
                  <NumericValue idx={14}>
                    {"19"}
                  </NumericValue>
                  <NumericValue idx={15}>
                    {"22"}
                  </NumericValue>
                  <NumericValue idx={16}>
                    {"27"}
                  </NumericValue>
                  <NumericValue idx={17}>
                    {"35"}
                  </NumericValue>
                  <NumericValue idx={18}>
                    {"10"}
                  </NumericValue>
                  <NumericValue idx={19}>
                    {"13"}
                  </NumericValue>
                  <NumericValue idx={20}>
                    {"16"}
                  </NumericValue>
                  <NumericValue idx={21}>
                    {"18"}
                  </NumericValue>
                  <NumericValue idx={22}>
                    {"21"}
                  </NumericValue>
                  <NumericValue idx={23}>
                    {"23"}
                  </NumericValue>
                  <NumericValue idx={24}>
                    {"26"}
                  </NumericValue>
                  <NumericValue idx={25}>
                    {"31"}
                  </NumericValue>
                  <NumericValue idx={26}>
                    {"58"}
                  </NumericValue>
                </NumericLevel>
              </NumericDimension>
            </Data>
            <Data id={1}>
              <StringDimension type="cat">
                <StringLevel ptCount={27}>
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
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={4}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={5}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={6}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={7}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={8}>
                    {"Q1"}
                  </StringValue>
                  <StringValue idx={9}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={10}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={11}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={12}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={13}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={14}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={15}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={16}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={17}>
                    {"Q2"}
                  </StringValue>
                  <StringValue idx={18}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={19}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={20}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={21}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={22}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={23}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={24}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={25}>
                    {"Q3"}
                  </StringValue>
                  <StringValue idx={26}>
                    {"Q3"}
                  </StringValue>
                </StringLevel>
              </StringDimension>
              <NumericDimension type="val">
                <NumericLevel formatCode="General" ptCount={27}>
                  <NumericValue idx={0}>
                    {"9.4"}
                  </NumericValue>
                  <NumericValue idx={1}>
                    {"11.8"}
                  </NumericValue>
                  <NumericValue idx={2}>
                    {"12.6"}
                  </NumericValue>
                  <NumericValue idx={3}>
                    {"14.2"}
                  </NumericValue>
                  <NumericValue idx={4}>
                    {"15"}
                  </NumericValue>
                  <NumericValue idx={5}>
                    {"16.6"}
                  </NumericValue>
                  <NumericValue idx={6}>
                    {"18.2"}
                  </NumericValue>
                  <NumericValue idx={7}>
                    {"22.2"}
                  </NumericValue>
                  <NumericValue idx={8}>
                    {"35.8"}
                  </NumericValue>
                  <NumericValue idx={9}>
                    {"10.2"}
                  </NumericValue>
                  <NumericValue idx={10}>
                    {"12.6"}
                  </NumericValue>
                  <NumericValue idx={11}>
                    {"14.2"}
                  </NumericValue>
                  <NumericValue idx={12}>
                    {"15.8"}
                  </NumericValue>
                  <NumericValue idx={13}>
                    {"17.4"}
                  </NumericValue>
                  <NumericValue idx={14}>
                    {"18.2"}
                  </NumericValue>
                  <NumericValue idx={15}>
                    {"20.6"}
                  </NumericValue>
                  <NumericValue idx={16}>
                    {"24.6"}
                  </NumericValue>
                  <NumericValue idx={17}>
                    {"31"}
                  </NumericValue>
                  <NumericValue idx={18}>
                    {"11"}
                  </NumericValue>
                  <NumericValue idx={19}>
                    {"13.4"}
                  </NumericValue>
                  <NumericValue idx={20}>
                    {"15.8"}
                  </NumericValue>
                  <NumericValue idx={21}>
                    {"17.4"}
                  </NumericValue>
                  <NumericValue idx={22}>
                    {"19.8"}
                  </NumericValue>
                  <NumericValue idx={23}>
                    {"21.4"}
                  </NumericValue>
                  <NumericValue idx={24}>
                    {"23.8"}
                  </NumericValue>
                  <NumericValue idx={25}>
                    {"27.8"}
                  </NumericValue>
                  <NumericValue idx={26}>
                    {"49.4"}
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
