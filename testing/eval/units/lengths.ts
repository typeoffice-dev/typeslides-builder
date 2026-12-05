// The unit differential (docs/design/agent-authoring.md, machine checks): each string below is
// a `Length` exactly where tsc takes it, and a string tsc refuses is marked `@ts-expect-error`,
// so `tsc -p testing/eval/units` fails when its verdict changes. testing/eval/tests/units.rs
// reads the same verdicts and compares them with the unit parser.
import type { Length } from "@typeslides/components";

export const c0: Length = "2.5cm";
export const c1: Length = "1e2cm";
export const c2: Length = " 1cm";
export const c3: Length = "1 cm";
// @ts-expect-error
export const c4: Length = "1cm ";
export const c5: Length = ".5cm";
export const c6: Length = "-0cm";
export const c7: Length = "1.cm";
// @ts-expect-error
export const c8: Length = "1_000cm";
export const c9: Length = "+1cm";
export const c10: Length = "0x10cm";
export const c11: Length = "1e-2mm";
export const c12: Length = "1.5e1pt";
// @ts-expect-error
export const c13: Length = "Infinitycm";
// @ts-expect-error
export const c14: Length = "NaNcm";
// @ts-expect-error
export const c15: Length = "1CM";
// @ts-expect-error
export const c16: Length = "cm";
// @ts-expect-error
export const c17: Length = "";
// @ts-expect-error
export const c18: Length = "1";
export const c19: Length = "1in";
export const c20: Length = "12pt";
export const c21: Length = "96px";
export const c22: Length = "3emu";
export const c23: Length = "2pc";
export const c24: Length = "2pi";
export const c25: Length = "01cm";
export const c26: Length = "1.0cm";
export const c27: Length = "-.5cm";
// @ts-expect-error
export const c28: Length = "1.2.3cm";
// @ts-expect-error
export const c29: Length = "1e2";
export const c30: Length = "0b11cm";
export const c31: Length = "1E2cm";
