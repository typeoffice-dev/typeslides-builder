// Section layouts: Dense layouts. One slide per file under sections/layouts/, listed here in deck order.
import type { DeckSection } from "../section";
import infographic from "./layouts/infographic";
import pitchCover from "./layouts/pitch-cover";
import pitchCoverTwo from "./layouts/pitch-cover-2";
import pitchColumns from "./layouts/pitch-columns";
import pitchColumnsTwo from "./layouts/pitch-columns-2";
import reportCover from "./layouts/report-cover";
import reportSummary from "./layouts/report-summary";
import reportActions from "./layouts/report-actions";
import educationCover from "./layouts/education-cover";
import educationFacts from "./layouts/education-facts";
import educationQuiz from "./layouts/education-quiz";
import portfolioCover from "./layouts/portfolio-cover";
import portfolioAbout from "./layouts/portfolio-about";
import portfolioSkills from "./layouts/portfolio-skills";
import portfolioProjects from "./layouts/portfolio-projects";
import portfolioContact from "./layouts/portfolio-contact";

const section: DeckSection = {
  name: "Dense layouts",
  slides: [
    infographic,
    pitchCover,
    pitchCoverTwo,
    pitchColumns,
    pitchColumnsTwo,
    reportCover,
    reportSummary,
    reportActions,
    educationCover,
    educationFacts,
    educationQuiz,
    portfolioCover,
    portfolioAbout,
    portfolioSkills,
    portfolioProjects,
    portfolioContact,
  ],
};

export default section;
