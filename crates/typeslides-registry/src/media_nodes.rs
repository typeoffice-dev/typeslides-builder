//! The nodes PowerPoint writes for a sound on a slide (`docs/design/playback.md` 「소리」): the
//! picture that carries its file, the effect that plays it and the media node that holds its
//! settings, with the steps of the main sequence the effect goes into. A narration and an
//! author's sound are both written with them.

use typecore_ooxml::read_fragment;
use typeslides_model::schema::p;
use typeslides_model::timing::MEDIA_EXTENSION;

use crate::narration::{
    NAMESPACES, is_main, is_main_sequence, is_step_zero, root_children, root_ctn, root_ctn_mut,
    xml_escaped,
};

/// The effect that plays a slide's media: a `mediacall` whose command plays the file from its
/// start.
pub(crate) struct PlayEffect<'a> {
    /// The picture that carries the media.
    pub(crate) spid: &'a str,
    /// How the effect starts (`ST_TLTimeNodeType`).
    pub(crate) node_type: &'static str,
    /// Its delay in milliseconds.
    pub(crate) delay: i64,
    /// The command's duration: the file's length, or 1 ms for one that holds no step.
    pub(crate) length: &'a str,
    /// The numbers of the effect's node and its command's.
    pub(crate) effect: u64,
    pub(crate) command: u64,
}

/// `play` as the time node that holds it.
pub(crate) fn play_effect_xml(play: &PlayEffect<'_>) -> String {
    let PlayEffect {
        spid,
        node_type,
        delay,
        length,
        effect,
        command,
    } = play;
    let length = xml_escaped(length);
    format!(
        r#"<p:par {NAMESPACES}><p:cTn id="{effect}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="{node_type}"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{command}" dur="{length}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>"#
    )
}

/// The node `xml` writes, a `p:par` with its namespaces.
pub(crate) fn parallel(xml: &str) -> Result<p::TimeNodeListChoiceChoice, String> {
    let par: p::TLTimeNodeParallel = read_fragment(xml.as_bytes()).map_err(|e| e.message)?;
    Ok(p::TimeNodeListChoiceChoice::Par(Box::new(par)))
}

/// A group of a step, numbered `id`, that starts with the step and holds the effect `effect`.
pub(crate) fn group_of(id: u64, effect: &str) -> Result<p::TimeNodeListChoiceChoice, String> {
    parallel(&format!(
        r#"<p:par {NAMESPACES}><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effect}</p:childTnLst></p:cTn></p:par>"#
    ))
}

/// What the media node of a slide's sound states.
#[derive(Debug)]
pub(crate) struct MediaNode {
    /// 100000 is the file's own.
    pub(crate) volume: i64,
    pub(crate) muted: bool,
    /// The slides it plays across, its own first.
    pub(crate) slides: u32,
    /// Whether the show leaves its picture out while it is stopped.
    pub(crate) hidden: bool,
    /// Whether it plays again from its start at its end.
    pub(crate) repeated: bool,
    pub(crate) narration: bool,
}

