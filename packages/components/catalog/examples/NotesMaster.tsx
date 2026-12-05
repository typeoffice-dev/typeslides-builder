// NotesMaster: the master the notes pages are laid out on.
import { NotesMaster, Presentation, Slide, Theme, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";
import { exampleTheme } from "./_shared/theme";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <NotesMaster>
      <Theme {...exampleTheme} />
    </NotesMaster>
    <Slide layout="obj" key="first">
      <Title>A slide with notes pages</Title>
    </Slide>
  </Presentation>
);
