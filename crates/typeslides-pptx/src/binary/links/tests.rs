use super::{Hyperlinks, Interactive, TextLinks, link_xml};
use crate::binary::record::{Record, kind};
use crate::binary::shows::{NamedShow, NamedShows};
use crate::binary::test_records::{Listed, atom, container, string, tagged, utf16, words};
use crate::binary::unread::Left;
use crate::binary::xml::Rels;

/// The hyperlink `id` to `address` at `location`.
fn hyperlink(id: u32, address: &str, location: &str) -> Vec<u8> {
    let mut records = vec![atom(kind::EX_HYPERLINK_ATOM, &words(&[id]))];
    for (instance, text) in [(1, address), (3, location)] {
        if !text.is_empty() {
            records.push(string(instance, text));
        }
    }
    container(kind::EX_HYPERLINK, &records)
}

/// The document that lists `links`, with the screen tip `tip` of the hyperlink 1.
fn document(links: &[Vec<u8>], tip: &str) -> Vec<u8> {
    let more = container(
        kind::EX_HYPERLINK_9,
        &[atom(kind::EX_HYPERLINK_ATOM, &words(&[1])), string(0, tip)],
    );
    container(
        kind::DOCUMENT,
        &[
            container(kind::EX_OBJ_LIST, links),
            container(kind::DOC_INFO_LIST, &[tagged("___PPT9", &[more])]),
        ],
    )
}

/// An action: what it does, with which verb and jump, how, and what its hyperlink leads to.
fn action(hyperlink: u32, [what, verb, jump, flags, to]: [u8; 5], name: &str) -> Vec<u8> {
    let mut data = words(&[0, hyperlink]);
    data.extend([what, verb, jump, flags, to, 0, 0, 0]);
    let mut records = vec![atom(kind::INTERACTIVE_INFO_ATOM, &data)];
    if !name.is_empty() {
        records.push(string(2, name));
    }
    container(kind::INTERACTIVE_INFO, &records)
}

/// The element of `action` in a presentation that lists `links`, what its relationship leads to and
/// how many actions were left out.
fn written(links: &[Vec<u8>], action: &[u8]) -> (Option<String>, Option<String>, usize) {
    let bytes = document(links, "A \"tip\"");
    let (doc, _) = Record::read(&bytes).unwrap();
    let listed = Listed {
        hyperlinks: Hyperlinks::read(&doc),
        shows: NamedShows::from_iter([NamedShow {
            name: "Short".into(),
            slides: vec![258],
        }]),
        ..Listed::default()
    };
    let slides = [(258, "ppt/slides/slide3.xml".to_string())];
    let mut cx = listed.context(1 << 20);
    cx.slide_parts = &slides;
    let (info, _) = Record::read(action).unwrap();
    let mut rels = Rels::default();
    let xml = link_xml(
        "a:hlinkClick",
        &Interactive::read(&info).unwrap(),
        &cx,
        &mut rels,
    );
    let left = cx
        .left
        .borrow()
        .get(&Left::ClickAction)
        .copied()
        .unwrap_or(0);
    (xml, rels.entries.first().map(|e| e.2.clone()), left)
}

