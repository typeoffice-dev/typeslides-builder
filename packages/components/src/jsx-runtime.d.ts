// Types of the JSX runtime: what an element is and what JSX may name.
import type { TypeSlidesElement, TypeSlidesNode } from "./index.js";

export declare const Fragment: (props: { children?: TypeSlidesNode }) => TypeSlidesElement;
export declare function jsx(type: unknown, props: unknown, key?: string | number): TypeSlidesElement;
export declare const jsxs: typeof jsx;

export declare namespace JSX {
  type Element = TypeSlidesElement;
  /** No HTML or SVG element: a deck is made of components only. */
  interface IntrinsicElements {}
  interface IntrinsicAttributes {
    key?: string | number;
  }
  interface ElementChildrenAttribute {
    children: {};
  }
}
