// SmartArt: a process diagram PowerPoint can edit as SmartArt.
import { Slide, SmartArt, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>SmartArt</Title>
      <SmartArt descr="Research, improve, launch process"
        key="steps"
        frame={{ x: "2cm", y: "5cm", width: "24cm", height: "6cm" }}
        layout="process"
        items={["Research", { text: "Improve", items: ["Quality", "Price"] }, "Launch"]}
      />
    </Slide>
  );
}
