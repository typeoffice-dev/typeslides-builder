//! A slide's sound (`docs/design/playback.md`, 「소리」): its media objects (`p:pic` carrying
//! `a:audioFile` or `a:videoFile` and `p14:media`), what the media nodes under the timing root
//! state about them (`p:audio`, `p:video`, `p:cMediaNode`), the transition's sound
//! (`p:sndAc`), the sounds and highlight of the shapes' hyperlinks, and the shapes that show a
//! live camera feed (cameo). The builder decodes no media: a file is named by its deck path or
//! its address, and the viewer plays it in the player of decision D4.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::schema::{p, p14, p232};
use typeslides_model::timing::MEDIA_EXTENSION;

use crate::laser::time_offset;
use crate::targets::made_from;
use crate::timeline::Level;
use crate::transition::stated;

/// Where a media file is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaSource {
    /// A file of the deck, by deck path; its bytes are in [`Deck::assets`].
    Embedded(String),
    /// A file outside the package, by the address the relationship states (`TargetMode="External"`).
    Linked(String),
}

impl MediaSource {
    /// Whether the source is an address on the web (`http`, `https`): an online sound or video,
    /// which plays only when a person presses it ([`crate::MediaClock`]).
    #[must_use]
    pub fn online(&self) -> bool {
        match self {
            Self::Linked(url) => {
                let lower = url.to_ascii_lowercase();
                lower.starts_with("https://") || lower.starts_with("http://")
            }
            Self::Embedded(_) => false,
        }
    }
}

/// Whether a media object is a sound or a video.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Audio,
    Video,
}

/// A caption track of a video (`p173:track` in `p173:tracksInfo`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionTrack {
    pub label: String,
    /// The language tag (`lang`), when stated.
    pub lang: Option<String>,
    /// The WebVTT file.
    pub source: MediaSource,
}

/// A named point of a media file (`p14:bmk`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub name: String,
    /// From the file's start, in ms.
    pub at: f64,
}

/// A media object of a slide and what its media node states about how it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaObject {
    /// `p:cNvPr@id` of the picture.
    pub spid: String,
    pub kind: MediaKind,
    pub source: MediaSource,
    /// Time not played at the file's start and end (`p14:trim`), in ms.
    pub trim: (f64, f64),
    /// The fade in and out over the played span (`p14:fade`), in ms.
    pub fade: (f64, f64),
    pub bookmarks: Vec<Bookmark>,
    pub captions: Arc<[CaptionTrack]>,
    /// The gain of `p:cMediaNode@vol`, 0 to 1 (ECMA-376 Part 1, 19.5.29: 50% by default).
    pub volume: f64,
    pub mute: bool,
    /// The slides the media plays across, in show order, its own first (`numSld`, 1 by default).
    pub slides: u32,
    /// Whether the picture is drawn while the media is stopped (`showWhenStopped`).
    pub shown_when_stopped: bool,
    /// Whether a video plays over the whole screen (`p:video@fullScrn`).
    pub full_screen: bool,
    /// How many times the trimmed span plays (`repeatCount` of the node's `p:cTn`, in plays);
    /// `None` for `indefinite`.
    pub plays: Option<f64>,
    /// A recorded narration (`p:audio@isNarration`, or `p15:isNarration` on the picture),
    /// which plays only when the show plays narrations.
    pub narration: bool,
    /// The events of the slide that end its node.
    pub ends: MediaEnds,
}

impl MediaObject {
    /// The point of the part the trim leaves, `part` ms long, once `played` ms of its plays have
    /// passed: the part's end once they are over.
    pub(crate) fn in_part(&self, played: f64, part: Option<f64>) -> f64 {
        match part.filter(|part| *part > 0.0) {
            Some(part) if self.plays.is_some_and(|plays| played >= part * plays) => part,
            Some(part) => played % part,
            None => played,
        }
    }

    /// How loud the media object states it plays: its volume, or 0 where it is muted.
    pub(crate) fn loudness(&self) -> f64 {
        if self.mute { 0.0 } else { self.volume }
    }