#[test]
fn an_action_is_written_as_powerpoint_writes_it() {
    let link = |action: &str| format!("<a:hlinkClick r:id=\"rId1\"{action}></a:hlinkClick>");
    let alone = |action: &str| format!("<a:hlinkClick r:id=\"\"{action}></a:hlinkClick>");
    let place = "-1,2,Some title";
    for (address, location, fields, name, xml, target) in [
        (
            "other.pptx",
            place,
            [4, 0, 0, 0, 9],
            "",
            link(" action=\"ppaction://hlinkpres?slideindex=2&amp;slidetitle=Some title\""),
            Some("other.pptx#-1,2,Some title"),
        ),
        (
            "C:/papers/my report.docx",
            "",
            [4, 0, 0, 0, 10],
            "",
            link(" action=\"ppaction://hlinkfile\""),
            Some("file:///C:/papers/my%20report.docx"),
        ),
        (
            "https://example.com/page",
            "part",
            [4, 0, 0, 0, 8],
            "",
            link(""),
            Some("https://example.com/page#part"),
        ),
        (
            "",
            "258,3, ",
            [4, 0, 0, 0, 7],
            "",
            link(" action=\"ppaction://hlinksldjump\""),
            Some("../slides/slide3.xml"),
        ),
        (
            "",
            "-1,-1,NEXT",
            [3, 0, 1, 2, 0],
            "",
            alone(" action=\"ppaction://hlinkshowjump?jump=nextslide\" endSnd=\"1\""),
            None,
        ),
        (
            "",
            "-1,-1,Short",
            [7, 0, 0, 5, 6],
            "Short",
            alone(" action=\"ppaction://customshow?id=0&amp;return=true\" highlightClick=\"1\""),
            None,
        ),
        (
            "",
            "",
            [2, 0, 0, 0, 255],
            "C:\\Program Files\\a b.exe",
            link(" action=\"ppaction://program\""),
            Some("file:///C:/Program%20Files/a%20b.exe"),
        ),
        (
            "",
            "",
            [1, 0, 0, 0, 255],
            "DoIt",
            alone(" action=\"ppaction://macro?name=DoIt\""),
            None,
        ),
        (
            "",
            "",
            [5, 1, 0, 0, 255],
            "",
            alone(" action=\"ppaction://ole?verb=1\""),
            None,
        ),
    ] {
        let links = [hyperlink(4, address, location)];
        assert_eq!(
            written(&links, &action(4, fields, name)),
            (Some(xml), target.map(str::to_string), 0),
            "{fields:?}"
        );
    }
}

#[test]
fn a_hyperlink_shows_the_screen_tip_stated_beside_it() {
    let links = [hyperlink(1, "https://example.com/", "")];
    let (xml, ..) = written(&links, &action(1, [4, 0, 0, 0, 8], ""));
    assert!(
        xml.unwrap().contains(" tooltip=\"A &quot;tip&quot;\""),
        "the tip of the hyperlink 1"
    );
}

/// An action whose hyperlink, slide or show the file does not hold leads nowhere and is counted.
#[test]
fn an_action_that_leads_nowhere_is_left_out_and_counted() {
    let links = [
        hyperlink(2, "", "999,1,Lost"),
        hyperlink(3, "", ""),
        hyperlink(4, "", ","),
        hyperlink(5, "", "-1,-1,No such show"),
        hyperlink(6, "", "4294967296,1,Too large"),
    ];
    for id in 1..=6 {
        assert_eq!(
            written(&links, &action(id, [4, 0, 0, 0, 7], "")),
            (None, None, 1),
            "{id}"
        );
    }
    for fields in [[3, 0, 7, 0, 0], [7, 0, 0, 0, 6], [200, 0, 0, 0, 0]] {
        let (xml, target, left) = written(&links, &action(0, fields, ""));
        assert_eq!((xml, target, left), (None, None, 1), "{fields:?}");
    }
    let nothing = written(&links, &action(0, [0, 0, 0, 0, 255], ""));
    assert_eq!(nothing, (None, None, 0));
}

/// A range that no action stands before, or an action that is cut off, gives no link.
#[test]
fn a_range_of_a_text_takes_the_action_before_it() {
    let info = action(1, [4, 0, 0, 0, 8], "");
    let range = atom(kind::TEXT_INTERACTIVE_INFO_ATOM, &words(&[2, 5]));
    let short = atom(kind::TEXT_INTERACTIVE_INFO_ATOM, &[2, 0]);
    let cut = container(
        kind::INTERACTIVE_INFO,
        &[atom(kind::INTERACTIVE_INFO_ATOM, &utf16("cut"))],
    );
    let taken = |records: &[&[u8]]| {
        let mut links = TextLinks::default();
        records
            .iter()
            .filter_map(|bytes| links.take(&Record::read(bytes).unwrap().0))
            .map(|link| (link.start, link.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(taken(&[&info, &range, &range]), [(2, 5)]);
    assert!(taken(&[&info, &short]).is_empty());
    assert!(taken(&[&cut, &range]).is_empty());
}
