//! The click link of an element (`hyperlink`) and of a run (`href`), written as the
//! `a:hlinkClick` it stands for, and the link an element follows when the pointer comes onto
//! it (`hoverHyperlink`, `a:hlinkHover`), each read back from one (components.md 「하이퍼링크」).
//!
//! A link is a target, a move through the show or a custom show, each with an optional screen
//! tip:
//!
//! - a string, or `{ to, tooltip }`: an address, a file of the deck, or `slide:<key>` (the
//!   relationship names the target; a slide adds the slide jump action);
//! - `{ jump, tooltip }`: the first, last, next or previous slide, the slide viewed last, or
//!   the end of the show (`ppaction://hlinkshowjump?jump=…`, no relationship), or `none`: a
//!   click that does nothing (`ppaction://noaction`, as PowerPoint writes on an action button
//!   given no action);
//! - `{ show, back, tooltip }`: the custom show whose `p:custShow@id` is `show`, coming back
//!   to the slide that held the link when `back` (`ppaction://customshow?id=…&return=true`,
//!   no relationship).
//!
//! Each object form takes `highlight: true` too, the click shown pressed
//! (`highlightClick="1"`, which PowerPoint writes on every action button it draws); false is
//! the default and writes nothing. Each object form also names the sound the link makes:
//! `sound`, a WAV file of the deck (`a:snd`, named by its file), or `stopSound: true`, which
//! stops the sound playing (`endSnd="1"`).

use super::*;

/// The action of a link to a slide of the deck.
const SLIDE_JUMP: &str = "ppaction://hlinksldjump";

/// The action of a move through the show, before its `jump` value.
const SHOW_JUMP: &str = "ppaction://hlinkshowjump?jump=";

/// The action of a link to a custom show, before its id.
const CUSTOM_SHOW: &str = "ppaction://customshow?id=";

/// What a custom show link adds to come back to the slide that held it.
const RETURN: &str = "&return=true";

/// The action of a click that does nothing, the link's `jump` `none`.
const NO_ACTION: &str = "ppaction://noaction";

/// The `jump` of a click that does nothing.
const NONE: &str = "none";

/// The moves through the show a link names, as the convenience writes them and as the
/// action's `jump` value states them.
const JUMPS: [(&str, &str); 6] = [
    ("first", "firstslide"),
    ("last", "lastslide"),
    ("next", "nextslide"),
    ("previous", "previousslide"),
    ("lastViewed", "lastslideviewed"),
    ("end", "endshow"),
];

/// What a link object that names no target, move or show is told.
const FORMS: &str = "a hyperlink is an address, a file or slide:<key>, or { to }, { jump } or { show }, each with an optional tooltip, highlight and sound or stopSound";

/// The props whose value is a link: the one a click on an element follows, the one the pointer
/// coming onto it follows, and a run's.
pub const LINK_PROPS: [&str; 3] = ["hyperlink", "hoverHyperlink", "href"];

/// The entries every object form of a link takes beside those that say where it leads.
pub const LINK_ENTRIES: [&str; 4] = ["tooltip", "highlight", "sound", "stopSound"];

/// What a link does to sound.
#[derive(Clone, Copy)]
enum Sound<'a> {
    /// It leaves the sound alone.
    None,
    /// It starts the WAV file of the deck at this path.
    Start(&'a str),
    /// It stops the sound playing.
    Stop,
}

/// The name PowerPoint gives a sound: its file's.
fn sound_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The sound the link object `link` states.
fn sound(link: &BTreeMap<String, Prop>) -> Result<Sound<'_>, Problem> {
    let stops = match link.get("stopSound") {
        None | Some(Prop::Bool(false)) => false,
        Some(Prop::Bool(true)) => true,
        Some(_) => return Err(bad("a hyperlink's stopSound is true or false")),
    };
    match (link.get("sound"), stops) {
        (None, false) => Ok(Sound::None),
        (None, true) => Ok(Sound::Stop),
        (Some(Prop::String(file)), false) if !file.is_empty() => Ok(Sound::Start(file)),
        (Some(Prop::String(file)), true) if !file.is_empty() => {
            Err(bad("a hyperlink takes a sound or stopSound, not both"))
        }
        (Some(_), _) => Err(bad("a hyperlink's sound is a WAV file of the deck")),
    }
}

