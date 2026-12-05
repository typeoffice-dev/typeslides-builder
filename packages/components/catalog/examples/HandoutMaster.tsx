// HandoutMaster: the master handouts are printed on.
import { HandoutMaster, Presentation, Slide, Theme, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";
import { exampleTheme } from "./_shared/theme";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <HandoutMaster>
      <Theme {...exampleTheme} />
    </HandoutMaster>
    <Slide layout="obj" key="first">
      <Title>A slide with handouts</Title>
    </Slide>
  </Presentation>
);
