//! A slide layout or a slide master that holds a connector stating a custom geometry, and a slide
//! layout that is missing.
//!
//! PowerPoint 16.114 asks to repair a deck whose layout or master holds a connector (`p:cxnSp`)
//! with an `a:custGeom`, a valid path or not, as it does for a slide
//! (`testing/powerpoint-probes/path-validity`, `kind-layout-cxn-custom`, `kind-master-cxn-custom`).
//! Its repair of a layout makes that layout again as a title and text layout whose placeholders
//! inherit from the master, and gives the slides that followed it a new layout of the master with
//! no shape in it. Its repair of a master makes the master again as a default master, makes each
//! of its layouts again the same way and gives the slides the same new layout; PowerPoint also
//! replaces the master's theme with its own default and adds a second, empty master with a theme
//! of its own, which is not reproduced here: the theme and the rest of the package stay.
//!
//! A layout a master names and the package lacks is made again the same way at its place, and the
//! slides that followed it follow a new layout with no shape, one for all of them, as do the
//! slides that follow no layout a master lists (`testing/powerpoint-probes/missing-parts`,
//! `layout-gone`, `layouts-gone`, `layout-unnamed`, `layout-no-rel`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::assemble::content_type;
use crate::default_master::{MasterForm, master_xml as default_master};
use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::ids::LAYOUT_ID_MIN;
use crate::merge::{relative, write_rels};
use crate::repair::{SLIDE_LAYOUT, connector_geometry_in, single_relationship, valid_part_name};
use crate::repair_missing::{Added, slide_size};
use crate::repair_parts::{empty_layout, empty_master, remade_layout};
use crate::repair_text::{RepairLanguage, RepairText};
use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_package::RepairDate;
use typecore_package::limits::{LimitExceeded, ReadLimits};

pub(crate) const THEME: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
pub(crate) const SLIDE_MASTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster";

/// The slide layouts and slide masters of `raw` that hold a connector with a custom geometry,
/// each with what it is.
pub(crate) fn damage(raw: &[(String, Vec<u8>)]) -> Vec<String> {
    let (layouts, masters) = damaged(raw);
    layouts
        .into_iter()
        .map(|l| format!("the slide layout {l} holds a connector with a custom geometry"))
        .chain(
            masters
                .into_iter()
                .map(|m| format!("the slide master {m} holds a connector with a custom geometry")),
        )
        .collect()
}

/// The slide layouts and slide masters of `raw` that hold a connector with a custom geometry,
/// a layout only when a slide follows it: PowerPoint 16.114 opened a deck whose layout no slide
/// follows with no question (`kind-layout-unused-cxn-custom`).
fn damaged(raw: &[(String, Vec<u8>)]) -> (Vec<String>, Vec<String>) {
    let holds = |name: &str, bytes: &[u8], folder: &str| {
        name.starts_with(folder)
            && name.ends_with(".xml")
            && !name.contains("/_rels/")
            && connector_geometry_in(bytes)
    };
    let pick = |folder: &str| -> Vec<String> {
        raw.iter()
            .filter(|(n, b)| holds(n, b, folder))
            .map(|(n, _)| n.clone())
            .collect()
    };
    let layouts = pick("ppt/slideLayouts/");
    let followed = if layouts.is_empty() {
        BTreeSet::new()
    } else {
        followed_layouts(raw)
    };
    (
        layouts
            .into_iter()
            .filter(|l| followed.contains(l))
            .collect(),
        pick("ppt/slideMasters/"),
    )
}

/// The slide layouts some slide of `raw` follows.
fn followed_layouts(raw: &[(String, Vec<u8>)]) -> BTreeSet<String> {
    raw.iter()
        .filter_map(|(name, bytes)| {
            let slide = name
                .strip_prefix("ppt/slides/_rels/")?
                .strip_suffix(".rels")?;
            parse_rels(&format!("ppt/slides/{slide}"), bytes).ok()
        })
        .flatten()
        .filter(|r| !r.external && r.kind.ends_with("/slideLayout"))
        .map(|r| r.target)
        .collect()
}

