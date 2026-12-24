//! The wire form of the answers that cross the query boundary: every `QueryError` as the CLI,
//! the language server and MCP write it, and an edit request that pins library versions, read
//! and written back. The strings are compared whole, so the tag, the key order and the
//! skipped members are held.

use typecore_lang::{CheckReport, QueryError};
use typecore_registry::{Code, Diagnostic, Measured};
use typeslides_lang::EditRequest;
use typeslides_lang::SlidesQueryError;

fn wire(e: &QueryError) -> String {
    serde_json::to_string(e).expect("an error serializes")
}

#[test]
fn every_query_error_keeps_its_wire_form() {
    let check = CheckReport {
        diagnostics: vec![Diagnostic::new(Code::ValueInvalid, "bad").into()],
        errors: 1,
        warnings: 0,
        infos: 0,
        measured: Measured::Estimate,
        failure: Some("stopped".into()),
        glossary_pending: false,
    };
    let cases: Vec<(QueryError, &str)> = vec![
        (
            QueryError::NotBuilt {
                check: Box::new(check),
            },
            r#"{"kind":"not-built","check":{"diagnostics":[{"code":"value-invalid","family":"source","severity":"Error","source":null,"call_stack":[],"element":null,"prop":null,"message":"bad","expected":[],"expected_range":null,"actual":null,"measured":null,"overflow":null,"fixes":[]}],"errors":1,"warnings":0,"infos":0,"measured":"Estimate","failure":"stopped"}}"#,
        ),
        (
            QueryError::UnknownComponent {
                name: "Txt".into(),
                nearest: vec!["Text".into()],
            },
            r#"{"kind":"unknown-component","name":"Txt","nearest":["Text"]}"#,
        ),
        (
            QueryError::Edit {
                message: "no".into(),
            },
            r#"{"kind":"edit","message":"no"}"#,
        ),
        (
            QueryError::Structured {
                message: "tree".into(),
            },
            r#"{"kind":"structured","message":"tree"}"#,
        ),
        (
            QueryError::NoPage { page: 3, pages: 2 },
            r#"{"kind":"no-page","page":3,"pages":2}"#,
        ),
        (
            QueryError::NoElement {
                element: "a/0".into(),
            },
            r#"{"kind":"no-element","element":"a/0"}"#,
        ),
        (
            SlidesQueryError::UnknownSlide {
                key: "z".into(),
                slides: vec!["a".into(), "b".into()],
            }
            .error(),
            r#"{"kind":"unknown-slide","key":"z","slides":["a","b"]}"#,
        ),
        (
            QueryError::QueryInvalid {
                message: "line".into(),
            },
            r#"{"kind":"query-invalid","message":"line"}"#,
        ),
        (
            QueryError::DocumentUnreadable {
                message: "gone".into(),
            },
            r#"{"kind":"document-unreadable","message":"gone"}"#,
        ),
        (
            QueryError::UnknownFile {
                path: "catalog/x".into(),
                nearest: Vec::new(),
            },
            r#"{"kind":"unknown-file","path":"catalog/x","nearest":[]}"#,
        ),
        (
            QueryError::LanguageTag { tag: "k_r".into() },
            r#"{"kind":"language-tag","tag":"k_r"}"#,
        ),
        (
            QueryError::Data {
                message: "sheet".into(),
                nearest: vec!["Sheet1".into()],
            },
            r#"{"kind":"data","message":"sheet","nearest":["Sheet1"]}"#,
        ),
        (
            QueryError::MappingMissing {
                component: "A".into(),
                target: "B".into(),
                targets: vec!["C".into()],
            },
            r#"{"kind":"mapping-missing","component":"A","target":"B","targets":["C"]}"#,
        ),
        (
            SlidesQueryError::PatternLayoutMissing {
                pattern: "p".into(),
                design: "d".into(),
                needs: vec!["title".into()],
                nearest: None,
            }
            .error(),
            r#"{"kind":"pattern-layout-missing","pattern":"p","design":"d","needs":["title"],"nearest":null}"#,
        ),
        (
            SlidesQueryError::Paginate {
                message: "flow".into(),
            }
            .error(),
            r#"{"kind":"paginate","message":"flow"}"#,
        ),
        (
            SlidesQueryError::Locator {
                message: "at".into(),
            }
            .error(),
            r#"{"kind":"locator","message":"at"}"#,
        ),
    ];
    for (error, expected) in &cases {
        assert_eq!(wire(error), *expected);
    }
}

#[test]
fn an_edit_request_that_pins_library_versions_reads_and_writes_back() {
    let text = r#"{"edits":[{"op":"set-library-pins","pins":[{"key":"KpiTile","version":2},{"key":"KpiTile/headline","version":1}]}]}"#;
    let request: EditRequest = serde_json::from_str(text).expect("the request reads");
    assert_eq!(serde_json::to_string(&request).unwrap(), text);
}