/// The `a:hlinkClick` or `a:hlinkHover` props of the link `value`.
pub(super) fn hyperlink(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(target) => Ok(to(target, None)),
        Prop::Object(link) => {
            let tooltip = match link.get("tooltip") {
                None => None,
                Some(Prop::String(t)) => Some(t.as_str()),
                Some(_) => return Err(bad("a hyperlink's tooltip is text")),
            };
            let highlight = match link.get("highlight") {
                None | Some(Prop::Bool(false)) => false,
                Some(Prop::Bool(true)) => true,
                Some(_) => return Err(bad("a hyperlink's highlight is true or false")),
            };
            let sound = sound(link)?;
            let named = ["to", "jump", "show"]
                .iter()
                .filter(|k| link.contains_key(**k))
                .count();
            if named != 1 {
                return Err(bad(FORMS));
            }
            let own: &[&str] = if link.contains_key("show") {
                &["show", "back"]
            } else if link.contains_key("jump") {
                &["jump"]
            } else {
                &["to"]
            };
            if let Some(other) = link
                .keys()
                .find(|k| !own.contains(&k.as_str()) && !LINK_ENTRIES.contains(&k.as_str()))
            {
                return Err(bad(format!("a hyperlink takes no {other} here: {FORMS}")));
            }
            let click = match (link.get("to"), link.get("jump"), link.get("show")) {
                (Some(Prop::String(target)), _, _) => to(target, tooltip),
                (_, Some(Prop::String(jump)), _) if jump == NONE => {
                    no_relationship(NO_ACTION, tooltip)
                }
                (_, Some(Prop::String(jump)), _) => {
                    let Some((_, value)) = JUMPS.iter().find(|(name, _)| name == jump) else {
                        return Err(bad(format!(
                            "a hyperlink's jump is one of {}, {NONE}",
                            JUMPS.map(|(n, _)| n).join(", ")
                        )));
                    };
                    no_relationship(&format!("{SHOW_JUMP}{value}"), tooltip)
                }
                (_, _, Some(Prop::Number(id))) if id.fract() == 0.0 && *id >= 0.0 => {
                    let back = match link.get("back") {
                        None | Some(Prop::Bool(false)) => "",
                        Some(Prop::Bool(true)) => RETURN,
                        Some(_) => return Err(bad("a hyperlink's back is true or false")),
                    };
                    no_relationship(&format!("{CUSTOM_SHOW}{}{back}", *id as u64), tooltip)
                }
                (_, _, Some(_)) => return Err(bad("a hyperlink's show is a custom show's id")),
                _ => return Err(bad(FORMS)),
            };
            Ok(answered(click, highlight, sound))
        }
        _ => Err(bad(FORMS)),
    }
}

/// The link props `link` with what the show answers it with: the element shown pressed where
/// `highlight`, and `sound`.
fn answered(link: Prop, highlight: bool, sound: Sound<'_>) -> Prop {
    let Prop::Object(mut o) = link else {
        return link;
    };
    if highlight {
        o.insert("highlightClick".into(), Prop::Bool(true));
    }
    match sound {
        Sound::None => {}
        Sound::Start(file) => {
            let snd = vec![("rEmbed", s(file)), ("name", s(sound_name(file)))];
            o.insert("snd".into(), obj(snd));
        }
        Sound::Stop => {
            o.insert("endSnd".into(), Prop::Bool(true));
        }
    }
    Prop::Object(o)
}

/// A link to `target`, the slide jump action added for a slide.
fn to(target: &str, tooltip: Option<&str>) -> Prop {
    let mut link = vec![("rId", s(target))];
    if target.starts_with("slide:") {
        link.push(("action", s(SLIDE_JUMP)));
    }
    if let Some(t) = tooltip {
        link.push(("tooltip", s(t)));
    }
    obj(link)
}

/// A link that names no relationship: the action alone, as PowerPoint writes it with an empty
/// `r:id`.
fn no_relationship(action: &str, tooltip: Option<&str>) -> Prop {
    let mut link = vec![("rId", s("")), ("action", s(action))];
    if let Some(t) = tooltip {
        link.push(("tooltip", s(t)));
    }
    obj(link)
}

