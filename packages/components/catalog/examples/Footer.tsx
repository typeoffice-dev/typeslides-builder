// Footer: text in the layout's footer placeholder.
import { Footer, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Footer</Title>
      <Footer key="footer">Company confidential</Footer>
    </Slide>
  );
}
