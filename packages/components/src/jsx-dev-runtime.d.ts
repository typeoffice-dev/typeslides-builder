// Types of the development JSX runtime, which also receives each element's position: the number
// `positionsOf` gave it, or its file, line and column.
import type { TypeSlidesElement } from "./index.js";

export { Fragment, JSX, jsx, jsxs } from "./jsx-runtime.js";
export declare function jsxDEV(
  type: unknown,
  props: unknown,
  key: string | number | undefined,
  isStaticChildren: boolean,
  source?: number | { fileName: string; lineNumber: number; columnNumber: number },
): TypeSlidesElement;
/**
 * States where the elements of the module at `path` are written, before it makes one: the line and
 * column each starts at and those it ends at. Answers the numbers `jsxDEV` takes for them, in order.
 */
export declare function positionsOf(path: string, numbers: number[]): number[];
