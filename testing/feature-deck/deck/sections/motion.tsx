// Section motion: Animation and transitions. One slide per file under sections/motion/, listed here in deck order.
import type { DeckSection } from "../section";
import entrance from "./motion/entrance";
import emphasis from "./motion/emphasis";
import sequence from "./motion/sequence";
import colour from "./motion/colour";
import transition from "./motion/transition";
import transitionPush from "./motion/transition-push";
import transitionWipe from "./motion/transition-wipe";
import transitionSplit from "./motion/transition-split";
import transitionCover from "./motion/transition-cover";
import transitionZoom from "./motion/transition-zoom";
import transitionDiamond from "./motion/transition-diamond";
import transitionBlinds from "./motion/transition-blinds";
import transitionChecker from "./motion/transition-checker";
import transitionP14 from "./motion/transition-p14";

const section: DeckSection = {
  name: "Animation and transitions",
  slides: [
    entrance,
    emphasis,
    sequence,
    colour,
    transition,
    transitionPush,
    transitionWipe,
    transitionSplit,
    transitionCover,
    transitionZoom,
    transitionP14,
    transitionDiamond,
    transitionBlinds,
    transitionChecker,
  ],
};

export default section;
