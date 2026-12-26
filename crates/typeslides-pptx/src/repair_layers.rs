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

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::assemble::content_type;
use crate::default_master::{MasterForm, master_xml as default_master};
use crate::disassemble::{RawRel, parse_rels, rels_name};
use crate::ids::{FreeNumbers, LAYOUT_ID_MIN};
use crate::merge::{relative, write_rels};
use crate::repair::{SLIDE_LAYOUT, connector_geometry_in, single_relationship, valid_part_name};
use crate::repair_held::{Added, Parts};
use crate::repair_missing::slide_size;
use crate::repair_parts::{empty_layout, empty_master, remade_layout};
use crate::repair_text::{RepairLanguage, RepairText};
use typecore_model::ids::UNSIGNED_INT_MAX;
use typecore_ooxml::attribute_value;
use typecore_package::RepairDate;
use typecore_package::limits::LimitExceeded;

pub(crate) const THEME: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
/// What the names of the themes begin with.
pub(crate) const THEMES: &str = "ppt/theme/theme";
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
    pub layouts: &'a [(Rc<str>, String)],
    /// The slides that follow no layout a master lists.
    pub strays: &'a [String],
    /// The master those slides stay on.
    pub first_master: Option<&'a str>,
}

/// What is made again of a master: itself where it is `whole`, and the layouts of its named here.
#[derive(Default)]
struct Remade {
    whole: bool,
    layouts: BTreeSet<String>,
}

/// The slides that go to a new layout of each master of a plan, in its order.
struct Followers {
    /// Whether some slide followed a layout made again of the master, or stays on it as a stray.
    followed: Vec<bool>,
    /// The slides that go to the master's new layout: a slide goes to one, that of the last master
    /// it followed.
    slides: Vec<Vec<String>>,
}

impl Followers {
    /// Those of the masters of `plan` in the package `parts`, whose parts are `raw` in their order.
    fn of(
        plan: &BTreeMap<String, Remade>,
        lost: &Lost<'_>,
        parts: &Parts<'_>,
        raw: &[(String, Vec<u8>)],
    ) -> Followers {
        let mut followers = Followers {
            followed: vec![false; plan.len()],
            slides: vec![Vec::new(); plan.len()],
        };
        // The masters each layout is made again of.
        let mut of_layout: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, remade) in plan.values().enumerate() {
            for layout in &remade.layouts {
                of_layout.entry(layout).or_default().push(at);
            }
        }
        let first = lost
            .first_master
            .and_then(|master| plan.keys().position(|m| m == master));
        let strays: HashSet<&str> = lost.strays.iter().map(String::as_str).collect();
        for (slide, _) in raw {
            if !slide.starts_with("ppt/slides/")
                || !slide.ends_with(".xml")
                || slide.contains("/_rels/")
            {
                continue;
            }
            let mut last = first.filter(|_| strays.contains(slide.as_str()));
            for layout in parts.targets(slide, "/slideLayout") {
                let Some(masters) = of_layout.get_mut(layout.as_str()) else {
                    continue;
                };
                // The first slide of a layout marks its masters; the last of them is the one kept.
                for master in masters.iter() {
                    followers.followed[*master] = true;
                }
                masters.drain(..masters.len() - 1);
                last = last.max(masters.first().copied());
            }
            if let Some(master) = last {
                followers.followed[master] = true;
                followers.slides[master].push(slide.clone());
            }
        }
        followers
    }
}

