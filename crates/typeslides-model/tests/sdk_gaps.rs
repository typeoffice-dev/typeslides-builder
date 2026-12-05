//! Content models the Open XML SDK descriptions lack and the model fills by hand:
//! each one is read into its type, leaves no opaque fragment and writes back.

use typecore_model::schema::{a, a14, c, m};
use typecore_ooxml::{Element, write_fragment};
use typeslides_model::read_part;
use typeslides_model::schema::{p, p159};

const NS: &str = concat!(
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" "#,
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
    r#"xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" "#,
    r#"xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" "#,
    r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#,
);

fn opaque_count<T: Element>(value: &T) -> usize {
    let mut n = 0;
    value.walk(&mut |_, u| n += u.children.len());
    n
}

#[test]
fn shape_tree_reads_p14_content_part() {
    let xml = format!(
        r#"<p:grpSp {NS}><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><mc:AlternateContent><mc:Choice Requires="p14"><p14:contentPart p14:bwMode="auto" r:id="rId2"><p14:nvContentPartPr><p14:cNvPr id="4" name="Ink 3"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr><p14:xfrm><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></p14:xfrm></p14:contentPart></mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="4" name="Ink 3"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId3"/></p:blipFill><p:spPr/></p:pic></mc:Fallback></mc:AlternateContent></p:grpSp>"#
    );
    let group: p::GroupShape = read_part(xml.as_bytes()).unwrap();
    let [p::GroupShapeChoiceChoice::ContentPart14(part)] = group.choice.as_slice() else {
        panic!("expected one p14:contentPart, got {:?}", group.choice);
    };
    assert_eq!(part.r_id.as_deref(), Some("rId2"));
    assert_eq!(opaque_count(&group), 0);
    let written = write_fragment(&group, "p:grpSp");
    assert!(written.contains("<p14:contentPart"), "{written}");
    assert!(
        written.contains("<p:pic>"),
        "the fallback is kept: {written}"
    );
}

#[test]
fn text_math_reads_office_math_with_drawingml_run_properties() {
    let xml = format!(
        r#"<a14:m {NS}><m:oMathPara><m:oMath><m:r><a:rPr lang="en-US" i="1"><a:latin typeface="Cambria Math"/></a:rPr><m:t>x</m:t></m:r></m:oMath></m:oMathPara></a14:m>"#
    );
    let math: a14::TextMath = read_part(xml.as_bytes()).unwrap();
    let [a14::TextMathChoice::OMathPara(para)] = math.math.as_slice() else {
        panic!("expected one m:oMathPara, got {:?}", math.math);
    };
    let [m::OMathParaChoiceChoice::OMath(equation)] = para.choice.as_slice() else {
        panic!("expected one m:oMath, got {:?}", para.choice);
    };
    let run: Vec<&m::R> = equation
        .choice
        .iter()
        .filter_map(|c| match c {
            m::OMathChoiceChoice::R(r) => Some(r.as_ref()),
            _ => None,
        })
        .collect();
    let props: &a::TextCharacterProperties = run[0].a_r_pr.as_ref().unwrap();
    assert_eq!(props.lang.as_deref(), Some("en-US"));
    assert_eq!(opaque_count(&math), 0);
    assert!(write_fragment(&math, "a14:m").contains("<a:rPr"));
}

#[test]
fn a_filtered_literal_cache_reads_as_the_type_its_child_names() {
    // One element name for three types (MS-ODRAWXML gives no placement): each reads as
    // the type that declares the cache it holds.
    let xml = concat!(
        r#"<c:numLit xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
        r#"xmlns:c16="http://schemas.microsoft.com/office/drawing/2014/chart"><c:ptCount val="0"/><c:extLst>"#,
        r#"<c:ext uri="u1"><c16:filteredLitCache><c16:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>2</c:v></c:pt></c16:numCache></c16:filteredLitCache></c:ext>"#,
        r#"<c:ext uri="u2"><c16:filteredLitCache><c16:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>b</c:v></c:pt></c16:strCache></c16:filteredLitCache></c:ext>"#,
        r#"<c:ext uri="u3"><c16:filteredLitCache><c16:multiLvlStrCache><c:ptCount val="0"/></c16:multiLvlStrCache></c16:filteredLitCache></c:ext>"#,
        r#"</c:extLst></c:numLit>"#,
    );
    let data: c::NumData = read_part(xml.as_bytes()).unwrap();
    let ext = &data.ext_lst.as_ref().unwrap().ext;
    let contents: Vec<&c::ExtensionContentChoice> = ext.iter().flat_map(|e| &e.content).collect();
    let [
        c::ExtensionContentChoice::NumFilteredLiteralCache(num),
        c::ExtensionContentChoice::StrFilteredLiteralCache(text),
        c::ExtensionContentChoice::FilteredLitCache(levels),
    ] = contents.as_slice()
    else {
        panic!("expected the number, string and multi-level caches, got {contents:?}");
    };
    assert_eq!(num.num_cache.as_ref().unwrap().pt.len(), 1);
    assert_eq!(text.str_cache.as_ref().unwrap().pt.len(), 1);
    assert!(levels.multi_lvl_str_cache.is_some());
    assert_eq!(opaque_count(&data), 0);
    let written = write_fragment(&data, "c:numLit");
    let again: c::NumData = read_part(written.as_bytes()).unwrap();
    assert_eq!(again, data);
}

