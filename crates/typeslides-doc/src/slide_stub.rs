//! The stand-in of a slide module that is not evaluated: a module that only exports a `Slide`
//! element written in its source (`export default (<Slide key="..." layout="..." ...>...)`)
//! can be replaced by `export default <Slide key="..." layout="..." />`, which has the key and the
//! layout the slide shows in a deck's slide list and none of its content. A build that shows one
//! slide first evaluates the deck with these stand-ins and only the slide it shows as written
//! (`typecore_doc::Memo::build_preview_stepping`).
//!
//! The text is scanned, not parsed: a module whose form this does not read whole has no
//! stand-in and is evaluated as written, so the scan can only fail to find a stand-in, never make
//! one for a module it misread, as every form it does not know ends the scan.

/// The stand-in module of `source`, or `None` when `source` is not a module that exports one
/// `Slide` element with a `key` written as a string and nothing else.
pub(crate) fn slide_stub(source: &str) -> Option<String> {
    let at = source.find("export default")?;
    // No other export, so nothing else a module that imports this one could look for.
    if source.matches("export ").count() != 1
        || source.contains("export{")
        || source.contains("export {")
    {
        return None;
    }
    let mut rest = source[at + "export default".len()..].trim_start();
    while let Some(inner) = rest.strip_prefix('(') {
        rest = inner.trim_start();
    }
    let rest = rest.strip_prefix("<Slide")?;
    if !rest.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
        return None;
    }
    let (mut key, mut layout) = (None, None);
    let mut chars = rest.char_indices().peekable();
    loop {
        while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let (start, c) = chars.peek().copied()?;
        if c == '>' || c == '/' {
            break;
        }
        // The attribute's name.
        while chars
            .next_if(|(_, c)| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
            .is_some()
        {}
        let end = chars.peek().map_or(rest.len(), |(i, _)| *i);
        let name = &rest[start..end];
        if name.is_empty() {
            return None;
        }
        if chars.next_if(|(_, c)| *c == '=').is_none() {
            continue;
        }
        let (_, quote) = chars.next()?;
        match quote {
            '"' | '\'' => {
                let from = chars.peek().map(|(i, _)| *i)?;
                let to = loop {
                    let (i, c) = chars.next()?;
                    if c == quote {
                        break i;
                    }
                    if c == '\\' || c == '&' || c == '\n' {
                        return None;
                    }
                };
                let value = rest[from..to].to_string();
                match name {
                    "key" => key = Some(value),
                    "layout" => layout = Some(value),
                    _ => {}
                }
            }
            '{' => {
                // A value written as an expression: skipped to its closing brace, and the scan
                // ends at any form that could hide one (a template, a comment, a regular
                // expression's slash is not told from a division, so a slash ends it too).
                let mut depth = 1u32;
                while depth > 0 {
                    let (_, c) = chars.next()?;
                    match c {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        '`' | '/' => return None,
                        '"' | '\'' => loop {
                            let (_, d) = chars.next()?;
                            if d == '\\' {
                                chars.next()?;
                            } else if d == c {
                                break;
                            }
                        },
                        _ => {}
                    }
                }
            }
            _ => return None,
        }
    }
    let key = key.filter(|k| !k.contains('"'))?;
    let mut stub = String::from(
        "import { Slide } from \"@typeslides/components\";\nexport default <Slide key=\"",
    );
    stub.push_str(&key);
    stub.push('"');
    if let Some(layout) = layout.filter(|l| !l.contains('"')) {
        stub.push_str(" layout=\"");
        stub.push_str(&layout);
        stub.push('"');
    }
    stub.push_str(" />;\n");
    Some(stub)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMPORTED: &str = r#"// typecore: imported
import { Slide } from "@typeslides/components";
import { Shape } from "@typeslides/components/primitives/shape";

export default (
  <Slide key="slide5" cSld={{ extLst: { ext: [{ uri: "{BB96}" }] }, spTree: {} }} clrMapOvr={{ masterClrMapping: true }} layout="slideLayout6">
    <Shape key="title" nvSpPr={{ cNvPr: { id: 2 } }} />
  </Slide>
);
"#;

    #[test]
    fn an_imported_slide_has_a_stand_in_with_its_key_and_layout() {
        let stub = slide_stub(IMPORTED).expect("a stand-in");
        assert!(
            stub.contains(r#"<Slide key="slide5" layout="slideLayout6" />"#),
            "{stub}"
        );
        assert!(!stub.contains("Shape"));
    }

    #[test]
    fn a_module_that_is_more_than_a_slide_has_none() {
        // Another export.
        assert!(slide_stub(&format!("{IMPORTED}\nexport const x = 1;")).is_none());
        // A function component.
        assert!(
            slide_stub("export default function S() { return <Slide key=\"a\" />; }").is_none()
        );
        // A key that is no string.
        assert!(slide_stub("export default (<Slide key={name} layout=\"l\" />);").is_none());
        // A value the scan cannot skip safely.
        assert!(slide_stub("export default (<Slide key=\"a\" x={`t`} />);").is_none());
        assert!(slide_stub("export default (<Slide key=\"a\" x={a / 2} />);").is_none());
        // Not a slide.
        assert!(slide_stub("export default (<Layout key=\"a\" />);").is_none());
        assert!(slide_stub("export default (<SlideShow key=\"a\" />);").is_none());
    }

    #[test]
    fn braces_inside_strings_do_not_end_a_value() {
        let source = r#"export default (<Slide cSld={{ t: "}}" , u: '{' }} key="k" layout="l"><A /></Slide>);"#;
        let stub = slide_stub(source).expect("a stand-in");
        assert!(stub.contains(r#"key="k" layout="l""#), "{stub}");
    }
}