/// Repairs the layouts and masters of `raw` that hold a connector with a custom geometry, and
/// what is `lost`, as PowerPoint does (see the module), with the parts `added`. Returns what was
/// done.
pub(crate) fn repair(
    raw: &mut Vec<(String, Vec<u8>)>,
    lost: &Lost<'_>,
    added: &mut Added<'_>,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Vec<String>, LimitExceeded> {
    let (layouts, masters) = damaged(raw);
    if layouts.is_empty() && masters.is_empty() && lost.layouts.is_empty() && lost.strays.is_empty()
    {
        return Ok(Vec::new());
    }
    let size = slide_size(raw);
    let parts = Parts::new(raw);
    let mut plan: BTreeMap<String, Remade> = BTreeMap::new();
    for master in masters {
        let layouts = parts.targets(&master, "/slideLayout").collect();
        plan.insert(
            master,
            Remade {
                whole: true,
                layouts,
            },
        );
    }
    for layout in layouts {
        if let Some(master) = parts.target(&layout, "/slideMaster") {
            plan.entry(master).or_default().layouts.insert(layout);
        }
    }
    // A layout several masters name is made for the first of them.
    let mut absent: BTreeSet<&str> = BTreeSet::new();
    for (master, layout) in lost.layouts {
        if valid_part_name(layout) && absent.insert(layout) {
            let remade = plan.entry(master.to_string()).or_default();
            remade.layouts.insert(layout.clone());
            added.reserve(layout);
        }
    }
    if let Some(master) = lost.first_master.filter(|_| !lost.strays.is_empty()) {
        plan.entry(master.to_string()).or_default();
    }
    let Followers { followed, slides } = Followers::of(&plan, lost, &parts, raw);
    let mut done = Vec::new();
    let mut numbers = FreeNumbers::beside(layout_numbers(&parts), LAYOUT_ID_MIN..=UNSIGNED_INT_MAX);
    let mut second = SecondMasters::of(&parts, language);
    for ((master, remade), (followed, slides)) in plan.iter().zip(followed.into_iter().zip(slides))
    {
        let Some(own) = parts.get(master) else {
            continue;
        };
        let kinds = placeholder_kinds(own);
        for layout in &remade.layouts {
            let made = remade_layout(language, &kinds).into_bytes();
            if absent.contains(layout.as_str()) {
                added.part(
                    layout,
                    made,
                    content_type::SLIDE_LAYOUT,
                    Some(single_relationship(layout, SLIDE_MASTER, master)),
                )?;
            } else if parts.holds(layout) {
                added.edit(layout, made)?;
            } else {
                continue;
            }
            done.push(format!("the slide layout {layout} made again"));
        }
        let mut master_xml = if remade.whole {
            done.push(format!("the slide master {master} made again"));
            let theme = parts.target(master, "/theme");
            if let Some(theme) = theme.filter(|theme| parts.holds(theme)) {
                added.edit(&theme, language.default_theme().into_bytes())?;
                done.push(format!("the theme {theme} made PowerPoint's default"));
            }
            // A master no slide follows is made again alone: PowerPoint 16.114 added no second
            // master and no layout for it (`kind-*-unused-master`).
            if followed {
                let made = match &mut second {
                    Some(second) => second.add(added, &mut numbers)?,
                    None => None,
                };
                done.push(match made {
                    Some((master, theme)) => {
                        format!("the empty slide master {master} added with the theme {theme}")
                    }
                    None => String::from("no empty second slide master was added"),
                });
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
                &layout_ids(own),
            )
            .into_bytes()
        } else {
            own.to_vec()
        };
        if !followed {
            added.edit(master, master_xml)?;
            continue;
        }
        // The slides that followed a layout made again follow a new, empty layout of the master.
        let mut rels = parts.rels(master);
        let relationship = free_relationships(&rels).take();
        let (Some(id), Some(number)) = (numbers.take(), relationship) else {
            // Every number a layout may take is used: the slides keep the layout made again.
            done.push(format!(
                "no new layout of the slide master {master} was added: every layout number is used"
            ));
            added.edit(master, master_xml)?;
            continue;
        };
        let empty = added.free("ppt/slideLayouts/slideLayout");
        let rid = format!("rId{number}");
        rels.push(RawRel {
            id: rid.clone(),
            kind: SLIDE_LAYOUT.into(),
            target: empty.clone(),
            raw: relative(master, &empty),
            external: false,
        });
        added.edit(&rels_name(master), write_rels(&rels))?;
        master_xml = add_layout_id(&master_xml, id, &rid);
        added.edit(master, master_xml)?;
        added.part(
            &empty,
            empty_layout().into_bytes(),
            content_type::SLIDE_LAYOUT,
            Some(single_relationship(&empty, SLIDE_MASTER, master)),
        )?;
        for slide in slides {
            let mut rels = parts.rels(&slide);
            // A slide follows one layout: whatever it followed gives way to the new one.
            rels.retain(|r| !r.kind.ends_with("/slideLayout"));
            let number = free_relationships(&rels).take();
            rels.push(RawRel {
                id: format!("rId{}", number.unwrap_or(1)),
                kind: SLIDE_LAYOUT.into(),
                target: empty.clone(),
                raw: relative(&slide, &empty),
                external: false,
            });
            added.edit(&rels_name(&slide), write_rels(&rels))?;
        }
        done.push(format!("the slide layout {empty} added for its slides"));
    }
    if let Some(second) = second {
        second.list(added)?;
    }
    added.put(raw)?;
    Ok(done)
}

/// The second, empty masters PowerPoint adds beside those it made again, each with no shape, the
/// default text styles and a theme of its own that is a copy of the default theme, and what the
/// presentation lists them by.
struct SecondMasters {
    language: RepairLanguage,
    /// The presentation part, and where its list of masters ends.
    presentation: String,
    end: usize,
    /// The masters added to the list.
    entries: String,
    /// The presentation's relationships with those to the masters added.
    rels: Vec<RawRel>,
    numbers: FreeNumbers,
}

