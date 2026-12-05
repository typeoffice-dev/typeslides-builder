// The master every check slide follows: the title and look-at placeholders, layout check, and layout
// check-tall for content taller than check's content area.
import { Layout, Master, Theme } from "@typeslides/components";
import { theme } from "../theme";
import { checkPlaceholders, checkTextStyles, tallCheckPlaceholders } from "./placeholders";

export function FeatureMaster() {
  return (
    <Master id="feature" cSld={{ name: "Feature" }} background="#FFFFFF" txStyles={checkTextStyles()}>
      <Theme {...theme} />
      {checkPlaceholders()}
      <Layout id="check" name="Check" type="obj">
        {checkPlaceholders()}
      </Layout>
      <Layout id="check-tall" name="Check Tall" type="obj">
        {tallCheckPlaceholders()}
      </Layout>
    </Master>
  );
}
