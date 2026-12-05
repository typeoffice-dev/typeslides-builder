//! The unit differential (`docs/design/agent-authoring.md`, 「기계 검사」, 단위 차분): every string of
//! `testing/eval/units/lengths.ts` is read by the unit parser as tsc types it there (a line
//! after `@ts-expect-error` is one tsc refuses as a `Length`), but for the decisions below.

use typecore_units::authored::length_emu;

/// Where the parser and tsc disagree by decision, and why.
const DECIDED: &[(&str, &str)] = &[
    (
        "0x10cm",
        "a length is written in decimal: the parser refuses a hexadecimal number tsc types",
    ),
    (
        "0b11cm",
        "a length is written in decimal: the parser refuses a binary number tsc types",
    ),
    (
        "1cm ",
        "the parser reads a value with the space around it, as an imported value may carry",
    ),
];

/// Each case of the file: its string and whether tsc refuses it.
fn cases() -> Vec<(String, bool)> {
    let path = typeslides_eval::root().join("units/lengths.ts");
    let text = std::fs::read_to_string(&path).expect("the cases read");
    let mut out = Vec::new();
    let mut refused = false;
    for line in text.lines() {
        if line.trim() == "// @ts-expect-error" {
            refused = true;
            continue;
        }
        if let Some((_, value)) = line.split_once(": Length = ") {
            let value = value.trim_end_matches(';');
            let s: String = serde_json::from_str(value).expect("a JSON string literal");
            out.push((s, refused));
            refused = false;
        }
    }
    out
}

#[test]
fn the_unit_parser_reads_every_case_as_tsc_types_it_or_as_decided() {
    let cases = cases();
    assert!(cases.len() >= 30, "{} cases", cases.len());
    assert!(cases.iter().any(|(_, r)| *r) && cases.iter().any(|(_, r)| !*r));
    let mut wrong = Vec::new();
    for (s, tsc_refuses) in &cases {
        let parser_refuses = length_emu(s).is_none();
        let decided = DECIDED.iter().any(|(d, _)| d == s);
        if (parser_refuses != *tsc_refuses) != decided {
            wrong.push(format!(
                "{s:?}: tsc {}, the parser {}{}",
                if *tsc_refuses { "refuses" } else { "takes" },
                if parser_refuses { "refuses" } else { "takes" },
                if decided { " (decided otherwise)" } else { "" },
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for (d, _) in DECIDED {
        assert!(cases.iter().any(|(s, _)| s == d), "{d:?} is no case");
    }
}
