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

use crate::schema::p;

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
