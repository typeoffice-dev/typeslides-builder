// Section charts: Charts: types and labels. One slide per file under sections/charts/, listed here in deck order.
import type { DeckSection } from "../section";
import stackedColumn from "./charts/stacked-column";
import percentStackedColumn from "./charts/percent-stacked-column";
import stackedArea from "./charts/stacked-area";
import stackedLine from "./charts/stacked-line";
import clusteredColumnA from "./charts/clustered-column-a";
import clusteredColumnB from "./charts/clustered-column-b";
import lineMarkers from "./charts/line-markers";
import lineMarkersTwo from "./charts/line-markers-2";
import scatterSmooth from "./charts/scatter-smooth";
import dropLines from "./charts/drop-lines";
import upDownBars from "./charts/up-down-bars";
import labelParts from "./charts/label-parts";
import columnLabels from "./charts/column-labels";
import columnLabelsTwo from "./charts/column-labels-2";
import barLegendOrder from "./charts/bar-legend-order";
import pieLabels from "./charts/pie-labels";
import pieLabelsTwo from "./charts/pie-labels-2";
import lineAdvanced from "./charts/line-advanced";
import doughnut from "./charts/doughnut";
import scatter from "./charts/scatter";
import dashboardLine from "./charts/dashboard-line";
import dashboardPieBar from "./charts/dashboard-pie-bar";
import dashboardArea from "./charts/dashboard-area";
import stockUpDown from "./charts/stock-up-down";
import stockHiLow from "./charts/stock-hi-low";
import userShapes from "./charts/user-shapes";

const section: DeckSection = {
  name: "Charts: types and labels",
  slides: [
    stackedColumn,
    percentStackedColumn,
    stackedArea,
    stackedLine,
    clusteredColumnA,
    clusteredColumnB,
    lineMarkers,
    lineMarkersTwo,
    scatterSmooth,
    dropLines,
    upDownBars,
    labelParts,
    columnLabels,
    columnLabelsTwo,
    barLegendOrder,
    pieLabels,
    pieLabelsTwo,
    lineAdvanced,
    doughnut,
    scatter,
    dashboardLine,
    dashboardPieBar,
    dashboardArea,
    stockUpDown,
    stockHiLow,
    userShapes,
  ],
};

export default section;
