# The text of `typeslides paginate`, one message per line, keyed by a stable identifier.
# Values in braces are filled in by the command. The Korean file holds the same keys.
paginate-help-1 = typeslides paginate <deck-folder> [--max-rounds <n>] [--full] [--jobs <n>] [--ui-language en|ko] [--json]
paginate-help-2 = Flow each manuscript .typeslides/paginate.json names across the deck's page slides: build, measure the page text boxes and move the page breaks until every page fits and every page but the last is full, then write the pages module. A converged plan is cached under .typeslides/paginate/ by everything its measurement read; a run that stops before converging writes neither the module nor the cache, names the pages left unsettled and exits 1.
paginate-help-3 =   --max-rounds <n>        the builds one flow may take (the settings' maxRounds, 40 by default)
paginate-help-4 =   --full                  paginate again without reading the cache
paginate-help-5 =   --ui-language en|ko     the language of this tool's text, en by default
paginate-help-6 =   --json                  print the report as JSON
paginate-help-7 =   --jobs <n>              the flows paginated at once, each with its own build (the machine's threads, at most 4, by default)
paginate-converged = {flow}: {pages} pages in {rounds} rounds, written to {module}
paginate-cached = {flow}: {pages} pages from the cache, written to {module}
paginate-unconverged = {flow}: not converged after {rounds} rounds; {module} and the cache are left as they were
paginate-unsettled =   page {page} ({slide}): {reason}: {excerpt}
paginate-reason-overflow = runs {lines} lines past its box
paginate-reason-not-full = the next page's first paragraph may still fit
paginate-reason-too-long = one paragraph runs {lines} lines past the box; split it in the manuscript
paginate-reason-unmeasured = its paragraphs have not been measured together yet
paginate-cache-unwritten = typeslides paginate: the cache was not written: {reason}
paginate-error = typeslides paginate: {reason}
paginate-error-settings = cannot read {file}: {reason}
paginate-error-needs-deck = needs <deck-folder>
paginate-error-unknown-option = unknown option `{option}`
paginate-error-rounds = --max-rounds takes a whole number above 0, not `{value}`
paginate-error-jobs = --jobs takes a whole number greater than 0, not `{value}`
paginate-error-language = --ui-language takes en or ko, not `{value}`
