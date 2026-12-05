// PageField: the whole slide one colored field, the message on it.
import { Slide } from "@typeslides/components";
import { PageField } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="blank" key="page-field">
      <PageField design="field" message="One team, one plan, one quarter" />
    </Slide>
  );
}
