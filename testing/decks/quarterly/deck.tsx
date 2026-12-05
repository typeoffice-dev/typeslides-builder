import { CustomShow, Presentation, Section } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Cover from "./slides/cover";
import Results from "./slides/results";
import Media from "./slides/media";
import Charts from "./slides/charts";
import Plan from "./slides/plan";
import Motion from "./slides/motion";
import Summary from "./slides/summary";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }} tags={{ owner: "finance" }}>
    <CorporateMaster />
    <Section name="개요">
      <Cover />
    </Section>
    <Section name="실적">
      <Results />
      <Charts />
      <Media />
      <Plan />
      <Motion />
      <Summary />
    </Section>
    <CustomShow name="요약" slides={["cover", "results"]} />
  </Presentation>
);
