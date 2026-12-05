# The text of `typeslides migrate-designs`, one message per line, keyed by a stable identifier.
# Values in braces are filled in by the command. The Korean file holds the same keys.
migrate-help-1 = typeslides migrate-designs <deck-folder> [--check] [--ui-language en|ko] [--json]
migrate-help-2 = Write every alias tag of the deck (ChevronSteps) as its component's tag with its design (<ProcessSteps design="chevron">), import the component, and take the alias out of each import that no longer names it. The provenance keys of the variant files that name a rewritten element are rewritten in the same run.
migrate-help-3 =   --check                 list what would change and write nothing
migrate-help-4 =   --ui-language en|ko     the language of this tool's text, en by default
migrate-help-5 =   --json                 print the report as JSON
migrate-row = {file}:{line} <{alias}> -> <{component} design="{design}">
migrate-key = key {from} -> {to}
migrate-none = no alias tag to migrate
migrate-checked = {count} alias calls would be migrated; nothing was written
migrate-written = written: {files}
migrate-refused = refused, the files are as they were:
migrate-error-usage = typeslides migrate-designs: {reason}
migrate-error-needs-deck = needs <deck-folder>
migrate-error-unknown-option = unknown option `{option}`
migrate-error-language = --ui-language takes en or ko, not `{value}`
migrate-error = typeslides migrate-designs: {reason}
