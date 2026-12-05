// Types of the development JSX runtime, which also receives each element's position.
import type { TypeSlidesElement } from "./index.js";

export { Fragment, JSX, jsx, jsxs } from "./jsx-runtime.js";
export declare function jsxDEV(
  type: unknown,
  props: unknown,
  key: string | number | undefined,
  isStaticChildren: boolean,
  source?: { fileName: string; lineNumber: number; columnNumber: number },
): TypeSlidesElement;
