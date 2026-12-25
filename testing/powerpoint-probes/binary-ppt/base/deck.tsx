import { Notes, P, Presentation, Slide, Title } from "@typeslides/components";
import { MasterOf } from "./masters/two";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <MasterOf id="a" mark="A" />
    <Slide layout="a-only" key="s1">
      <Title>Base</Title>
      <Notes>
        <P>Notes</P>
      </Notes>
    </Slide>
  </Presentation>
);
