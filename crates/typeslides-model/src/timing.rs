//! The shape of a timing tree PowerPoint keeps when it opens a deck (`docs/design/playback.md`,
//! 「타이밍 트리에서 단계로」).
//!
//! PowerPoint 16.114 reads a sequence (`mainSeq`, `interactiveSeq`) as clicks, each click's
//! start groups and each group's effects, and an effect as its behaviours. A sequence holding a
//! deeper tree (a `p:par` holding effects inside a group, a `p:par` inside an effect) or a
//! `p:seq` or `p:excl` anywhere below the sequence makes it ask to repair the deck, and the
//! repair drops the slide's whole `p:timing` (`testing/powerpoint-probes/timing-tree`: decks
//! saved by PowerPoint after the repair hold no `p:timing`). A `p:excl` beside the sequences, an
//! effect `p:par` stating no preset, and an effect straight in a click are kept.

use std::collections::{HashMap, HashSet};
use std::iter;

use crate::schema::{p, p14};

/// The extension of `p:nvPr` that holds a picture's media (`p14:media`, [MS-PPTX] 2.3.1.20).
pub const MEDIA_EXTENSION: &str = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}";

/// Why PowerPoint 16.114 repairs a slide of this timing and drops it, or `None` when it keeps
/// the timing as written.
#[must_use]
pub fn repaired_by_powerpoint(timing: &p::SlideTiming) -> Option<&'static str> {
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    for root in roots {
        let p::TimeNodeListChoiceChoice::Par(root) = root else {
            continue;
        };
        for node in children(root.c_tn.as_deref()) {
            if let p::TimeNodeListChoiceChoice::Seq(seq) = node {
                for click in children(seq.c_tn.as_deref()) {
                    if let Some(why) = within(click, 0) {
                        return Some(why);
                    }
                }
            }
        }
    }
    None
}

/// The most `p:par` levels a sequence's child may nest above a behaviour: the click, its start
/// group and the effect.
const DEEPEST: usize = 3;

/// The bookmark the command `cmd` of a media object names (`playFromBookmark(name)`).
#[must_use]
pub fn bookmark_named(cmd: &str) -> Option<&str> {
    cmd.trim()
        .strip_prefix("playFromBookmark(")?
        .strip_suffix(')')
}

/// The name of a bookmark that a command of `slide`'s timing plays a sound or a video from and that
/// the sound or the video does not have, letter case included; `None` when every such command finds
/// its own. PowerPoint 16.114 offers to repair a deck with one
/// (`testing/powerpoint-probes/time-dials`, `media.py`). What a command aimed at another shape does
/// there was not read, and none is named for it.
#[must_use]
pub fn lost_bookmark(slide: &p::Slide) -> Option<String> {
    let mut nodes: Vec<&p::TimeNodeListChoiceChoice> = slide
        .timing
        .as_deref()?
        .tn_lst
        .as_deref()?
        .choice
        .iter()
        .collect();
    let mut asked = Vec::new();
    while let Some(node) = nodes.pop() {
        use p::TimeNodeListChoiceChoice as N;
        let ctn = match node {
            N::Par(par) => par.c_tn.as_deref(),
            N::Seq(seq) => seq.c_tn.as_deref(),
            N::Excl(excl) => excl.c_tn.as_deref(),
            N::Cmd(cmd) => {
                asked.extend(asked_bookmark(cmd));
                None
            }
            _ => None,
        };
        nodes.extend(children(ctn));
    }
    if asked.is_empty() {
        return None;
    }
    let tree = slide.c_sld.as_deref()?.sp_tree.as_deref()?;
    let held: HashMap<i64, HashSet<&str>> = media(tree)
        .map(|(id, media)| {
            let marks = media.bmk_lst.as_deref().map_or(&[][..], |l| &l.bmk[..]);
            (id, marks.iter().filter_map(|m| m.name.as_deref()).collect())
        })
        .collect();
    asked.sort_unstable();
    asked
        .into_iter()
        .find(|(id, name)| held.get(id).is_some_and(|names| !names.contains(name)))
        .map(|(_, name)| name.to_owned())
}

