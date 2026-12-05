// Comment: a comment on the slide, with a reply.
import { Comment, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Comment</Title>
      <Comment
        key="check"
        author="Kim"
        initials="K"
        created="2026-10-01T09:00:00.000"
        pos={{ x: "20cm", y: "5cm" }}
        replies={[{ author: "Lee", created: "2026-10-01T10:30:00.000", text: "Checked with finance" }]}
      >
        Is 12% the final figure?
      </Comment>
    </Slide>
  );
}
