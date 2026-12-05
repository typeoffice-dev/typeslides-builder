// Connector: an arrow from one shape's side to the other's.
import { Connector, Shape, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Connector</Title>
      <Shape key="from" geometry="rect" descr="Source box" frame={{ x: "3cm", y: "6cm", width: "5cm", height: "3cm" }} />
      <Shape key="to" geometry="rect" descr="Target box" frame={{ x: "14cm", y: "6cm", width: "5cm", height: "3cm" }} />
      <Connector
        key="arrow"
        geometry="straightConnector1"
        frame={{ x: "8cm", y: "7.5cm", width: "6cm", height: "0cm" }}
        line={{ width: "1.5pt", color: { scheme: "tx1" } }}
        from={{ shape: "from", site: 3 }}
        to={{ shape: "to", site: 1 }}
      />
    </Slide>
  );
}
