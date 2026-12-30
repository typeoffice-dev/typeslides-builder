// A new 4:3 deck on the default master: the cover slide a task starts from, in the one section
// every slide of the deck belongs to (a slide in a section is one unit the registry keeps
// between edits).
import { Presentation, Section } from "@typeslides/components";
import { DefaultMaster } from "./master";
import Cover from "./slides/cover";
import { defaultTextLevels } from "./theme";

export default (
  <Presentation
    slideSize={{ width: "25.4cm", height: "19.05cm" }}
    defaultTextStyle={defaultTextLevels}
  >
    <DefaultMaster />
    <Section name="Default Section">
      <Cover />
    </Section>
  </Presentation>
);