/// The morph transition of `http://schemas.microsoft.com/office/powerpoint/2015/09/main`,
/// typed from the supplementary description in TypeCORE's testing/schemas/ms-pptx, in the alternate content
/// PowerPoint for macOS saves it in and TypeSlides writes it in
/// (testing/powerpoint-probes/transitions), and bare.
#[test]
fn a_morph_transition_reads_into_its_type_in_either_form_and_writes_back() {
    let alternate = r#"<mc:AlternateContent><mc:Choice xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" Requires="p159"><p:transition spd="slow"><p159:morph option="byWord"/></p:transition></mc:Choice><mc:Fallback><p:transition spd="slow"><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"#;
    let bare = r#"<p:transition xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main" spd="slow"><p159:morph option="byWord"/></p:transition>"#;
    for (form, transition) in [("alternate", alternate), ("bare", bare)] {
        let xml = format!(
            r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>{transition}</p:sld>"#
        );
        let slide: p::Slide = read_part(xml.as_bytes()).unwrap();
        let choice = slide.transition.as_deref().and_then(|t| t.choice.as_ref());
        let Some(p::SlideTransitionChoiceChoice::Morph(morph)) = choice else {
            panic!("{form}: expected a morph transition, got {choice:?}");
        };
        assert_eq!(
            morph.option,
            Some(p159::TransitionMorphOption::ByWord),
            "{form}"
        );
        assert_eq!(opaque_count(&slide), 0, "{form}");
        let written = write_fragment(&slide, "p:sld");
        assert!(
            written.contains(r#"<p159:morph option="byWord"/>"#),
            "{form}: {written}"
        );
        assert_eq!(
            written.contains(
                "<mc:Fallback><p:transition spd=\"slow\"><p:fade/></p:transition></mc:Fallback>"
            ),
            form == "alternate",
            "{form}: {written}"
        );
    }
}

/// The math settings `a14:m` holds in the presentation properties ([MS-ODRAWXML] 2.2.5:
/// an `m:mathPr` of `m:brkBin` and `m:brkBinSub`), and the settings an equation states
/// ahead of itself (math-settings.pptx), both in their order.
#[test]
fn text_math_reads_math_settings_in_either_place() {
    let settings = r#"<m:mathPr><m:brkBin m:val="repeat"/><m:brkBinSub m:val="+-"/></m:mathPr>"#;
    let equation = r#"<m:mathPr><m:dispDef m:val="0"/></m:mathPr><m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>"#;
    for (place, content, kinds) in [
        ("presentation", settings, &["mathPr"][..]),
        ("paragraph", equation, &["mathPr", "oMathPara"][..]),
    ] {
        let xml = format!("<a14:m {NS}>{content}</a14:m>");
        let math: a14::TextMath = read_part(xml.as_bytes()).unwrap();
        let read: Vec<&str> = math
            .math
            .iter()
            .map(|c| match c {
                a14::TextMathChoice::MathPr(_) => "mathPr",
                a14::TextMathChoice::OMathPara(_) => "oMathPara",
                a14::TextMathChoice::OMath(_) => "oMath",
            })
            .collect();
        assert_eq!(read, kinds, "{place}");
        assert_eq!(opaque_count(&math), 0, "{place}");
        let written = write_fragment(&math, "a14:m");
        assert!(written.contains(content), "{place}: {written}");
    }
}

/// A slide's creation ID on the slide's own extension list, where SlideGlance 1 wrote it.
#[test]
fn a_slide_extension_reads_a_creation_id() {
    let ext = r#"<p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId val="1000"/></p:ext></p:extLst>"#;
    let xml = format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>{ext}</p:sld>"#
    );
    let slide: p::Slide = read_part(xml.as_bytes()).unwrap();
    let id = slide
        .ext_lst
        .as_ref()
        .and_then(|l| l.ext.first())
        .and_then(|e| e.creation_id.as_ref())
        .and_then(|id| id.val);
    assert_eq!(id, Some(1000));
    assert_eq!(opaque_count(&slide), 0);
    assert!(write_fragment(&slide, "p:sld").contains(ext));
}