/// The part that lists the masters.
const PRESENTATION: &str = "ppt/presentation.xml";

impl SecondMasters {
    /// None when the presentation of the package `parts` lists no masters.
    fn of(parts: &Parts<'_>, language: RepairLanguage) -> Option<SecondMasters> {
        let presentation = String::from_utf8_lossy(parts.get(PRESENTATION)?).into_owned();
        let end = presentation.find("</p:sldMasterIdLst>")?;
        let rels = parse_rels(PRESENTATION, parts.get(&rels_name(PRESENTATION))?).ok()?;
        Some(SecondMasters {
            language,
            presentation,
            end,
            entries: String::new(),
            numbers: free_relationships(&rels),
            rels,
        })
    }

    /// Adds a master and its theme, and returns their names; none when `ids`, the numbers of
    /// masters and layouts, or those of the relationships are all used.
    fn add(
        &mut self,
        added: &mut Added<'_>,
        ids: &mut FreeNumbers,
    ) -> Result<Option<(String, String)>, LimitExceeded> {
        let (Some(id), Some(number)) = (ids.take(), self.numbers.take()) else {
            return Ok(None);
        };
        let master = added.free("ppt/slideMasters/slideMaster");
        let theme = added.free(THEMES);
        self.rels.push(RawRel {
            id: format!("rId{number}"),
            kind: SLIDE_MASTER.into(),
            target: master.clone(),
            raw: relative(PRESENTATION, &master),
            external: false,
        });
        self.entries += &format!("<p:sldMasterId id=\"{id}\" r:id=\"rId{number}\"/>");
        added.part(
            &master,
            empty_master().into_bytes(),
            content_type::SLIDE_MASTER,
            Some(single_relationship(&master, THEME, &theme)),
        )?;
        added.part(
            &theme,
            self.language.default_theme().into_bytes(),
            content_type::THEME,
            None,
        )?;
        Ok(Some((master, theme)))
    }

    /// Lists the masters added, where there are any.
    fn list(mut self, added: &mut Added<'_>) -> Result<(), LimitExceeded> {
        if self.entries.is_empty() {
            return Ok(());
        }
        added.edit(&rels_name(PRESENTATION), write_rels(&self.rels))?;
        self.presentation.insert_str(self.end, &self.entries);
        added.edit(PRESENTATION, self.presentation.into_bytes())
    }
}

/// The numbers the presentation's masters and the masters' layouts take (`p:sldMasterId@id`,
/// `p:sldLayoutId@id`): one set, since a deck's masters and layouts do not share a number.
fn layout_numbers(parts: &Parts<'_>) -> BTreeSet<u64> {
    let mut used = BTreeSet::new();
    for (name, bytes) in parts.iter() {
        if name != PRESENTATION && !name.starts_with("ppt/slideMasters/") {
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
    let mut reader = Reader::from_reader(master);
    let mut ids = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "sldLayoutId" => {
                let value = |prefixed: bool| {
                    let stated = e.attributes().with_checks(false).flatten().find(|a| {
                        a.key.local_name().as_ref() == "id" && a.key.prefix().is_some() == prefixed
                    })?;
                    attribute_value(&stated).ok().map(|v| v.into_owned())
                };
                if let (Some(Ok(id)), Some(rid)) = (value(false).map(|id| id.parse()), value(true))
                {
                    ids.push((id, rid));
                }
            }
            Ok(Event::Eof) | Err(_) => return ids,
            _ => {}
        }
    }
}

/// The placeholder types a master holds among the date, footer and slide number.
fn placeholder_kinds(master: &[u8]) -> [bool; 3] {
    let text = String::from_utf8_lossy(master);
    ["dt", "ftr", "sldNum"].map(|t| text.contains(&format!("<p:ph type=\"{t}\"")))
}

/// The numbers free for a relationship identifier `rIdN` beside `rels`.
fn free_relationships(rels: &[RawRel]) -> FreeNumbers {
    let used = rels
        .iter()
        .filter_map(|r| r.id.strip_prefix("rId")?.parse::<u64>().ok())
        .collect();
    FreeNumbers::beside(used, 1..=UNSIGNED_INT_MAX)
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
    use typecore_package::limits::ReadLimits;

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

    /// Repairs the layouts and masters of `raw`, of which none is lost.
    fn repaired(raw: &mut Vec<(String, Vec<u8>)>) -> Vec<String> {
        let limits = ReadLimits::default();
        let mut added = Added::new(raw, &limits);
        repair(
            raw,
            &Lost::default(),
            &mut added,
            RepairLanguage::English,
            None,
        )
        .unwrap()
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
            let done = repaired(&mut raw);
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
        let done = repaired(&mut raw);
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
