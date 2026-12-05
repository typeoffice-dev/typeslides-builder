// BulletList: points with sub-points, each level's bullet hung left of its text.
import { BulletList, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>BulletList</Title>
      <BulletList
        key="points"
        frame={{ x: "2cm", y: "4.5cm", width: "20cm", height: "8cm" }}
        items={["Revenue grew 12%", { text: "New customers", items: ["40 at home", "12 abroad"] }, "Stock turned faster"]}
      />
    </Slide>
  );
}
