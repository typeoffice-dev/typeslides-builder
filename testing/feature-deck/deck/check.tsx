// CheckSlide: one feature check. The title names the feature, the look-at line says what a reader
// compares, and the content sits in the content area below them.
import { Placeholder, R, Slide, Title } from "@typeslides/components";
import type { Color, TypeSlidesNode } from "@typeslides/components";

/** EMU per pixel at 96 dpi: `typeslides render` at scale 1 draws one pixel per 9525 EMU. */
export const PX = 9525;

/** The content area of layout `check`, in EMU: x 0.5 to 12.833 in, y 1.6 to 7.2 in. */
export const CONTENT = { x: 457200, y: 1463040, width: 11277600, height: 5120640 };

/** The content area of layout `check-tall`, in EMU: x 0.5 to 12.833 in, y 56 px to the slide bottom. */
export const CONTENT_TALL = { x: 457200, y: 533400, width: 11277600, height: 6324600 };

/** Moves an imported frame by whole pixels, so a slide lifted from a fixture draws the same pixels. */
export function moved(frame: { x: number; y: number; width: number; height: number; rotation?: number; flipH?: boolean; flipV?: boolean }, dx: number, dy: number) {
  if (dx % PX !== 0 || dy % PX !== 0) {
    throw new RangeError(`move by whole pixels (multiples of ${PX} EMU), got ${dx}, ${dy}`);
  }
  return { ...frame, x: frame.x + dx, y: frame.y + dy };
}

export interface CheckSlideProps {
  /** The slide key, `<section>/<slide>`. */
  id: string;
  /** The feature the slide checks. */
  title: string;
  /** What a reader compares on the slide. */
  lookAt: string;
  /** The layout: `check`, `check-tall` for content taller than `check`'s content area, or a master's layout. */
  layout?: string;
  /** The title and look-at colour, for a slide whose background is dark. */
  textColor?: Color;
  children?: TypeSlidesNode;
  [prop: string]: unknown;
}

export function CheckSlide({ id, title, lookAt, layout = "check", textColor, children, ...rest }: CheckSlideProps) {
  return (
    <Slide key={id} layout={layout} {...rest}>
      <Title name="Title">
        <R color={textColor}>{title}</R>
      </Title>
      <Placeholder type="body" idx={1} name="Look at">
        <R color={textColor}>{`Look at: ${lookAt}`}</R>
      </Placeholder>
      {children}
    </Slide>
  );
}
