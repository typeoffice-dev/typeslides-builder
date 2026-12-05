// The feature deck: every feature check as a titled slide, in sections. Build and check it with the
// commands in ../README.md. A section adds its slides in sections/<section>.tsx; this file lists every
// section already and changes only when a master or a presentation default changes.
import { Presentation, Section } from "@typeslides/components";
import { TableStyleList } from "@typeslides/components/primitives/table";
import { FeatureMaster } from "./masters/feature";
import { LightMaster } from "./masters/light";
import { DarkMaster } from "./masters/dark";
import { defaultTextStyle } from "./theme";
import text from "./sections/text";
import textEffects from "./sections/text-effects";
import math from "./sections/math";
import shapes from "./sections/shapes";
import fills from "./sections/fills";
import effects from "./sections/effects";
import pictures from "./sections/pictures";
import tables from "./sections/tables";
import charts from "./sections/charts";
import chartAxes from "./sections/chart-axes";
import chartEffects from "./sections/chart-effects";
import extendedCharts from "./sections/extended-charts";
import masters from "./sections/masters";
import motion from "./sections/motion";
import layouts from "./sections/layouts";
import drawing from "./sections/drawing";

const sections = [
  text, textEffects, math, shapes, fills, effects, pictures, tables, charts, chartAxes, chartEffects, extendedCharts, masters, motion, layouts, drawing,
];

const tableStyles = sections.flatMap((section) => section.tableStyles ?? []);

export default (
  <Presentation
    slideSize={{ width: "12192000emu", height: "6858000emu" }}
    defaultTextStyle={defaultTextStyle}
  >
    <FeatureMaster />
    <LightMaster />
    <DarkMaster />
    {tableStyles.length > 0 ? <TableStyleList def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}" tblStyle={tableStyles} /> : null}
    {sections
      .filter((section) => section.slides.length > 0)
      .map((section) => (
        <Section key={section.name} name={section.name}>
          {section.slides}
        </Section>
      ))}
  </Presentation>
);
