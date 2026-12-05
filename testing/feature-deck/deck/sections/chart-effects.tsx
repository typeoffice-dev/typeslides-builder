// Section chart-effects: Charts: styles and effects. One slide per file under sections/chart-effects/, listed here in deck order.
import type { DeckSection } from "../section";
import style1 from "./chart-effects/style-1";
import styleTwo from "./chart-effects/style-2";
import styleThree from "./chart-effects/style-3";
import seriesColumn from "./chart-effects/series-column";
import seriesLine from "./chart-effects/series-line";
import seriesPie from "./chart-effects/series-pie";
import softEdgeColumn from "./chart-effects/soft-edge-column";
import scopeArea from "./chart-effects/scope-area";
import scopeDoughnut from "./chart-effects/scope-doughnut";
import scopeColumn from "./chart-effects/scope-column";
import gradients1 from "./chart-effects/gradients-1";
import gradientsTwo from "./chart-effects/gradients-2";
import gradientsThree from "./chart-effects/gradients-3";
import ringShadow from "./chart-effects/ring-shadow";
import areaShadow from "./chart-effects/area-shadow";
import leaningLine1 from "./chart-effects/leaning-line-1";
import leaningLineTwo from "./chart-effects/leaning-line-2";
import leaningPie from "./chart-effects/leaning-pie";

const section: DeckSection = {
  name: "Charts: styles and effects",
  slides: [
    style1,
    styleTwo,
    styleThree,
    seriesColumn,
    seriesLine,
    seriesPie,
    softEdgeColumn,
    scopeArea,
    scopeDoughnut,
    scopeColumn,
    gradients1,
    gradientsTwo,
    gradientsThree,
    ringShadow,
    areaShadow,
    leaningLine1,
    leaningLineTwo,
    leaningPie,
  ],
};

export default section;
