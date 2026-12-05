// A second master with a dark background (writer-13's dark master). Used by masters/*. The title
// and look-at line are white; the colour map is the standard one, so text without a colour is tx1.
import { Layout, Master, Theme } from "@typeslides/components";
import { theme } from "../theme";
import { checkPlaceholders, checkTextStyles } from "./placeholders";

export function DarkMaster() {
  return (
    <Master id="dark" cSld={{ name: "Dark" }} background="#1B2838" txStyles={checkTextStyles("FFFFFF")}>
      <Theme {...theme} />
      {checkPlaceholders()}
      <Layout id="dark-check" name="Dark Check" type="obj">
        {checkPlaceholders()}
      </Layout>
    </Master>
  );
}