/// The shape a command plays from a bookmark, and the bookmark's name.
fn asked_bookmark(cmd: &p::TLCommandBehavior) -> Option<(i64, &str)> {
    if !matches!(cmd.type_, Some(p::TLCommandType::Call) | None) {
        return None;
    }
    let name = bookmark_named(cmd.cmd.as_deref()?)?;
    let target = cmd.c_bhvr.as_deref()?.tgt_el.as_deref()?.choice.as_ref()?;
    let p::TLTimeTargetElementChoiceChoice::SpTgt(shape) = target else {
        return None;
    };
    Some((shape.spid.as_deref()?.parse().ok()?, name))
}

/// The sounds and videos of `tree` by the number of their picture, those in groups included.
fn media(tree: &p::GroupShape) -> impl Iterator<Item = (i64, &p14::Media)> {
    let mut groups = vec![tree.choice.iter()];
    iter::from_fn(move || {
        loop {
            let Some(child) = groups.last_mut()?.next() else {
                groups.pop();
                continue;
            };
            match child {
                p::GroupShapeChoiceChoice::GrpSp(group) => groups.push(group.choice.iter()),
                p::GroupShapeChoiceChoice::Pic(picture) => {
                    if let Some(found) = media_of(picture) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
    })
}

fn media_of(picture: &p::Picture) -> Option<(i64, &p14::Media)> {
    let own = picture.nv_pic_pr.as_deref()?;
    let extensions = &own.nv_pr.as_deref()?.ext_lst.as_deref()?.ext;
    let media = extensions
        .iter()
        .filter(|e| e.uri.as_deref() == Some(MEDIA_EXTENSION))
        .find_map(|e| e.media.as_deref())?;
    Some((own.c_nv_pr.as_deref()?.id?, media))
}

fn children(ctn: Option<&p::TLCommonTimeNodeData>) -> &[p::TimeNodeListChoiceChoice] {
    ctn.and_then(|c| c.child_tn_lst.as_deref())
        .map_or(&[][..], |l| &l.choice[..])
}

/// Why `node`, `depth` `p:par` levels below a sequence, makes PowerPoint repair the slide.
fn within(node: &p::TimeNodeListChoiceChoice, depth: usize) -> Option<&'static str> {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Seq(_) => Some("a p:seq inside a sequence's click"),
        N::Excl(_) => Some("a p:excl inside a sequence's click"),
        N::Par(_) if depth >= DEEPEST => {
            Some("a p:par nested deeper than a click, its start group and its effect")
        }
        N::Par(par) => children(par.c_tn.as_deref())
            .iter()
            .find_map(|child| within(child, depth + 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::*;
    use crate::read_part;

    const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

    /// A timing whose main sequence holds one click of `click`, and `beside` next to the sequence.
    fn timing(click: &str, beside: &str) -> p::SlideTiming {
        let xml = format!(
            r#"<p:timing {NS}><p:tnLst><p:par><p:cTn id="1" dur="indefinite" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>{click}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:seq>{beside}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        );
        read_fragment::<p::SlideTiming>(xml.as_bytes()).expect("the timing reads")
    }

    const TURN: &str = r#"<p:animRot by="21600000"><p:cBhvr><p:cTn id="9" dur="1000" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>"#;

    fn par(id: u32, inner: &str) -> String {
        format!(
            r#"<p:par><p:cTn id="{id}" fill="hold"><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par>"#
        )
    }

    fn holder(kind: &str, id: u32, inner: &str) -> String {
        format!(
            r#"<p:{kind}><p:cTn id="{id}" fill="hold"><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:{kind}>"#
        )
    }

    #[test]
    fn powerpoint_keeps_clicks_groups_and_effects() {
        assert_eq!(
            repaired_by_powerpoint(&timing(&par(4, &par(5, TURN)), "")),
            None
        );
        // An effect straight in its click.
        assert_eq!(repaired_by_powerpoint(&timing(&par(5, TURN), "")), None);
        // A p:excl beside the main sequence.
        let beside = holder("excl", 20, "");
        assert_eq!(
            repaired_by_powerpoint(&timing(&par(4, &par(5, TURN)), &beside)),
            None
        );
    }

    /// A slide of a sound `5` in a group, with the bookmarks `two` and `Six (6)`, and a rectangle `6`,
    /// whose main sequence holds `effects`.
    fn sounding(effects: &str) -> p::Slide {
        let xml = format!(
            r#"<p:sld {NS} xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:grpSp><p:nvGrpSpPr><p:cNvPr id="4" name="G"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id="5" name="S"/><p:cNvPicPr/><p:nvPr><a:audioFile r:link="rId1"/><p:extLst><p:ext uri="{MEDIA_EXTENSION}"><p14:media r:embed="rId2"><p14:bmkLst><p14:bmk name="two" time="2000"/><p14:bmk name="Six (6)" time="6000"/></p14:bmkLst></p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill/><p:spPr/></p:pic></p:grpSp><p:sp><p:nvSpPr><p:cNvPr id="6" name="R"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp></p:spTree></p:cSld></p:sld>"#
        );
        let mut slide = read_part::<p::Slide>(xml.as_bytes()).expect("the slide reads");
        slide.timing = Some(Box::new(timing(&par(4, &par(5, effects)), "")));
        slide
    }

    fn command(shape: &str, cmd: &str) -> String {
        format!(
            r#"<p:cmd type="call" cmd="{cmd}"><p:cBhvr><p:cTn id="9" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="{shape}"/></p:tgtEl></p:cBhvr></p:cmd>"#
        )
    }

    #[test]
    fn a_command_finds_a_bookmark_of_its_own_medium_by_its_exact_name() {
        for named in [
            "playFromBookmark(two)",
            "playFromBookmark(Six (6))",
            "playFrom(2.0)",
            "stop",
        ] {
            assert_eq!(
                lost_bookmark(&sounding(&command("5", named))),
                None,
                "{named}"
            );
        }
        for lost in ["nine", "TWO", ""] {
            let both = command("5", "playFromBookmark(two)")
                + &command("5", &format!("playFromBookmark({lost})"));
            assert_eq!(lost_bookmark(&sounding(&both)).as_deref(), Some(lost));
        }
        // No medium, a shape the slide does not hold, and a number that is none.
        for shape in ["6", "77", "x"] {
            let aimed = command(shape, "playFromBookmark(nine)");
            assert_eq!(lost_bookmark(&sounding(&aimed)), None, "{shape}");
        }
        assert_eq!(lost_bookmark(&sounding(TURN)), None);
        assert_eq!(bookmark_named("playFromBookmark(two"), None);
    }

    #[test]
    fn many_commands_to_many_bookmarks_are_each_looked_up_once() {
        let commands = command("5", "playFromBookmark(two)").repeat(20_000);
        let marks: String = (0..20_000)
            .map(|n| format!(r#"<p14:bmk name="m{n}" time="{n}"/>"#))
            .collect();
        let mut slide = sounding(&commands);
        let tree = slide.c_sld.as_mut().unwrap().sp_tree.as_mut().unwrap();
        let p::GroupShapeChoiceChoice::GrpSp(group) = &mut tree.choice[0] else {
            panic!("the group comes first");
        };
        let list = format!(
            r#"<p14:bmkLst xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">{marks}</p14:bmkLst>"#
        );
        let p::GroupShapeChoiceChoice::Pic(sound) = &mut group.choice[0] else {
            panic!("the sound stands in it");
        };
        let own = sound.nv_pic_pr.as_mut().unwrap().nv_pr.as_mut().unwrap();
        let media = own.ext_lst.as_mut().unwrap().ext[0].media.as_mut().unwrap();
        media.bmk_lst = Some(Box::new(
            read_fragment(list.as_bytes()).expect("the list reads"),
        ));
        assert_eq!(lost_bookmark(&slide).as_deref(), Some("two"));
    }

    #[test]
    fn powerpoint_repairs_a_deeper_tree_and_seq_or_excl_in_a_click() {
        let deeper = par(4, &par(5, &par(6, TURN)));
        assert!(repaired_by_powerpoint(&timing(&deeper, "")).is_some());
        let holding = par(4, &par(5, &par(6, &par(7, TURN))));
        assert!(repaired_by_powerpoint(&timing(&holding, "")).is_some());
        for kind in ["excl", "seq"] {
            let in_group = par(4, &holder(kind, 5, &par(6, TURN)));
            assert!(
                repaired_by_powerpoint(&timing(&in_group, "")).is_some(),
                "{kind}"
            );
            let in_effect = par(4, &par(5, &holder(kind, 6, TURN)));
            assert!(
                repaired_by_powerpoint(&timing(&in_effect, "")).is_some(),
                "{kind}"
            );
        }
    }
}
