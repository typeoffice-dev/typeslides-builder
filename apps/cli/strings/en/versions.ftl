# The text of `typeslides upgrade-components` and `typeslides check-designs`, one message per line, keyed by a
# stable identifier. Values in braces are filled in by the command. The Korean file holds the
# same keys.
versions-help-upgrade-1 = typeslides upgrade-components <deck-folder> [--component <name>] [--check] [--ui-language en|ko] [--json]
versions-help-upgrade-2 = Move the deck to the newest version of each library component it calls that has one: pin the component's contract and the designs its calls name, rename the props and map the values the versions changed in every call, and list the props a version dropped, which stay where they are for you to fix. The edits are kept through the same check as typeslides edit.
versions-help-upgrade-3 =   --component <name>   move this component only
versions-help-upgrade-4 =   --check              write nothing; exit 1 when an update is waiting
versions-help-upgrade-5 =   --ui-language en|ko  the language of this tool's text, en by default
versions-help-upgrade-6 =   --json               print the answer as JSON
versions-help-designs-1 = typeslides check-designs <package-folder> [--ui-language en|ko] [--json]
versions-help-designs-2 = Read a library package (contract and design files, screen text) the way the generate step of packages/library does and report each check it fails, writing nothing. A screen text that does not match the package's records is a library-text-missing warning, any other failure library-invalid. Exits 1 when an error is found.
versions-help-designs-3 =   --ui-language en|ko  the language of this tool's text, en by default
versions-help-designs-4 =   --json               print the answer as JSON
versions-help-designs-5 = The package folder holds package.json, components/ and smartart.json.
versions-upgrade-contract = {component}: contract {from} to {to}
versions-upgrade-imports = {count} imports name SlideGlance packages: they import the TypeSlides packages
versions-upgrade-design =   design {design}: {from} to {to}
versions-upgrade-change =   {change}
versions-upgrade-manual =   by hand: {element} {prop}: {reason}
versions-designs-expected =   expected: {expected}
versions-designs-summary = {errors} errors, {warnings} warnings
versions-error-usage = typeslides {command}: {reason}
versions-error-needs-upgrade = needs <deck-folder> [--component <name>] [--check]
versions-error-needs-designs = needs <package-folder>
versions-error-unknown-option = unknown option `{option}`
versions-error-needs-value = {option} takes a value
versions-error-language = --ui-language takes en or ko, not `{value}`
versions-error = typeslides {command}: {reason}