    /// The gain `at` ms into that part played at `loudness`: that times the fades over it
    /// (docs/design/playback.md, 「소리」 「재생」).
    pub(crate) fn gain_at(&self, loudness: f64, at: f64, part: Option<f64>) -> f64 {
        let (fade_in, fade_out) = self.fade;
        let mut gain = loudness;
        if fade_in > 0.0 && at < fade_in {
            gain *= at / fade_in;
        }
        if let Some(part) = part
            && fade_out > 0.0
            && at > part - fade_out
        {
            gain *= ((part - at) / fade_out).max(0.0);
        }
        gain.clamp(0.0, 1.0)
    }
}

/// The events of the slide that end a media node (the conditions of its `p:endCondLst` on
/// `p:sldTgt`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaEnds {
    /// The show's next click (`onNext`).
    pub next: bool,
    /// The show going back a step (`onPrev`).
    pub previous: bool,
    /// An effect stopping the sounds playing (`onStopAudio`).
    pub sounds_stopped: bool,
}

impl MediaEnds {
    /// What ends the media node `ctn`; an `indefinite` delay after an event never comes.
    fn of(ctn: &p::TLCommonTimeNodeData) -> Self {
        let conds = ctn.end_cond_lst.as_deref().map_or(&[][..], |l| &l.cond[..]);
        let on = |evt: p::TLTriggerEvent| {
            conds.iter().any(|cond| {
                cond.evt.as_ref() == Some(&evt)
                    && !matches!(cond.delay, Some(p::TLTime::TLTimeIndefinite(_)))
            })
        };
        Self {
            next: on(p::TLTriggerEvent::OnNext),
            previous: on(p::TLTriggerEvent::OnPrev),
            sounds_stopped: on(p::TLTriggerEvent::OnStopAudio),
        }
    }
}

/// A sound file a transition or a hyperlink plays (`a:snd`, an embedded WAV file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectSound {
    pub source: MediaSource,
    /// The name the deck gives the sound (`name`).
    pub name: Option<String>,
    /// Whether it repeats until the next sound event (`p:stSnd@loop`).
    pub looped: bool,
}

/// What a transition does to sound when it starts (`p:sndAc`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransitionSound {
    /// `p:stSnd`: start this sound.
    Start(EffectSound),
    /// `p:endSnd`: stop the sound playing.
    Stop,
}

impl TransitionSound {
    /// What `transition`, of a slide whose relationships are `rels`, does to sound; none
    /// when it leaves it alone or names a file the slide does not hold.
    #[must_use]
    pub fn of(transition: &p::SlideTransition, rels: &[Relationship]) -> Option<Self> {
        match transition.snd_ac.as_deref()?.choice.as_ref()? {
            p::TransitionSoundActionChoiceChoice::StSnd(start) => {
                let mut sound = effect_sound(start.snd.as_deref()?, rels)?;
                sound.looped = start.loop_.unwrap_or(false);
                Some(Self::Start(sound))
            }
            p::TransitionSoundActionChoiceChoice::EndSnd(_) => Some(Self::Stop),
        }
    }
}

/// What a click or a pointer over a shape's hyperlink does besides following it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkFeedback {
    /// The sound it plays (`a:snd`).
    pub sound: Option<EffectSound>,
    /// Whether it stops the sound playing (`endSnd`).
    pub stops_sound: bool,
    /// Whether the shape is highlighted (`highlightClick`): while clicked, or while the pointer is
    /// over it for a link of the pointer.
    pub highlight: bool,
    /// Whether the hyperlink plays and pauses the shape's media (`ppaction://media`).
    pub media: bool,
}

/// A slide's sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideSound {
    /// The media objects, by `p:cNvPr@id`.
    pub media: BTreeMap<String, Arc<MediaObject>>,
    pub transition: Option<TransitionSound>,
    /// What clicking each shape's hyperlink does, by `p:cNvPr@id`.
    pub clicks: BTreeMap<String, LinkFeedback>,
    /// What moving the pointer onto each shape does (`a:hlinkHover`), by `p:cNvPr@id`.
    pub hovers: BTreeMap<String, LinkFeedback>,
    /// The shapes that show the presenter's camera (`p232:cameo`), by `p:cNvPr@id`.
    pub cameos: Vec<String>,
    /// The sound files effects play (`p:sndTgt`), by the relationship that names each; those of
    /// the layout and the master by theirs after `layout:` and `master:`.
    pub effect_sounds: BTreeMap<String, EffectSound>,
}

