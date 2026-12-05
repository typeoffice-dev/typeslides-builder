// The parts of the talk as the items of the layout's body.
import { Placeholder, Title } from "@typeslides/components";
import type { AgendaSlideContract } from "@typeslides/library";

export default function List({ title, items }: AgendaSlideContract) {
  return (
    <>
      <Title>{title}</Title>
      <Placeholder type="body" idx={1} items={items} />
    </>
  );
}