/// The link the `a:hlinkClick` or `a:hlinkHover` props `v` state, when they state nothing but what
/// [`hyperlink`] writes: a string for a target without a tooltip, else the object.
pub(crate) fn folded_link(v: &Prop) -> Option<Prop> {
    let Prop::Object(o) = v else { return None };
    let Some(Prop::String(target)) = o.get("rId") else {
        return None;
    };
    let tooltip = match o.get("tooltip") {
        None => None,
        Some(Prop::String(t)) => Some(t.clone()),
        Some(_) => return None,
    };
    let action = match o.get("action") {
        None => None,
        Some(Prop::String(a)) => Some(a.as_str()),
        Some(_) => return None,
    };
    // Only the highlight the convenience writes: `highlightClick` set; a stated false is no
    // form's and stays as it is.
    let highlight = match o.get("highlightClick") {
        None => false,
        Some(Prop::Bool(true)) => true,
        Some(_) => return None,
    };
    // Only a sound the convenience writes: one file named as the file is, or the stop.
    let sound = match (o.get("snd"), o.get("endSnd")) {
        (None, None) => None,
        (None, Some(Prop::Bool(true))) => Some(("stopSound", Prop::Bool(true))),
        (Some(Prop::Object(snd)), None) if snd.len() == 2 => {
            let (Some(Prop::String(file)), Some(Prop::String(name))) =
                (snd.get("rEmbed"), snd.get("name"))
            else {
                return None;
            };
            if file.is_empty() || name != sound_name(file) {
                return None;
            }
            Some(("sound", s(file)))
        }
        _ => return None,
    };
    let stated = 1
        + usize::from(action.is_some())
        + usize::from(tooltip.is_some())
        + usize::from(highlight)
        + usize::from(sound.is_some());
    if o.len() != stated {
        return None;
    }
    let mut link: Vec<(&str, Prop)> = match (target.as_str(), action) {
        ("", Some(NO_ACTION)) => vec![("jump", s(NONE))],
        ("", Some(action)) => {
            if let Some(value) = action.strip_prefix(SHOW_JUMP) {
                let (name, _) = JUMPS.iter().find(|(_, v)| *v == value)?;
                vec![("jump", s(name))]
            } else {
                let rest = action.strip_prefix(CUSTOM_SHOW)?;
                let (id, back) = match rest.strip_suffix(RETURN) {
                    Some(id) => (id, true),
                    None => (rest, false),
                };
                let n: u64 = id.parse().ok()?;
                // The id as the convenience writes it: digits only, no sign or leading zero.
                if n.to_string() != id {
                    return None;
                }
                let mut show = vec![("show", Prop::Number(n as f64))];
                if back {
                    show.push(("back", Prop::Bool(true)));
                }
                show
            }
        }
        ("", None) => return None,
        (target, action) => {
            let expected = target.starts_with("slide:").then_some(SLIDE_JUMP);
            if action != expected {
                return None;
            }
            if tooltip.is_none() && !highlight && sound.is_none() {
                return Some(s(target));
            }
            vec![("to", s(target))]
        }
    };
    if let Some(t) = tooltip {
        link.push(("tooltip", Prop::String(t)));
    }
    if highlight {
        link.push(("highlight", Prop::Bool(true)));
    }
    link.extend(sound);
    Some(obj(link))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(entries: &[(&str, Prop)]) -> Prop {
        obj(entries.to_vec())
    }

    #[test]
    fn each_form_writes_the_click_powerpoint_reads_and_folds_back() {
        let cases: Vec<(Prop, Prop)> = vec![
            (
                s("https://example.com/"),
                o(&[("rId", s("https://example.com/"))]),
            ),
            (
                s("slide:end"),
                o(&[("rId", s("slide:end")), ("action", s(SLIDE_JUMP))]),
            ),
            (
                o(&[("to", s("img/a.png")), ("tooltip", s("팁"))]),
                o(&[("rId", s("img/a.png")), ("tooltip", s("팁"))]),
            ),
            (
                o(&[("jump", s("first"))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://hlinkshowjump?jump=firstslide")),
                ]),
            ),
            (
                o(&[("jump", s("lastViewed")), ("tooltip", s("뒤로"))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://hlinkshowjump?jump=lastslideviewed")),
                    ("tooltip", s("뒤로")),
                ]),
            ),
            (
                o(&[("show", Prop::Number(2.0)), ("back", Prop::Bool(true))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://customshow?id=2&return=true")),
                ]),
            ),
            (
                o(&[("show", Prop::Number(0.0))]),
                o(&[("rId", s("")), ("action", s("ppaction://customshow?id=0"))]),
            ),
            // An action button as PowerPoint 16.114 writes it (measured): a move or no action,
            // each shown pressed while clicked.
            (
                o(&[("jump", s("previous")), ("highlight", Prop::Bool(true))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://hlinkshowjump?jump=previousslide")),
                    ("highlightClick", Prop::Bool(true)),
                ]),
            ),
            (
                o(&[("jump", s("none")), ("highlight", Prop::Bool(true))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://noaction")),
                    ("highlightClick", Prop::Bool(true)),
                ]),
            ),
            (
                o(&[("jump", s("none"))]),
                o(&[("rId", s("")), ("action", s("ppaction://noaction"))]),
            ),
            (
                o(&[
                    ("to", s("https://example.com/")),
                    ("highlight", Prop::Bool(true)),
                ]),
                o(&[
                    ("rId", s("https://example.com/")),
                    ("highlightClick", Prop::Bool(true)),
                ]),
            ),
            (
                o(&[("jump", s("none")), ("sound", s("media/chimes.wav"))]),
                o(&[
                    ("rId", s("")),
                    ("action", s("ppaction://noaction")),
                    (
                        "snd",
                        o(&[("rEmbed", s("media/chimes.wav")), ("name", s("chimes.wav"))]),
                    ),
                ]),
            ),
            (
                o(&[("to", s("slide:end")), ("stopSound", Prop::Bool(true))]),
                o(&[
                    ("rId", s("slide:end")),
                    ("action", s(SLIDE_JUMP)),
                    ("endSnd", Prop::Bool(true)),
                ]),
            ),
        ];
        for (link, click) in cases {
            assert_eq!(hyperlink(&link).as_ref(), Ok(&click), "{link:?}");
            assert_eq!(folded_link(&click), Some(link.clone()), "{click:?}");
        }
        // `{ to }` without a tip writes what the string writes, and folds to the string; a
        // highlight stated false writes nothing either.
        let plain = hyperlink(&o(&[("to", s("https://example.com/"))])).unwrap();
        assert_eq!(folded_link(&plain), Some(s("https://example.com/")));
        let off = hyperlink(&o(&[("jump", s("next")), ("highlight", Prop::Bool(false))])).unwrap();
        assert_eq!(folded_link(&off), Some(o(&[("jump", s("next"))])));
    }

    #[test]
    fn a_click_the_conveniences_do_not_write_stays_as_it_is() {
        for click in [
            // A media picture's click: no link.
            o(&[("rId", s("")), ("action", s("ppaction://media"))]),
            // The clipboard's slide jump by number, with no relationship.
            o(&[
                ("rId", s("")),
                ("action", s("ppaction://hlinksldjump?num=2")),
            ]),
            o(&[("rId", s(""))]),
            // A highlight stated off is no form's: the convenience writes none.
            o(&[
                ("rId", s("")),
                ("action", s(NO_ACTION)),
                ("highlightClick", Prop::Bool(false)),
            ]),
            o(&[("rId", s("https://x.org/")), ("history", Prop::Bool(false))]),
            // A sound named otherwise than its file keeps its name.
            o(&[
                ("rId", s("")),
                ("action", s(NO_ACTION)),
                (
                    "snd",
                    o(&[("rEmbed", s("media/audio1.wav")), ("name", s("chimes.wav"))]),
                ),
            ]),
            o(&[("rId", s("slide:a"))]),
            o(&[
                ("rId", s("")),
                ("action", s("ppaction://hlinkshowjump?jump=sideways")),
            ]),
            o(&[("rId", s("")), ("action", s("ppaction://customshow?id=01"))]),
        ] {
            assert_eq!(folded_link(&click), None, "{click:?}");
        }
    }

    #[test]
    fn a_link_that_names_no_target_or_two_is_refused() {
        for link in [
            o(&[]),
            o(&[("tooltip", s("팁"))]),
            o(&[("to", s("a")), ("jump", s("next"))]),
            o(&[("jump", s("sideways"))]),
            o(&[("show", Prop::Number(1.5))]),
            o(&[("show", s("요약"))]),
            o(&[("jump", s("next")), ("back", Prop::Bool(true))]),
            o(&[("to", s("a")), ("tooltip", Prop::Number(1.0))]),
            o(&[("jump", s("none")), ("highlight", s("yes"))]),
            o(&[("jump", s("none")), ("sound", s(""))]),
            o(&[("jump", s("none")), ("sound", Prop::Bool(true))]),
            o(&[
                ("jump", s("none")),
                ("sound", s("media/a.wav")),
                ("stopSound", Prop::Bool(true)),
            ]),
            Prop::Bool(true),
        ] {
            assert!(hyperlink(&link).is_err(), "{link:?}");
        }
    }
}