/// The gain of a media node that states no `vol` (ECMA-376 Part 1, 19.5.29).
const DEFAULT_VOLUME: f64 = 0.5;

impl SlideSound {
    /// The sound of slide `index` of `deck`; empty when the deck holds no such slide.
    #[must_use]
    pub fn read(deck: &Deck, index: usize) -> Self {
        let mut out = Self::default();
        let Some(slide) = deck.slides.get(index) else {
            return out;
        };
        let rels = &slide.rels;
        if let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        {
            walk(tree, rels, &mut out);
        }
        if let Some(timing) = slide.slide.timing.as_deref() {
            nodes(timing, &mut out.media);
        }
        out.effect_sounds = effect_sounds(deck, index);
        out.transition = stated(deck, slide).and_then(|(t, rels)| TransitionSound::of(t, rels));
        out
    }
}

/// The sound files the effects of slide `index` of `deck` can play, its own and those of its
/// layout and master, as [`Level::sound`] names them: an effect's sound names its file by a
/// relationship of the audio kind of the part it stands in.
pub(crate) fn effect_sounds(deck: &Deck, index: usize) -> BTreeMap<String, EffectSound> {
    let Some(slide) = deck.slides.get(index) else {
        return BTreeMap::new();
    };
    let mut parts = vec![(Level::Slide, &slide.rels[..])];
    if let Some((m, l)) = made_from(deck, slide) {
        let master = &deck.masters[m];
        parts.push((Level::Layout, &master.layouts[l].rels[..]));
        parts.push((Level::Master, &master.rels[..]));
    }
    let mut sounds = BTreeMap::new();
    for (level, rels) in parts {
        for rel in rels.iter().filter(|r| r.kind == RelKind::Audio) {
            if let Some(source) = led_to(rel) {
                let sound = EffectSound {
                    source,
                    name: None,
                    looped: false,
                };
                sounds.entry(level.sound(&rel.id)).or_insert(sound);
            }
        }
    }
    sounds
}

fn source(id: &str, rels: &[Relationship]) -> Option<MediaSource> {
    rels.iter().find(|r| r.id == id).and_then(led_to)
}

/// The media file `rel` leads to.
fn led_to(rel: &Relationship) -> Option<MediaSource> {
    match &rel.target {
        RelTarget::Asset(path) => Some(MediaSource::Embedded(path.clone())),
        RelTarget::External(url) => Some(MediaSource::Linked(url.clone())),
        _ => None,
    }
}

fn effect_sound(snd: &a::EmbeddedWAVAudioFile, rels: &[Relationship]) -> Option<EffectSound> {
    Some(EffectSound {
        source: source(snd.r_embed.as_deref()?, rels)?,
        name: snd.name.clone(),
        looped: false,
    })
}

fn feedback(link: &a::Hyperlink, rels: &[Relationship]) -> LinkFeedback {
    LinkFeedback {
        sound: link.snd.as_deref().and_then(|s| effect_sound(s, rels)),
        stops_sound: link.end_snd.unwrap_or(false),
        highlight: link.highlight_click.unwrap_or(false),
        media: link.action.as_deref() == Some("ppaction://media"),
    }
}

