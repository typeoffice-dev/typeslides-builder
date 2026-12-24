// Sound: music that starts with a slide and plays across the next two.
import { Slide, Sound, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Sound</Title>
      <Sound src="_shared/media/sample.wav" slides={3} loop fade={{ in: 0.2, out: 0.2 }} icon="_shared/media/sample.png" descr="Music across the next two slides" />
    </Slide>
  );
}
