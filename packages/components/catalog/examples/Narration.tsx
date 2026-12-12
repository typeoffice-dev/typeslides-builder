// Narration: a slide's recorded narration.
import { Narration, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Narration</Title>
      <Narration src="_shared/media/sample.wav" recorded={6.4} clicks={[2.1, 4.5]} icon="_shared/media/sample.png" />
    </Slide>
  );
}
