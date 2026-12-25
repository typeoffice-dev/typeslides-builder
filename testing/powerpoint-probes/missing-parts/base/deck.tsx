import { Notes, P, Placeholder, Presentation, Shape, Slide, Title } from "@typeslides/components";
import { MasterOf } from "./masters/two";

function One({ n, layout, notes }: { n: number; layout: string; notes?: boolean }) {
  return (
    <Slide layout={layout} key={`s${n}`}>
      <Title>{`Slide ${n} on ${layout}`}</Title>
      {layout.endsWith("content") ? (
        <Placeholder key="body" type="body" idx={1}>
          <P>{`Body of slide ${n}`}</P>
        </Placeholder>
      ) : null}
      <Shape key="box" frame={{ x: `${n * 3}cm`, y: "12cm", width: "2cm", height: "2cm" }} geometry="ellipse" fill={{ scheme: "accent6" }} descr={`box ${n}`} />
      {notes ? (
        <Notes>
          <P>{`Notes of slide ${n}`}</P>
        </Notes>
      ) : null}
    </Slide>
  );
}

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <MasterOf id="a" mark="A" />
    <MasterOf id="b" mark="B" />
    <One n={1} layout="a-content" />
    <One n={2} layout="a-only" notes />
    <One n={3} layout="b-content" />
    <One n={4} layout="a-content" notes />
    <One n={5} layout="b-only" />
  </Presentation>
);
