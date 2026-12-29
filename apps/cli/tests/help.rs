//! `typeslides <command> --help` prints what the usage says of that command on stdout and ends with
//! 0; a command whose options are resources prints them in the language `--ui-language` names.

use std::process::{Command, Output};

/// The commands that word their options in both languages, with the words a person reaches each
/// help by.
const IN_BOTH_LANGUAGES: [&[&str]; 10] = [
    &["batch"],
    &["check-designs"],
    &["edit"],
    &["kit"],
    &["kit", "apply"],
    &["kit", "check"],
    &["kit", "list"],
    &["migrate-designs"],
    &["paginate"],
    &["upgrade-components"],
];

/// `typeslides <args>` without the app font set.
fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("UTF-8 output")
}

/// Every command the usage lists, once, in its order.
fn commands() -> Vec<String> {
    let usage = stdout(&typeslides(&["help"]));
    let (_, listed) = usage.split_once("COMMANDS\n").expect("the commands");
    let (listed, _) = listed.split_once("\n\n").expect("their end");
    let mut names: Vec<String> = Vec::new();
    for line in listed.lines() {
        let form = line.strip_prefix("    ").expect("an indented line");
        if form.starts_with(' ') {
            continue;
        }
        let name = form.split_whitespace().next().expect("a name");
        if names.last().is_none_or(|last| last != name) {
            names.push(name.to_string());
        }
    }
    names
}

#[test]
fn every_command_the_usage_lists_prints_its_help_and_ends_with_0() {
    let commands = commands();
    assert!(commands.len() > 20, "{commands:?}");
    for command in commands.iter().filter(|c| *c != "help") {
        for flag in ["--help", "-h"] {
            let out = typeslides(&[command, flag]);
            let text = stdout(&out);
            assert_eq!(out.status.code(), Some(0), "{command} {flag}: {text}");
            assert!(out.stderr.is_empty(), "{command} {flag} wrote to stderr");
            let own = format!("typeslides {command}");
            assert!(text.starts_with(&own), "{command} {flag}: {text}");
            // No other command's form stands in it.
            for line in text.lines().filter(|l| l.starts_with("typeslides ")) {
                let word = line.split_whitespace().nth(1);
                assert_eq!(word, Some(command.as_str()), "{command} {flag}: {line}");
            }
        }
    }
}

#[test]
fn the_help_of_a_command_holds_each_of_its_forms_with_what_it_does() {
    let help = stdout(&typeslides(&["catalog", "--help"]));
    for form in [
        "search <words>...",
        "show <component>",
        "patterns [<words>...]",
        "file [<path>]",
    ] {
        let form = format!("\ntypeslides catalog {form}");
        assert!(format!("\n{help}").contains(&form), "{form}: {help}");
    }
    assert!(
        help.contains("\n    Components by what they are for"),
        "{help}"
    );
    // The options a form carries on to a second line stay under its first operand.
    let help = stdout(&typeslides(&["export", "--help"]));
    let mut lines = help.lines();
    let first = lines.next().expect("a form");
    assert_eq!(first.find('<'), Some(18), "{first}");
    let second = lines.next().expect("its options");
    assert_eq!(second.find("[--all-variants]"), Some(18), "{second}");
    // A command without operands has what it does beside its name in the usage.
    let help = stdout(&typeslides(&["lsp", "--help"]));
    assert!(
        help.starts_with("typeslides lsp\n    Run the language server"),
        "{help}"
    );
}

#[test]
fn a_command_that_answers_json_says_where_the_answer_goes() {
    let types = stdout(&typeslides(&["types", "--help"]));
    assert!(
        types.contains("With --json a command prints its answer"),
        "{types}"
    );
    let render = stdout(&typeslides(&["render", "--help"]));
    assert!(!render.contains("With --json"), "{render}");
    // What holds for every command is part of each command's help.
    for text in [&types, &render] {
        assert!(
            text.contains("With --system-fonts, anywhere among the arguments"),
            "{text}"
        );
    }
}

#[test]
fn the_help_is_asked_for_anywhere_among_the_arguments() {
    let alone = stdout(&typeslides(&["render", "--help"]));
    let late = typeslides(&["render", "a-deck", "--out", "pictures", "--help"]);
    assert_eq!(late.status.code(), Some(0));
    assert_eq!(stdout(&late), alone);
}

#[test]
fn options_worded_in_two_languages_are_printed_in_the_one_asked_for() {
    for words in IN_BOTH_LANGUAGES {
        let ask = |language: &[&str]| {
            let out = typeslides(&[words, &["--help"], language].concat());
            assert_eq!(out.status.code(), Some(0), "{words:?}");
            stdout(&out)
        };
        let english = ask(&[]);
        let korean = ask(&["--ui-language", "ko"]);
        assert_eq!(ask(&["--ui-language", "en"]), english, "{words:?}");
        assert!(!english.contains(|c| matches!(c, '가'..='힣')), "{english}");
        assert!(korean.contains(|c| matches!(c, '가'..='힣')), "{korean}");
    }
    let every_kit_command = stdout(&typeslides(&["kit", "--help"]));
    for one in ["check", "apply", "list"] {
        let help = stdout(&typeslides(&["kit", one, "--help"]));
        assert!(every_kit_command.contains(help.trim_end()), "{one}");
    }
}

#[test]
fn a_mistake_in_the_arguments_still_ends_with_2() {
    let out = typeslides(&["types", "--no-such-option"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let out = typeslides(&["no-such-command", "--help"]);
    assert_eq!(out.status.code(), Some(2));
    let out = typeslides(&["kit"]);
    assert_eq!(out.status.code(), Some(2));
    let told = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        told.trim_end(),
        "typeslides kit: needs check, apply or list"
    );
}
