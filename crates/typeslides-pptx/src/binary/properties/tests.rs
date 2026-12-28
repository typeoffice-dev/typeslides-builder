use super::*;

/// A property set of the code page `page` with `properties`: the identifier of each, its type and
/// its value. `names` stands as the dictionary.
fn set(page: u16, names: &[(u32, &str)], properties: &[(u32, u16, Vec<u8>)]) -> Vec<u8> {
    let mut bodies = vec![(CODE_PAGE, typed(2, &page.to_le_bytes()))];
    if !names.is_empty() {
        let mut dictionary = u32::try_from(names.len()).unwrap().to_le_bytes().to_vec();
        for (id, name) in names {
            dictionary.extend(id.to_le_bytes());
            dictionary.extend(u32::try_from(name.len() + 1).unwrap().to_le_bytes());
            dictionary.extend(name.bytes().chain([0]));
        }
        bodies.push((DICTIONARY, dictionary));
    }
    bodies.extend(
        properties
            .iter()
            .map(|(id, kind, value)| (*id, typed(*kind, value))),
    );
    let mut head = Vec::new();
    let mut data = Vec::new();
    let start = 8 + bodies.len() * 8;
    for (id, body) in &bodies {
        head.extend(id.to_le_bytes());
        head.extend(u32::try_from(start + data.len()).unwrap().to_le_bytes());
        data.extend(body);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    let size = u32::try_from(start + data.len()).unwrap();
    let count = u32::try_from(bodies.len()).unwrap();
    [&size.to_le_bytes()[..], &count.to_le_bytes(), &head, &data].concat()
}

fn typed(kind: u16, value: &[u8]) -> Vec<u8> {
    [&u32::from(kind).to_le_bytes()[..], value].concat()
}

/// The text `bytes` with its length and the zero that ends it.
fn text(bytes: &[u8]) -> Vec<u8> {
    let length = u32::try_from(bytes.len() + 1).unwrap();
    [&length.to_le_bytes()[..], bytes, &[0]].concat()
}

fn stream(sets: &[([u8; 16], Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0xFE, 0xFF];
    out.resize(24, 0);
    out.extend(u32::try_from(sets.len()).unwrap().to_le_bytes());
    let mut at = 28 + sets.len() * 20;
    for (format, set) in sets {
        out.extend(format);
        out.extend(u32::try_from(at).unwrap().to_le_bytes());
        at += set.len();
    }
    out.extend(sets.iter().flat_map(|(_, set)| set.clone()));
    out
}

/// The parts of a document with these two streams, by name.
fn parts(summary: &[u8], document: &[u8]) -> (BTreeMap<&'static str, String>, usize) {
    let mut root = Rels::default();
    let read = Properties::read(summary, document, &mut root);
    let named = root.xml();
    let parts: BTreeMap<_, _> = read
        .parts
        .into_iter()
        .map(|(name, _, xml)| (name, xml))
        .collect();
    for name in parts.keys() {
        assert!(
            named.contains(&format!("Target=\"{name}\"")),
            "{name}: {named}"
        );
    }
    (parts, read.unread)
}

/// 6 May 2004, 07:08:09, as a `FILETIME`.
const MOMENT: u64 = 127_283_008_890_000_000;

#[test]
fn the_summary_and_the_document_s_own_state_the_core_and_the_extended_properties() {
    let summary = set(
        1252,
        &[],
        &[
            (2, 0x1E, text(b"Caf\xE9 & more")),
            (4, 0x1E, text(b"Ada Example")),
            (5, 0x1E, text(b"")),
            (6, 0x1E, text(b"one\r\ntwo")),
            (10, 0x40, 1_200_000_000u64.to_le_bytes().to_vec()),
            (12, 0x40, MOMENT.to_le_bytes().to_vec()),
            (13, 0x40, 0u64.to_le_bytes().to_vec()),
        ],
    );
    let document = set(
        1252,
        &[],
        &[(2, 0x1E, text(b"Tests")), (15, 0x1E, text(b"Example & Co"))],
    );
    let (parts, unread) = parts(
        &stream(&[(SUMMARY, summary)]),
        &stream(&[(DOCUMENT, document)]),
    );
    let core = &parts["docProps/core.xml"];
    for stated in [
        "<dc:title>Caf\u{e9} &amp; more</dc:title>",
        "<dc:creator>Ada Example</dc:creator>",
        "<dc:description>one\ntwo</dc:description>",
        "<dcterms:created xsi:type=\"dcterms:W3CDTF\">2004-05-06T07:08:09Z</dcterms:created>",
        "<cp:category>Tests</cp:category>",
    ] {
        assert!(core.contains(stated), "{stated}: {core}");
    }
    assert!(
        !core.contains("cp:keywords") && !core.contains("dcterms:modified"),
        "{core}"
    );
    let extended = &parts["docProps/app.xml"];
    assert!(
        extended.contains("<TotalTime>2</TotalTime><Company>Example &amp; Co</Company>"),
        "{extended}"
    );
    assert_eq!((parts.len(), unread), (2, 0));
}

#[test]
fn the_properties_a_user_names_keep_their_names_and_kinds() {
    let base: Vec<u8> = "https://a.b/"
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let blob = [&u32::try_from(base.len()).unwrap().to_le_bytes()[..], &base].concat();
    let names = [
        (2, "Client"),
        (3, "Count"),
        (4, "Share"),
        (5, "Checked"),
        (6, "Due"),
        (7, "Picture"),
        (8, "_PID_LINKBASE"),
        (9, "Nowhere"),
    ];
    let named = set(
        1252,
        &names,
        &[
            (2, 0x1E, text(b"Example")),
            (3, 0x03, 42u32.to_le_bytes().to_vec()),
            (4, 0x05, 0.25f64.to_le_bytes().to_vec()),
            (5, 0x0B, vec![0xFF, 0xFF, 0, 0]),
            (6, 0x40, MOMENT.to_le_bytes().to_vec()),
            (7, 0x47, vec![0; 8]),
            (8, 0x41, blob),
        ],
    );
    let (parts, unread) = parts(
        &[],
        &stream(&[(DOCUMENT, set(1252, &[], &[])), (NAMED, named)]),
    );
    let custom = &parts["docProps/custom.xml"];
    for (pid, stated) in [
        "name=\"Client\"><vt:lpwstr>Example</vt:lpwstr>",
        "name=\"Count\"><vt:i4>42</vt:i4>",
        "name=\"Share\"><vt:r8>0.25</vt:r8>",
        "name=\"Checked\"><vt:bool>true</vt:bool>",
        "name=\"Due\"><vt:filetime>2004-05-06T07:08:09Z</vt:filetime>",
    ]
    .into_iter()
    .enumerate()
    {
        let stated = format!("pid=\"{}\" {stated}</property>", pid + 2);
        assert!(custom.contains(&stated), "{stated}: {custom}");
    }
    assert_eq!(custom.matches("<property ").count(), 5, "{custom}");
    assert!(parts["docProps/app.xml"].contains("<HyperlinkBase>https://a.b/</HyperlinkBase>"));
    assert_eq!(unread, 1);
}

#[test]
fn a_text_is_read_in_the_code_page_of_its_set() {
    let title = |page, bytes: &[u8]| {
        let summary = set(page, &[], &[(2, 0x1E, text(bytes))]);
        let (mut parts, _) = parts(&stream(&[(SUMMARY, summary)]), &[]);
        let core = parts.remove("docProps/core.xml").unwrap_or_default();
        let (_, rest) = core.split_once("<dc:title>").unwrap();
        rest.split_once("</dc:title>").unwrap().0.to_string()
    };
    assert_eq!(title(10003, &[0xC1, 0xA6, 0xB8, 0xF1]), "\u{c81c}\u{baa9}");
    assert_eq!(title(949, &[0xC1, 0xA6, 0xB8, 0xF1]), "\u{c81c}\u{baa9}");
    assert_eq!(title(932, &[0x8A, 0xBF]), "\u{6f22}");
    assert_eq!(title(10000, &[0x8E]), "\u{e9}");
    assert_eq!(title(65001, "\u{c81c}".as_bytes()), "\u{c81c}");
    // Wide characters, whose length stands in bytes.
    let wide: Vec<u8> = "\u{c81c}\u{baa9}"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .chain([0])
        .collect();
    assert_eq!(title(1200, &wide), "\u{c81c}\u{baa9}");
}

#[test]
fn a_stream_that_lies_about_its_lengths_is_read_as_far_as_it_holds() {
    let long = [&u32::MAX.to_le_bytes()[..], b"abc"].concat();
    let summary = stream(&[(
        SUMMARY,
        set(1252, &[], &[(2, 0x1E, long), (4, 0x1E, text(b"Ada"))]),
    )]);
    let (read, _) = parts(&summary, &[]);
    assert!(read["docProps/core.xml"].contains("<dc:creator>Ada</dc:creator>"));
    assert!(!read["docProps/core.xml"].contains("dc:title"));
    for end in 0..summary.len() {
        parts(&summary[..end], &summary[..end]);
    }
    for at in 0..summary.len() {
        let mut altered = summary.clone();
        altered[at] = 0xFF;
        parts(&altered, &[]);
    }
}

#[test]
fn properties_that_name_one_text_again_and_again_hold_no_more_than_the_set() {
    let mut summary = set(
        1252,
        &[(2, "a"), (3, "b"), (4, "c")],
        &[
            (2, 0x1E, text(&[b'x'; 4000])),
            (3, 0x03, vec![0; 4]),
            (4, 0x03, vec![0; 4]),
        ],
    );
    // The places of the properties follow the count, each behind its identifier.
    let place = summary[8 + 2 * 8 + 4..][..4].to_vec();
    for i in [3, 4] {
        summary[8 + i * 8 + 4..][..4].copy_from_slice(&place);
    }
    let (parts, _) = parts(&[], &stream(&[(NAMED, summary)]));
    assert_eq!(
        parts["docProps/custom.xml"].matches("<property ").count(),
        1
    );
}