/// Adds the audio node `id` of the shape `spid`, stating `node`, after what the root of `timing`
/// holds.
pub(crate) fn add_media_node(
    timing: &mut p::SlideTiming,
    id: u64,
    spid: &str,
    node: &MediaNode,
) -> Result<(), String> {
    let stated = |yes: bool, attribute: &'static str| if yes { attribute } else { "" };
    let narration = stated(node.narration, r#" isNarration="1""#);
    let muted = stated(node.muted, r#" mute="1""#);
    let hidden = stated(node.hidden, r#" showWhenStopped="0""#);
    let repeated = stated(node.repeated, r#" repeatCount="indefinite""#);
    let slides = match node.slides {
        1 => String::new(),
        n => format!(r#" numSld="{n}""#),
    };
    let volume = node.volume;
    let audio = format!(
        r#"<p:audio {NAMESPACES}{narration}><p:cMediaNode vol="{volume}"{muted}{slides}{hidden}><p:cTn id="{id}"{repeated} fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>"#
    );
    let audio: p::TLMediaNodeAudio = read_fragment(audio.as_bytes()).map_err(|e| e.message)?;
    root_ctn_mut(timing)
        .ok_or("no timing root")?
        .child_tn_lst
        .get_or_insert_with(Box::default)
        .choice
        .push(p::TimeNodeListChoiceChoice::Audio(Box::new(audio)));
    Ok(())
}

/// The steps of the main sequence of `timing`, after the number of the sequence's node. The
/// timing's root and its main sequence are made where it has none, numbered by `id`.
pub(crate) fn main_steps<'t>(
    timing: &'t mut p::SlideTiming,
    id: &mut dyn FnMut() -> u64,
) -> Result<(i64, &'t mut p::TimeNodeList), String> {
    if root_ctn(timing).is_none() {
        let root = format!(
            r#"<p:timing {NAMESPACES}><p:tnLst><p:par><p:cTn id="{}" dur="indefinite" restart="never" nodeType="tmRoot"/></p:par></p:tnLst></p:timing>"#,
            id()
        );
        let read: p::SlideTiming = read_fragment(root.as_bytes()).map_err(|e| e.message)?;
        timing.tn_lst = read.tn_lst;
    }
    let has_main = root_children(timing).is_some_and(|c| c.iter().any(is_main_sequence));
    let root = root_ctn_mut(timing).ok_or("no timing root")?;
    let children = root.child_tn_lst.get_or_insert_with(Box::default);
    if !has_main {
        let seq = format!(
            r#"<p:seq {NAMESPACES} concurrent="1" nextAc="seek"><p:cTn id="{}" dur="indefinite" nodeType="mainSeq"><p:childTnLst/></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#,
            id()
        );
        let seq: p::TLTimeNodeSequence = read_fragment(seq.as_bytes()).map_err(|e| e.message)?;
        children
            .choice
            .insert(0, p::TimeNodeListChoiceChoice::Seq(Box::new(seq)));
    }
    let main = main_sequence_mut(children).ok_or("no main sequence")?;
    let main_id = main.id.unwrap_or(0);
    Ok((main_id, main.child_tn_lst.get_or_insert_with(Box::default)))
}

/// The groups of the step of `steps` that starts with the slide, made where the main sequence
/// `main_id` has none.
pub(crate) fn groups_with_slide<'t>(
    steps: &'t mut p::TimeNodeList,
    main_id: i64,
    id: &mut dyn FnMut() -> u64,
) -> Result<&'t mut p::TimeNodeList, String> {
    if !steps.choice.first().is_some_and(is_step_zero) {
        let step = parallel(&format!(
            r#"<p:par {NAMESPACES}><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="{main_id}"/></p:cond></p:stCondLst><p:childTnLst/></p:cTn></p:par>"#,
            id()
        ))?;
        steps.choice.insert(0, step);
    }
    held(steps.choice.first_mut().ok_or("no step")?)
}

/// What the parallel node `node` holds.
pub(crate) fn held(node: &mut p::TimeNodeListChoiceChoice) -> Result<&mut p::TimeNodeList, String> {
    let p::TimeNodeListChoiceChoice::Par(par) = node else {
        return Err("a step that is not a parallel node".to_string());
    };
    Ok(par
        .c_tn
        .as_deref_mut()
        .ok_or("no step")?
        .child_tn_lst
        .get_or_insert_with(Box::default))
}

/// The main sequence's time node among the timing root's children `list`.
pub(crate) fn main_sequence_mut(
    list: &mut p::TimeNodeList,
) -> Option<&mut p::TLCommonTimeNodeData> {
    list.choice.iter_mut().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Seq(s) if is_main(s) => s.c_tn.as_deref_mut(),
        _ => None,
    })
}

/// A picture that carries a sound: its audio file and its media both name the file (`rIdAudio`,
/// `rIdMedia`), and it is drawn as the icon `rIdIcon`. `numbered` holds the attributes that name
/// it, `frame` is its box (x, y, cx, cy in EMU), none where the caller writes a frame of its own,
/// and `settings` is what its `p14:media` holds. One that is `placed`, the caller stating the
/// placeholder it fills, joins no group and states no geometry, as PowerPoint 16.114 writes one.
pub(crate) fn media_picture_xml(
    numbered: &str,
    frame: Option<(i64, i64, i64, i64)>,
    settings: &str,
    placed: bool,
) -> String {
    let mut shape = frame.map_or_else(String::new, |(x, y, cx, cy)| {
        format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#)
    });
    let locks = if placed {
        r#"noGrp="1" "#
    } else {
        shape.push_str(r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#);
        ""
    };
    // An element without anything in it holds no prop the caller's frame could join.
    if !shape.is_empty() {
        shape = format!("<p:spPr>{shape}</p:spPr>");
    }
    format!(
        r#"<p:pic {NAMESPACES}><p:nvPicPr><p:cNvPr {numbered}><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks {locks}noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:audioFile r:link="rIdAudio"/><p:extLst><p:ext uri="{MEDIA_EXTENSION}"><p14:media r:embed="rIdMedia">{settings}</p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdIcon"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>{shape}</p:pic>"#
    )
}