/// What the masters and the slides lost of their layouts.
#[derive(Default)]
pub(crate) struct Lost<'a> {
    /// The layouts without a part, each with the master that names it.
    pub layouts: &'a [(String, String)],
    /// The slides that follow no layout a master lists, each with the master they stay on.
    pub strays: &'a [(String, String)],
}

/// Repairs the layouts and masters of `raw` that hold a connector with a custom geometry, and
/// what is `lost`, as PowerPoint does (see the module), adding parts within `limits`. Returns
/// what was done.
pub(crate) fn repair(
    raw: &mut Vec<(String, Vec<u8>)>,
    lost: &Lost<'_>,
    limits: &ReadLimits,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Vec<String>, LimitExceeded> {
    let (layouts, masters) = damaged(raw);
    if layouts.is_empty() && masters.is_empty() && lost.layouts.is_empty() && lost.strays.is_empty()
    {
        return Ok(Vec::new());
    }
    let size = slide_size(raw);
    let parts: HashMap<String, Vec<u8>> = raw.iter().cloned().collect();
    let targets_of = |part: &str, kind: &str| -> Vec<RawRel> {
        parts
            .get(&rels_name(part))
            .and_then(|b| parse_rels(part, b).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|r| !r.external && r.kind.ends_with(kind))
            .collect()
    };
    // Each master with what is made again of it: itself, and the layouts it lists.
    let mut plan: BTreeMap<String, (bool, BTreeSet<String>)> = BTreeMap::new();
    for master in &masters {
        let own: BTreeSet<String> = targets_of(master, "/slideLayout")
            .into_iter()
            .map(|r| r.target)
            .collect();
        plan.insert(master.clone(), (true, own));
    }
    for layout in &layouts {
        let Some(master) = targets_of(layout, "/slideMaster")
            .into_iter()
            .map(|r| r.target)
            .next()
        else {
            continue;
        };
        plan.entry(master)
            .or_insert((false, BTreeSet::new()))
            .1
            .insert(layout.clone());
    }
    // A layout several masters name is made for the first of them.
    let mut absent: BTreeSet<&String> = BTreeSet::new();
    for (master, layout) in lost.layouts {
        if valid_part_name(layout) && absent.insert(layout) {
            plan.entry(master.clone())
                .or_insert((false, BTreeSet::new()))
                .1
                .insert(layout.clone());
        }
    }
    let mut strays: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (slide, master) in lost.strays {
        strays.entry(master).or_default().insert(slide);
        plan.entry(master.clone())
            .or_insert((false, BTreeSet::new()));
    }
    // The layouts each slide follows.
    let followed: Vec<(&String, Vec<String>)> = parts
        .keys()
        .filter(|p| p.starts_with("ppt/slides/") && p.ends_with(".xml") && !p.contains("/_rels/"))
        .map(|slide| {
            let layouts = targets_of(slide, "/slideLayout");
            (slide, layouts.into_iter().map(|r| r.target).collect())
        })
        .collect();
    let mut done = Vec::new();
    let mut used_ids = layout_numbers(&parts);
    let mut edits: HashMap<String, Vec<u8>> = HashMap::new();
    let mut added = Added::new(limits);
    let mut taken: BTreeSet<String> = parts.keys().cloned().collect();
    taken.extend(absent.iter().map(|l| (*l).clone()));
    for (master, (whole, remade)) in &plan {
        let Some(master_xml) = parts.get(master) else {
            continue;
        };
        let listed = layout_ids(master_xml);
        let kinds = placeholder_kinds(master_xml);
        for layout in remade {
            let made = remade_layout(language, &kinds).into_bytes();
            if absent.contains(layout) {
                added.part(
                    layout,
                    made,
                    content_type::SLIDE_LAYOUT,
                    Some(single_relationship(layout, SLIDE_MASTER, master)),
                )?;
            } else {
                edits.insert(layout.clone(), made);
            }
            done.push(format!("the slide layout {layout} made again"));
        }
        // The slides that followed a layout made again follow a new, empty layout of the master.
        let stray = strays.get(master.as_str());
        let followers: Vec<&String> = followed
            .iter()
            .filter(|(slide, layouts)| {
                stray.is_some_and(|s| s.contains(slide.as_str()))
                    || layouts.iter().any(|l| remade.contains(l))
            })
            .map(|(slide, _)| *slide)
            .collect();
        let mut master_xml = if *whole {
            done.push(format!("the slide master {master} made again"));
            if let Some(theme) = targets_of(master, "/theme").into_iter().next() {
                edits.insert(theme.target.clone(), language.default_theme().into_bytes());
                done.push(format!(
                    "the theme {} made PowerPoint's default",
                    theme.target
                ));
            }
            // A master no slide follows is made again alone: PowerPoint 16.114 added no second
            // master and no layout for it (`kind-*-unused-master`).
            if !followers.is_empty() {
                let second = SecondMaster {
                    parts: &parts,
                    language,
                };
                match second.add(&mut edits, &mut taken, &mut used_ids) {
                    Some((master2, theme2, files)) => {
                        done.push(format!(
                            "the empty slide master {master2} added with the theme {theme2}"
                        ));
                        for (name, bytes, content_type, rels) in files {
                            added.part(&name, bytes, content_type, rels)?;
                        }
                    }
                    None => done.push(String::from("no empty second slide master was added")),
                }
            }
            default_master(
                &MasterForm {
                    language,
                    today,
                    size,
                    preserve: false,
                    run: "run-attributes",
                    marked: false,
                },
                &listed,
            )
            .into_bytes()
        } else {
            master_xml.clone()
        };
        if followers.is_empty() {
            edits.insert(master.clone(), master_xml);
            continue;
        }
        let mut master_rels = parts
            .get(&rels_name(master))
            .and_then(|b| parse_rels(master, b).ok())
            .unwrap_or_default();
        let mut numbers = relationship_numbers(&master_rels);
        let (Some(id), Some(number)) = (
            next_free(&used_ids, LAYOUT_ID_MIN, UNSIGNED_INT_MAX),
            next_free(&numbers, 1, UNSIGNED_INT_MAX),
        ) else {
            // Every number a layout may take is used: the slides keep the layout made again.
            done.push(format!(
                "no new layout of the slide master {master} was added: every layout number is used"
            ));
            edits.insert(master.clone(), master_xml);
            continue;
        };
        used_ids.insert(id);
        numbers.insert(number);
        let empty = free_part("ppt/slideLayouts/slideLayout", &taken);
        taken.insert(empty.clone());
        let rid = format!("rId{number}");
        master_rels.push(RawRel {
            id: rid.clone(),
            kind: SLIDE_LAYOUT.into(),
            target: empty.clone(),
            raw: relative(master, &empty),
            external: false,
        });
        edits.insert(rels_name(master), write_rels(&master_rels));
        master_xml = add_layout_id(&master_xml, id, &rid);
        edits.insert(master.clone(), master_xml);
        added.part(
            &empty,
            empty_layout().into_bytes(),
            content_type::SLIDE_LAYOUT,
            Some(single_relationship(&empty, SLIDE_MASTER, master)),
        )?;
        for slide in followers {
            let mut rels: Vec<RawRel> = parts
                .get(&rels_name(slide))
                .and_then(|b| parse_rels(slide, b).ok())
                .unwrap_or_default();
            // A slide follows one layout: whatever it followed gives way to the new one.
            rels.retain(|r| !r.kind.ends_with("/slideLayout"));
            let number = next_free(&relationship_numbers(&rels), 1, UNSIGNED_INT_MAX);
            rels.push(RawRel {
                id: format!("rId{}", number.unwrap_or(1)),
                kind: SLIDE_LAYOUT.into(),
                target: empty.clone(),
                raw: relative(slide, &empty),
                external: false,
            });
            edits.insert(rels_name(slide), write_rels(&rels));
        }
        done.push(format!("the slide layout {empty} added for its slides"));
    }
    for (name, bytes) in raw.iter_mut() {
        if let Some(edited) = edits.remove(name.as_str()) {
            *bytes = edited;
        }
    }
    // The relationships part of a slide or a master that had none.
    raw.extend(
        edits
            .into_iter()
            .filter(|(name, _)| name.ends_with(".rels")),
    );
    added.put(raw);
    Ok(done)
}

/// The part name `<prefix><n>.xml` with the smallest `n` not in `taken`.
pub(crate) fn free_part(prefix: &str, taken: &BTreeSet<String>) -> String {
    (1u32..)
        .map(|n| format!("{prefix}{n}.xml"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default()
}

/// The second, empty master PowerPoint adds beside the one it made again: no shape, the default
/// text styles, a theme of its own that is a copy of the default theme.
struct SecondMaster<'p> {
    parts: &'p HashMap<String, Vec<u8>>,
    language: RepairLanguage,
}

/// A part to add: its name, bytes, content type and relationships part.
type NewPart = (String, Vec<u8>, &'static str, Option<Vec<u8>>);

impl SecondMaster<'_> {
    /// Adds the master and its theme: the parts to add, and the presentation's master list,
    /// relationships and `edits`. `None` when the presentation lists no masters or a number is
    /// not to be had.
    fn add(
        &self,
        edits: &mut HashMap<String, Vec<u8>>,
        taken: &mut BTreeSet<String>,
        used_ids: &mut BTreeSet<u64>,
    ) -> Option<(String, String, Vec<NewPart>)> {
        let presentation = "ppt/presentation.xml";
        let list = String::from_utf8_lossy(
            edits
                .get(presentation)
                .or_else(|| self.parts.get(presentation))?,
        )
        .into_owned();
        let at = list.find("</p:sldMasterIdLst>")?;
        let rels_part = rels_name(presentation);
        let mut rels = parse_rels(
            presentation,
            edits
                .get(&rels_part)
                .or_else(|| self.parts.get(&rels_part))?,
        )
        .ok()?;
        let id = next_free(used_ids, LAYOUT_ID_MIN, UNSIGNED_INT_MAX)?;
        let number = next_free(&relationship_numbers(&rels), 1, UNSIGNED_INT_MAX)?;
        used_ids.insert(id);
        let master = free_part("ppt/slideMasters/slideMaster", taken);
        taken.insert(master.clone());
        let theme = free_part("ppt/theme/theme", taken);
        taken.insert(theme.clone());
        let rid = format!("rId{number}");
        rels.push(RawRel {
            id: rid.clone(),
            kind: SLIDE_MASTER.into(),
            target: master.clone(),
            raw: relative(presentation, &master),
            external: false,
        });
        edits.insert(rels_part, write_rels(&rels));
        let entry = format!("<p:sldMasterId id=\"{id}\" r:id=\"{rid}\"/>");
        edits.insert(
            presentation.to_string(),
            format!("{}{entry}{}", &list[..at], &list[at..]).into_bytes(),
        );
        let files = vec![
            (
                master.clone(),
                empty_master().into_bytes(),
                content_type::SLIDE_MASTER,
                Some(single_relationship(&master, THEME, &theme)),
            ),
            (
                theme.clone(),
                self.language.default_theme().into_bytes(),
                content_type::THEME,
                None,
            ),
        ];
        Some((master, theme, files))
    }
}

/// The numbers the presentation's masters and the masters' layouts take (`p:sldMasterId@id`,
/// `p:sldLayoutId@id`): one set, since a deck's masters and layouts do not share a number.
fn layout_numbers(parts: &HashMap<String, Vec<u8>>) -> BTreeSet<u64> {
    let mut used = BTreeSet::new();
    for (name, bytes) in parts {
        if name != "ppt/presentation.xml" && !name.starts_with("ppt/slideMasters/") {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        for tag in ["<p:sldMasterId ", "<p:sldLayoutId "] {
            used.extend(text.split(tag).skip(1).filter_map(|piece| {
                piece
                    .split("id=\"")
                    .nth(1)?
                    .split('"')
                    .next()?
                    .parse::<u64>()
                    .ok()
            }));
        }
    }
    used
}

/// The `(id, relationship id)` pairs of a master's `p:sldLayoutIdLst`.
fn layout_ids(master: &[u8]) -> Vec<(u64, String)> {
    String::from_utf8_lossy(master)
        .split("<p:sldLayoutId ")
        .skip(1)
        .filter_map(|piece| {
            let id = piece
                .split("id=\"")
                .nth(1)?
                .split('"')
                .next()?
                .parse()
                .ok()?;
            let rid = piece.split("r:id=\"").nth(1)?.split('"').next()?;
            Some((id, rid.to_string()))
        })
        .collect()
}

/// The placeholder types a master holds among the date, footer and slide number.
fn placeholder_kinds(master: &[u8]) -> [bool; 3] {
    let text = String::from_utf8_lossy(master);
    ["dt", "ftr", "sldNum"].map(|t| text.contains(&format!("<p:ph type=\"{t}\"")))
}

/// The numbers of the `rIdN` relationship identifiers of `rels`.
fn relationship_numbers(rels: &[RawRel]) -> BTreeSet<u64> {
    rels.iter()
        .filter_map(|r| r.id.strip_prefix("rId")?.parse::<u64>().ok())
        .collect()
}

/// `master` with a layout of `id` and relationship `rid` listed after the others.
fn add_layout_id(master: &[u8], id: u64, rid: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(master).into_owned();
    let entry = format!("<p:sldLayoutId id=\"{id}\" r:id=\"{rid}\"/>");
    match text.find("</p:sldLayoutIdLst>") {
        Some(at) => format!("{}{entry}{}", &text[..at], &text[at..]).into_bytes(),
        None => text.into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rels(items: &[(&str, &str, &str)]) -> Vec<u8> {
        let list: String = items
            .iter()
            .map(|(id, kind, target)| {
                format!("<Relationship Id=\"{id}\" Type=\"http://x/relationships/{kind}\" Target=\"{target}\"/>")
            })
            .collect();
        format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{list}</Relationships>").into_bytes()
    }

    const CONNECTOR: &str = "<p:sldLayout xmlns:a=\"a\" xmlns:p=\"p\"><p:cSld><p:spTree><p:cxnSp><p:spPr><a:custGeom/></p:spPr></p:cxnSp></p:spTree></p:cSld></p:sldLayout>";

    /// A package of one slide on a layout that holds a connector with a custom geometry, whose
    /// master lists layouts under the identifiers in `ids` and holds the relationship
    /// identifier `rid` for them.
    fn deck(ids: &[&str], rid: &str) -> Vec<(String, Vec<u8>)> {
        let listed: String = ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let r = if i == 0 {
                    rid.to_string()
                } else {
                    format!("rId{}", i + 1)
                };
                format!("<p:sldLayoutId id=\"{id}\" r:id=\"{r}\"/>")
            })
            .collect();
        let master_rels: Vec<(String, String, String)> = (0..ids.len())
            .map(|i| {
                let r = if i == 0 {
                    rid.to_string()
                } else {
                    format!("rId{}", i + 1)
                };
                (
                    r,
                    "slideLayout".to_string(),
                    "../slideLayouts/slideLayout1.xml".to_string(),
                )
            })
            .collect();
        let master_rels: Vec<(&str, &str, &str)> = master_rels
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        vec![
            (
                "ppt/presentation.xml".into(),
                b"<p:presentation><p:sldMasterIdLst><p:sldMasterId id=\"18446744073709551615\" r:id=\"rId1\"/></p:sldMasterIdLst></p:presentation>".to_vec(),
            ),
            (
                "ppt/slideMasters/slideMaster1.xml".into(),
                format!("<p:sldMaster><p:sldLayoutIdLst>{listed}</p:sldLayoutIdLst></p:sldMaster>").into_bytes(),
            ),
            ("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), rels(&master_rels)),
            ("ppt/slideLayouts/slideLayout1.xml".into(), CONNECTOR.as_bytes().to_vec()),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
                rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]),
            ),
            ("ppt/slides/slide1.xml".into(), b"<p:sld/>".to_vec()),
            (
                "ppt/slides/_rels/slide1.xml.rels".into(),
                rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")]),
            ),
        ]
    }

    fn text(raw: &[(String, Vec<u8>)], name: &str) -> String {
        String::from_utf8_lossy(&raw.iter().find(|(n, _)| n == name).expect("the part").1)
            .into_owned()
    }

    /// An identifier past what the type holds, or the largest one it holds, in the deck leaves
    /// the new layout a number the type allows and nothing used.
    #[test]
    fn ids_at_the_edge_of_what_the_type_holds_give_the_new_layout_a_free_number() {
        for ids in [
            vec!["4294967295"],
            vec!["18446744073709551615"],
            vec!["4294967295", "18446744073709551615", "2147483648"],
        ] {
            let mut raw = deck(&ids, "rId1");
            let done = repair(
                &mut raw,
                &Lost::default(),
                &ReadLimits::default(),
                RepairLanguage::English,
                None,
            )
            .unwrap();
            assert!(
                done.iter().any(|d| d.contains("added")),
                "{ids:?}: {done:?}"
            );
            let master = text(&raw, "ppt/slideMasters/slideMaster1.xml");
            let listed: Vec<u64> = layout_ids(master.as_bytes())
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            let new = *listed.last().expect("a layout");
            assert!(
                (LAYOUT_ID_MIN..=UNSIGNED_INT_MAX).contains(&new),
                "{master}"
            );
            assert_eq!(
                listed.iter().filter(|id| **id == new).count(),
                1,
                "{master}"
            );
        }
    }

    /// A relationship identifier of the largest number a 64-bit count holds does not overflow
    /// the number of the new one.
    #[test]
    fn a_relationship_number_at_the_edge_gives_the_new_layout_a_free_relationship() {
        let mut raw = deck(&["2147483649"], "rId18446744073709551615");
        let done = repair(
            &mut raw,
            &Lost::default(),
            &ReadLimits::default(),
            RepairLanguage::English,
            None,
        )
        .unwrap();
        assert!(done.iter().any(|d| d.contains("added")), "{done:?}");
        let rels = text(&raw, "ppt/slideMasters/_rels/slideMaster1.xml.rels");
        assert_eq!(
            rels.matches("Id=\"rId18446744073709551615\"").count(),
            1,
            "{rels}"
        );
        assert!(rels.contains("Id=\"rId1\""), "{rels}");
    }

    /// A layout holding the connector is damage only while a slide follows it.
    #[test]
    fn a_layout_is_damaged_only_while_a_slide_follows_it() {
        let followed = deck(&["2147483649"], "rId1");
        assert_eq!(damage(&followed).len(), 1, "{:?}", damage(&followed));
        let mut unfollowed = deck(&["2147483649"], "rId1");
        unfollowed.retain(|(n, _)| !n.starts_with("ppt/slides/"));
        assert!(damage(&unfollowed).is_empty(), "{:?}", damage(&unfollowed));
        let mut master_holds = deck(&["2147483649"], "rId1");
        master_holds.retain(|(n, _)| !n.starts_with("ppt/slides/"));
        for (name, bytes) in &mut master_holds {
            if name == "ppt/slideMasters/slideMaster1.xml" {
                *bytes = CONNECTOR.replace("sldLayout", "sldMaster").into_bytes();
            }
        }
        assert_eq!(
            damage(&master_holds).len(),
            1,
            "{:?}",
            damage(&master_holds)
        );
    }
}
