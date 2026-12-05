// The deck PowerPoint saves for the feature deck's drawing/diagram-cache slide: a process SmartArt of
// three items, the second with two sub-items, at the frame the slide draws it in. run.sh exports it
// with the feature deck's theme.ts, check.tsx and masters/ beside it.
import { Presentation, SmartArt } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";
import { CheckSlide } from "./check";

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} defaultTextStyle={defaultTextStyle}>
    <FeatureMaster />
    <CheckSlide
      id="drawing/diagram-cache"
      title="Diagram drawn from its drawing"
      lookAt="the process SmartArt drawn from the dsp:drawing PowerPoint saved"
    >
      <SmartArt
        name="Diagram"
        frame={{ x: "571500emu", y: "3181350emu", width: "8128000emu", height: "2743200emu" }}
        layout="process"
        items={["Plan", { text: "Build", items: ["Draft", "Review"] }, "Ship"]}
      />
    </CheckSlide>
  </Presentation>
);
