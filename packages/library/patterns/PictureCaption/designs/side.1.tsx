// The picture in the layout's picture placeholder, what it shows in its title.
import { Picture, Title } from "@typeslides/components";
import type { PictureCaptionContract } from "@typeslides/library";

export default function Side({ title, picture, alt }: PictureCaptionContract) {
  return (
    <>
      <Title>{title}</Title>
      <Picture placeholder={{ type: "pic", idx: 1 }} src={picture} descr={String(alt)} />
    </>
  );
}
