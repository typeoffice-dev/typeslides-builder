// PictureCaption: a picture the layout places, and what it shows.
import { Slide } from "@typeslides/components";
import { PictureCaption } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="picTx" key="picture-caption">
      <PictureCaption design="side" title="The new store" picture="_shared/media/sample.png" alt="The front of the new store" />
    </Slide>
  );
}
