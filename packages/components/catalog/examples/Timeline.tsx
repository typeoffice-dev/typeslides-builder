// Timeline: dated steps along one band, each with its title and note.
import { Slide } from "@typeslides/components";
import { Timeline } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="timeline">
      <Timeline design="band" title="Road to launch" steps={[{ date: "Q1", title: "Research", description: "Interviews with 40 customers" }, { date: "Q2", title: "Design", description: "The first prototype" }, { date: "Q3", title: "Build", description: "The beta with ten customers" }, { date: "Q4", title: "Launch", description: "General availability" }]} />
    </Slide>
  );
}
