// Section text: Text and scripts. One slide per file under sections/text/, listed here in deck order.
import type { DeckSection } from "../section";
import scripts from "./text/scripts";
import runs from "./text/runs";
import runsTwo from "./text/runs-2";
import underlinesLatin from "./text/underlines-latin";
import underlinesCjk from "./text/underlines-cjk";
import autonumberLevels from "./text/autonumber-levels";
import autonumberSchemes from "./text/autonumber-schemes";
import pictureBullets from "./text/picture-bullets";
import anchorCentre from "./text/anchor-centre";
import lineSpacingPoints from "./text/line-spacing-points";
import rightMargin from "./text/right-margin";
import syntheticBold from "./text/synthetic-bold";
import fontChain from "./text/font-chain";
import kinsokuStrict from "./text/kinsoku-strict";
import vertical from "./text/vertical";
import verticalPitch from "./text/vertical-pitch";
import verticalPitchTwo from "./text/vertical-pitch-2";
import latinBreak from "./text/latin-break";
import breaksDirectionTabs from "./text/breaks-direction-tabs";
import grid from "./text/grid";
import gridNested from "./text/grid-nested";
import hyperlinks from "./text/hyperlinks";
import sectionsNotes from "./text/sections-notes";
import sectionsNotesTwo from "./text/sections-notes-2";
import wordartArch from "./text/wordart-arch";

const section: DeckSection = {
  name: "Text and scripts",
  slides: [
    scripts,
    runs,
    runsTwo,
    underlinesLatin,
    underlinesCjk,
    autonumberLevels,
    autonumberSchemes,
    pictureBullets,
    anchorCentre,
    lineSpacingPoints,
    rightMargin,
    syntheticBold,
    fontChain,
    kinsokuStrict,
    vertical,
    verticalPitch,
    verticalPitchTwo,
    latinBreak,
    breaksDirectionTabs,
    grid,
    gridNested,
    hyperlinks,
    sectionsNotes,
    sectionsNotesTwo,
    wordartArch,
  ],
};

export default section;
