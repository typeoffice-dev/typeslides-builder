// AgendaSlide: the parts of the talk, in order.
import { Slide } from "@typeslides/components";
import { AgendaSlide } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="agenda">
      <AgendaSlide design="list" title="Agenda" items={["Where we stand", "What changed", "What we propose", "Next steps"]} />
    </Slide>
  );
}
