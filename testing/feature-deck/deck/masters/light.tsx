// A master with shapes of its own: a white background and a bottom stripe drawn under every slide
// that follows it (writer-13's light master, writer-features slide 7's stripe). Used by masters/*.
import { Layout, Master, Shape, Theme } from "@typeslides/components";
import { theme } from "../theme";
import { checkPlaceholders, checkTextStyles } from "./placeholders";

export function LightMaster() {
  return (
    <Master id="light" cSld={{ name: "Light" }} background="#FFFFFF" txStyles={checkTextStyles()}>
      <Theme {...theme} />
      <Shape
        key="stripe"
        name="Bottom stripe"
        geometry="rect"
        fill="#2E4057"
        frame={{ x: 0, y: "7.2in", width: "12192000emu", height: "0.3in" }}
      />
      {checkPlaceholders()}
      <Layout id="light-check" name="Light Check" type="obj">
        {checkPlaceholders()}
      </Layout>
    </Master>
  );
}
