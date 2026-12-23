// ViewProperties: shapes snap to a grid of five lines to a centimetre.
import { Presentation, Slide, Title, ViewProperties } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Slide layout="obj" key="grid">
      <Title>Grid</Title>
    </Slide>
    <ViewProperties
      gridSpacing={{ cx: "72008emu", cy: "72008emu" }}
      slideViewPr={{ cSldViewPr: { cViewPr: { origin: { x: "0cm", y: "0cm" }, scale: { sx: { d: 100, n: 100 }, sy: { d: 100, n: 100 } } } } }}
    />
  </Presentation>
);
