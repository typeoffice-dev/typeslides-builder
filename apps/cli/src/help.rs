//! What `typeslides <command> --help` prints: the command's part of the usage. The commands of
//! [`IN_ITS_LANGUAGES`] answer `--help` themselves, with their options worded in the language
//! `--ui-language` names.

use crate::USAGE;

/// The commands whose help is a resource of `strings/<tag>/`.
const IN_ITS_LANGUAGES: [&str; 7] = [
    "batch",
    "check-designs",
    "edit",
    "kit",
    "migrate-designs",
    "paginate",
    "upgrade-components",
];

/// The column of the usage a command's form starts at, and the one what it does starts at. The
/// options a form carries on to a further line stand between the two.
const FORM: usize = 4;
const TOLD: usize = 15;

/// What a form is printed behind.
const TOOL: &str = "typeslides ";

/// Whether the arguments of a command ask for its help.
pub fn asked(args: &[String]) -> bool {
    args.iter().any(|a| a == "--help" || a == "-h")
}

/// The usage of the command `command`: its forms, each with what it does, and what the usage says
/// of every command. `None` for a word the usage lists no command by, and for a command that
/// prints its own help.
pub fn of_command(command: &str) -> Option<String> {
    if command == "help" || IN_ITS_LANGUAGES.contains(&command) {
        return None;
    }
    let mut paragraphs = USAGE.trim_end().split("\n\n");
    let commands = paragraphs.find_map(|p| p.strip_prefix("COMMANDS\n"))?;
    let mut lines = Vec::new();
    let mut within = false;
    for line in commands.lines() {
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if indent == FORM {
            within = text.split_whitespace().next() == Some(command);
        }
        if !within {
            continue;
        }
        if indent == FORM {
            let (form, told) = form_and_told(line);
            lines.push(format!("{TOOL}{form}"));
            lines.extend(told.map(|t| format!("    {t}")));
        } else if indent < TOLD {
            // The options stay under the first operand.
            let under = " ".repeat(indent - FORM + TOOL.len());
            lines.push(format!("{under}{text}"));
        } else {
            lines.push(format!("    {}", &line[TOLD..]));
        }
    }
    if lines.is_empty() {
        return None;
    }
    let section = lines.join("\n");
    let answers_json = section.contains("--json");
    let of_every_command = paragraphs.filter(|p| answers_json || !p.starts_with("With --json"));
    Some(
        std::iter::once(section.as_str())
            .chain(of_every_command)
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}

/// The form a line of the usage states, and what the command does where the same line says it: a
/// form of nothing but its name leaves the room for it.
fn form_and_told(line: &str) -> (&str, Option<&str>) {
    match line.split_at_checked(TOLD) {
        Some((form, told)) if form.ends_with("  ") => (form.trim(), Some(told)),
        _ => (line.trim(), None),
    }
}
