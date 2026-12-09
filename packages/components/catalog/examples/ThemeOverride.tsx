// ThemeOverride: one slide in colors other than its master's.
import { Placeholder, Slide, ThemeOverride, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>ThemeOverride</Title>
      <ThemeOverride
        clrScheme={{
          name: "Navy",
          dk1: { srgbClr: { val: "1F3864" } },
          lt1: { srgbClr: { val: "FFFFFF" } },
          dk2: { srgbClr: { val: "203864" } },
          lt2: { srgbClr: { val: "DEEBF7" } },
          accent1: { srgbClr: { val: "5B9BD5" } },
          accent2: { srgbClr: { val: "ED7D31" } },
          accent3: { srgbClr: { val: "A5A5A5" } },
          accent4: { srgbClr: { val: "FFC000" } },
          accent5: { srgbClr: { val: "4472C4" } },
          accent6: { srgbClr: { val: "70AD47" } },
          hlink: { srgbClr: { val: "0563C1" } },
          folHlink: { srgbClr: { val: "954F72" } },
        }}
      />
      <Placeholder key="body" type="body" idx={1}>The colors come from the override.</Placeholder>
    </Slide>
  );
}