fn walk(group: &p::GroupShape, rels: &[Relationship], out: &mut SlideSound) {
    for child in &group.choice {
        let (c_nv_pr, nv_pr) = match child {
            p::GroupShapeChoiceChoice::Sp(s) => {
                let n = s.nv_sp_pr.as_deref();
                (
                    n.and_then(|n| n.c_nv_pr.as_deref()),
                    n.and_then(|n| n.nv_pr.as_deref()),
                )
            }
            p::GroupShapeChoiceChoice::Pic(s) => {
                let n = s.nv_pic_pr.as_deref();
                (
                    n.and_then(|n| n.c_nv_pr.as_deref()),
                    n.and_then(|n| n.nv_pr.as_deref()),
                )
            }
            p::GroupShapeChoiceChoice::GraphicFrame(s) => {
                let n = s.nv_graphic_frame_pr.as_deref();
                (
                    n.and_then(|n| n.c_nv_pr.as_deref()),
                    n.and_then(|n| n.nv_pr.as_deref()),
                )
            }
            p::GroupShapeChoiceChoice::CxnSp(s) => {
                let n = s.nv_cxn_sp_pr.as_deref();
                (
                    n.and_then(|n| n.c_nv_pr.as_deref()),
                    n.and_then(|n| n.nv_pr.as_deref()),
                )
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                if let Some(c) = g.nv_grp_sp_pr.as_deref().and_then(|n| n.c_nv_pr.as_deref()) {
                    links(c, rels, out);
                }
                walk(g, rels, out);
                continue;
            }
            _ => continue,
        };
        let Some(c_nv_pr) = c_nv_pr else {
            continue;
        };
        links(c_nv_pr, rels, out);
        let Some(spid) = c_nv_pr.id.map(|id| id.to_string()) else {
            continue;
        };
        let Some(nv_pr) = nv_pr else {
            continue;
        };
        if is_cameo(nv_pr) {
            out.cameos.push(spid.clone());
        }
        if let p::GroupShapeChoiceChoice::Pic(_) = child
            && let Some(media) = media_object(&spid, nv_pr, rels)
        {
            out.media.insert(spid, Arc::new(media));
        }
    }
}

fn links(c_nv_pr: &a::NonVisualDrawingProps, rels: &[Relationship], out: &mut SlideSound) {
    let Some(spid) = c_nv_pr.id.map(|id| id.to_string()) else {
        return;
    };
    if let Some(click) = c_nv_pr.hlink_click.as_deref() {
        let f = feedback(click, rels);
        if f != LinkFeedback::default() {
            out.clicks.insert(spid.clone(), f);
        }
    }
    if let Some(hover) = c_nv_pr.hlink_hover.as_deref() {
        let f = feedback(hover, rels);
        if f != LinkFeedback::default() {
            out.hovers.insert(spid, f);
        }
    }
}

/// Whether the shape is a cameo placeholder (`p232:phTypeExt` with `p232:cameo`).
fn is_cameo(nv_pr: &p::ApplicationNonVisualDrawingProps) -> bool {
    let Some(list) = nv_pr.ph.as_deref().and_then(|ph| ph.ext_lst.as_deref()) else {
        return false;
    };
    list.ext.iter().flat_map(|e| &e.content).any(|c| {
        let p::ExtensionContentChoice::PhTypeExt(ext) = c else {
            return false;
        };
        matches!(
            ext.type_.as_deref().and_then(|t| t.choice.as_ref()),
            Some(p232::PlaceholderTypeACBChoiceChoice::Cameo(_))
        )
    })
}

fn media_object(
    spid: &str,
    nv_pr: &p::ApplicationNonVisualDrawingProps,
    rels: &[Relationship],
) -> Option<MediaObject> {
    let (kind, link) = match nv_pr.choice.as_ref()? {
        p::ApplicationNonVisualDrawingPropsChoiceChoice::AudioFile(f) => {
            (MediaKind::Audio, f.r_link.as_deref())
        }
        p::ApplicationNonVisualDrawingPropsChoiceChoice::VideoFile(f) => {
            (MediaKind::Video, f.r_link.as_deref())
        }
        p::ApplicationNonVisualDrawingPropsChoiceChoice::QuickTimeFile(f) => {
            (MediaKind::Video, f.r_link.as_deref())
        }
        _ => return None,
    };
    let media = nv_pr.ext_lst.as_deref().and_then(|l| {
        l.ext
            .iter()
            .filter(|e| e.uri.as_deref() == Some(MEDIA_EXTENSION))
            .find_map(|e| e.media.as_deref())
    });
    // The embedded copy plays when there is one; the link names the original file.
    let source = media
        .and_then(|m| m.r_embed.as_deref())
        .and_then(|id| source(id, rels))
        .or_else(|| {
            media
                .and_then(|m| m.r_link.as_deref())
                .and_then(|id| source(id, rels))
        })
        .or_else(|| link.and_then(|id| source(id, rels)))?;
    let ms = |v: Option<&String>| v.and_then(|t| time_offset(t)).unwrap_or(0.0);
    let trim = media.and_then(|m| m.trim.as_deref());
    let fade = media.and_then(|m| m.fade.as_deref());
    Some(MediaObject {
        spid: spid.to_owned(),
        kind,
        source,
        trim: (
            ms(trim.and_then(|t| t.st.as_ref())),
            ms(trim.and_then(|t| t.end.as_ref())),
        ),
        fade: (
            ms(fade.and_then(|f| f.in_.as_ref())),
            ms(fade.and_then(|f| f.out.as_ref())),
        ),
        bookmarks: media.map(bookmarks).unwrap_or_default(),
        captions: media.map(|m| captions(m, rels)).unwrap_or_default(),
        volume: DEFAULT_VOLUME,
        mute: false,
        slides: 1,
        shown_when_stopped: true,
        full_screen: false,
        plays: Some(1.0),
        narration: false,
        ends: MediaEnds::default(),
    })
}

fn bookmarks(media: &p14::Media) -> Vec<Bookmark> {
    let mut out: Vec<Bookmark> = media
        .bmk_lst
        .as_deref()
        .map_or(&[][..], |l| &l.bmk[..])
        .iter()
        .filter_map(|b| {
            Some(Bookmark {
                name: b.name.clone()?,
                at: time_offset(b.time.as_deref()?)?,
            })
        })
        .collect();
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

fn captions(media: &p14::Media, rels: &[Relationship]) -> Arc<[CaptionTrack]> {
    let Some(list) = media.ext_lst.as_deref() else {
        return Arc::default();
    };
    list.ext
        .iter()
        .flat_map(|e| &e.content)
        .filter_map(|c| match c {
            p::ExtensionContentChoice::TracksInfo(info) => info.track_lst.as_deref(),
            _ => None,
        })
        .flat_map(|l| &l.track)
        .filter_map(|t| {
            let id = t.r_embed.as_deref().or(t.r_link.as_deref())?;
            Some(CaptionTrack {
                label: t.label.clone().unwrap_or_default(),
                lang: t.lang.clone(),
                source: source(id, rels)?,
            })
        })
        .collect()
}

/// What the media nodes under the timing root state about the media objects they name.
fn nodes(timing: &p::SlideTiming, media: &mut BTreeMap<String, Arc<MediaObject>>) {
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    for root in roots {
        let p::TimeNodeListChoiceChoice::Par(root) = root else {
            continue;
        };
        let children = root
            .c_tn
            .as_deref()
            .and_then(|c| c.child_tn_lst.as_deref())
            .map_or(&[][..], |l| &l.choice[..]);
        for child in children {
            let (node, full_screen, narration) = match child {
                p::TimeNodeListChoiceChoice::Audio(a) => (
                    a.c_media_node.as_deref(),
                    false,
                    a.is_narration.unwrap_or(false),
                ),
                p::TimeNodeListChoiceChoice::Video(v) => (
                    v.c_media_node.as_deref(),
                    v.full_scrn.unwrap_or(false),
                    false,
                ),
                _ => continue,
            };
            let Some(node) = node else {
                continue;
            };
            let spid = match node.tgt_el.as_deref().and_then(|t| t.choice.as_ref()) {
                Some(p::TLTimeTargetElementChoiceChoice::SpTgt(sp)) => sp.spid.clone(),
                _ => None,
            };
            let Some(object) = spid.and_then(|s| media.get_mut(&s)) else {
                continue;
            };
            let object = Arc::make_mut(object);
            object.volume = node
                .vol
                .map_or(DEFAULT_VOLUME, |v| (v.0 as f64 / 100_000.0).clamp(0.0, 1.0));
            object.mute = node.mute.unwrap_or(false);
            object.slides = node
                .num_sld
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(1)
                .max(1);
            object.shown_when_stopped = node.show_when_stopped.unwrap_or(true);
            object.full_screen = full_screen;
            object.narration |= narration;
            object.plays = match node.c_tn.as_deref().and_then(|c| c.repeat_count.as_ref()) {
                Some(p::TLTime::TLTimeIndefinite(_)) => None,
                Some(p::TLTime::Integer(n)) => Some((*n as f64 / 1000.0).max(0.0)),
                _ => Some(1.0),
            };
            object.ends = node.c_tn.as_deref().map(MediaEnds::of).unwrap_or_default();
        }
    }
}
