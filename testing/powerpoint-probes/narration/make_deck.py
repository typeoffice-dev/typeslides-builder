"""Writes the narration probe decks (README.md): seven slides over latin-bullets.pptx's masters, each
with its own flat background so a movie frame names its slide by one pixel, and each sound a pure
tone of its own frequency so the movie's audio names the clip that plays.

Usage: python3 -I make_deck.py <out-dir>
Writes narration-on.pptx (`showNarration="1"`), narration-off.pptx (`showNarration="0"`) and
narration-unset.pptx (`p:showPr` without the attribute) with cases.json naming their slides, their
backgrounds and the tone of each clip, and recorded.pptx (recorded clicks, laser traces and a
camera narration) with recorded.json.
"""

import io
import json
import math
import os
import struct
import subprocess
import sys
import tempfile
import wave
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, png, relationships, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
    'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" '
    'xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main"'
)
AUDIO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"
MEDIA_REL = "http://schemas.microsoft.com/office/2007/relationships/media"
PROPS_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps"
PROPS_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml"
WAV_TYPE = "audio/x-wav"
MEDIA_EXT = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"
NARRATION_EXT = "{42D2F446-02D8-4167-A562-619A0277C38B}"
RATE = 22050

BACKGROUNDS = ["C00000", "00A000", "0000C0", "C0C000", "00C0C0", "C000C0", "808080"]


def tone(freq, seconds):
    """A mono 16-bit WAV of a sine at `freq` Hz, half of full scale."""
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        n = int(RATE * seconds)
        w.writeframes(b"".join(
            struct.pack("<h", int(16384 * math.sin(2 * math.pi * freq * i / RATE))) for i in range(n)))
    return out.getvalue()


def bg(rgb):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def slide(tree, background, transition="", timing=""):
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        f"<p:sld {NS}><p:cSld>{bg(background)}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/>"
        f"<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"
        f"<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>"
    )


def audio_pic(spid, name, box, media_body="", narration_ext=False):
    """An audio object as PowerPoint inserts one: the file linked by `a:audioFile` and embedded by
    the `p14:media` extension, a click that plays it, and the speaker poster."""
    ext = f'<p:ext uri="{MEDIA_EXT}"><p14:media r:embed="rIdM{spid}">{media_body}</p14:media></p:ext>'
    if narration_ext:
        ext += f'<p:ext uri="{NARRATION_EXT}"><p15:isNarration val="1"/></p:ext>'
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="{name}"><a:hlinkClick r:id="" action="ppaction://media"/>'
        f'</p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr>'
        f'<a:audioFile r:link="rIdA{spid}"/><p:extLst>{ext}</p:extLst></p:nvPr></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rIdPoster"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def autoplay_timing(spid, play_ms, is_narration=False, num_sld=1, loop=False):
    """A main sequence whose step 0 plays the audio when the slide starts (PowerPoint's 「자동 실행」
    form, `playFrom(0.0)` after the previous effect), and the audio's media node."""
    narration = ' isNarration="1"' if is_narration else ""
    repeat = ' repeatCount="indefinite"' if loop else ""
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        '<p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/>'
        '<p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst>'
        '<p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        '<p:par><p:cTn id="5" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" '
        'nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        f'<p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="6" dur="{play_ms}" fill="hold"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>'
        '</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>'
        '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst>'
        f'</p:seq><p:audio{narration}><p:cMediaNode vol="80000" numSld="{num_sld}" showWhenStopped="0">'
        f'<p:cTn id="7"{repeat} fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst>'
        '<p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>'
        f'</p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>'
        "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )


def audio_rels(spid, media):
    return [(f"rIdA{spid}", AUDIO_REL, f"../media/{media}"), (f"rIdM{spid}", MEDIA_REL, f"../media/{media}")]


# The speaker icon's box: PowerPoint's default narration place is read from the saved copies, so
# the probe puts its objects in the middle where a frame shows whether they are drawn.
ICON = (440, 230, 80, 80)
POSTER = png(16, 16, lambda x, y: (40, 40, 40))


def cases():
    """The probe's slides: (name, slide xml, extra relationships, media, tones)."""
    out = []
    advance = '<p:transition advClick="0" advTm="3000"/>'
    # 1. An authored sound that starts with the slide: plays whatever showNarration says.
    out.append(("sound", slide(audio_pic(4, "Sound 400", ICON), BACKGROUNDS[0], advance,
                               autoplay_timing(4, 2000)),
                audio_rels(4, "tone400.wav"), {"tone400.wav": tone(400, 2)}, {"400": "sound"}))
    # 2. Narration marked only on the media node (ECMA-376 19.5.9 isNarration).
    out.append(("narration-node", slide(audio_pic(4, "Recorded Sound", ICON), BACKGROUNDS[1], advance,
                                        autoplay_timing(4, 2000, is_narration=True)),
                audio_rels(4, "tone600.wav"), {"tone600.wav": tone(600, 2)}, {"600": "narration-node"}))
    # 3. Narration marked only on the shape ([MS-PPTX] 2.4.1.2 p15:isNarration).
    out.append(("narration-shape", slide(audio_pic(4, "Recorded Sound", ICON, narration_ext=True),
                                         BACKGROUNDS[2], advance, autoplay_timing(4, 2000)),
                audio_rels(4, "tone800.wav"), {"tone800.wav": tone(800, 2)}, {"800": "narration-shape"}))
    # 4. Narration marked on both.
    out.append(("narration-both", slide(audio_pic(4, "Recorded Sound", ICON, narration_ext=True),
                                        BACKGROUNDS[3], advance, autoplay_timing(4, 2000, is_narration=True)),
                audio_rels(4, "tone1000.wav"), {"tone1000.wav": tone(1000, 2)}, {"1000": "narration-both"}))
    # 5. A background sound across two slides: 4 s trimmed by 0.5 s at each end (3 s played),
    #    fading in and out over 1 s, looped, with one bookmark at 1.5 s.
    media = '<p14:trim st="500" end="500"/><p14:fade in="1000" out="1000"/><p14:bmkLst><p14:bmk name="mark" time="1500"/></p14:bmkLst>'
    out.append(("background", slide(audio_pic(4, "Background 250", ICON, media_body=media), BACKGROUNDS[4],
                                    advance, autoplay_timing(4, 3000, num_sld=2, loop=True)),
                audio_rels(4, "tone250.wav"), {"tone250.wav": tone(250, 4)}, {"250": "background"}))
    # 6. Entered by a fade carrying a transition sound; the background sound keeps playing.
    sound = ('<p:transition spd="fast" advClick="0" advTm="3000"><p:fade/><p:sndAc><p:stSnd>'
             '<p:snd r:embed="rIdS" name="tone1500.wav"/></p:stSnd></p:sndAc></p:transition>')
    out.append(("transition-sound", slide("", BACKGROUNDS[5], sound),
                [("rIdS", AUDIO_REL, "../media/tone1500.wav")], {"tone1500.wav": tone(1500, 0.5)},
                {"1500": "transition-sound"}))
    # 7. The slide after the background's two: the background sound has stopped.
    out.append(("after", slide("", BACKGROUNDS[6], '<p:transition advClick="0" advTm="2000"/>'), [], {}, {}))
    return out


VIDEO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video"
MP4_TYPE = "video/mp4"


def video_pic(spid, name, box):
    """A camera recording as a narration: a video object flagged by p15:isNarration, the only
    narration flag a video carries (`p:video` has no isNarration attribute)."""
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="{name}"><a:hlinkClick r:id="" action="ppaction://media"/>'
        f'</p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr>'
        f'<a:videoFile r:link="rIdV{spid}"/><p:extLst><p:ext uri="{MEDIA_EXT}"><p14:media r:embed="rIdM{spid}"/>'
        f'</p:ext><p:ext uri="{NARRATION_EXT}"><p15:isNarration val="1"/></p:ext></p:extLst></p:nvPr></p:nvPicPr>'
        f'<p:blipFill><a:blip r:embed="rIdPoster"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def video_timing(spid, play_ms):
    """The video's step 0 play command and its media node."""
    t = autoplay_timing(spid, play_ms)
    return t.replace("<p:audio>", "<p:video>").replace("</p:audio>", "</p:video>").replace(
        "<p:endCondLst><p:cond evt=\"onStopAudio\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst>", "")


def box(spid, name, rect, rgb):
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*rect)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>'
    )


def click_fade_timing(spid):
    """One click step: a 0.5 s fade entrance of the box."""
    return (
        '<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">'
        '<p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq">'
        '<p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst>'
        '<p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>'
        '<p:par><p:cTn id="5" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect">'
        '<p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold">'
        '<p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName>'
        '</p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>'
        '<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="7" dur="500"/>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>'
        '</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn>'
        '<p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>'
        '<p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst>'
        '</p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="2" grpId="0" animBg="1"/></p:bldLst></p:timing>'
    )


def recorded_ext(click_time):
    """A slide's recorded events: one click at `click_time` and a laser trace of three points."""
    return (
        '<p:extLst><p:ext uri="{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}"><p14:laserTraceLst><p14:tracePtLst>'
        '<p14:tracePt t="200" x="1000000" y="1000000"/><p14:tracePt t="0.4s" x="2000000" y="1500000"/>'
        '<p14:tracePt t="600" x="3000000" y="2000000"/></p14:tracePtLst></p14:laserTraceLst></p:ext>'
        '<p:ext uri="{E180D4A7-C9FB-4DFB-919C-405C955672EB}"><p14:showEvtLst>'
        f'<p14:triggerEvt type="onNext" time="{click_time}" objId="2"/></p14:showEvtLst></p:ext></p:extLst>'
    )


def camera_clip():
    """A 2 s H.264 clip carrying a 1200 Hz tone, made with ffmpeg."""
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, "camera.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=30:duration=2",
                        "-f", "lavfi", "-i", "sine=frequency=1200:duration=2", "-c:v", "libx264", "-pix_fmt",
                        "yuv420p", "-c:a", "aac", "-shortest", out], check=True)
        return open(out, "rb").read()


def recorded_cases():
    """The recorded deck: two slides whose single click is recorded early (the movie spreads an
    unrecorded click over the slide's time), the second with the time written with a unit, and a
    camera narration."""
    out = []
    for i, t in enumerate(("500", "0.5s")):
        xml = slide(box(2, "late", (380, 170, 200, 200), "FFFFFF"), BACKGROUNDS[i],
                    '<p:transition advClick="0" advTm="4000"/>', click_fade_timing(2))
        xml = xml.replace("</p:sld>", recorded_ext(t) + "</p:sld>")
        out.append((f"recorded-click-{t}", xml, [], {}, {}))
    out.append(("camera", slide(video_pic(4, "Camera Recording", ICON), BACKGROUNDS[2],
                                '<p:transition advClick="0" advTm="3000"/>', video_timing(4, 2000)),
                [("rIdV4", VIDEO_REL, "../media/camera.mp4"), ("rIdM4", MEDIA_REL, "../media/camera.mp4")],
                {"camera.mp4": camera_clip()}, {"1200": "camera"}))
    return out


def pres_props(show_narration):
    attr = "" if show_narration is None else f' showNarration="{show_narration}"'
    return (
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
        '<p:presentationPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
        'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        f'<p:showPr{attr}><p:present/><p:sldAll/></p:showPr></p:presentationPr>'
    ).encode()


def add_parts(path, show_narration):
    """Adds the presentation properties part with its relationship and the WAV and MP4 content types,
    which write_deck leaves out."""
    src = zipfile.ZipFile(path)
    items = [(i, src.read(i.filename)) for i in src.infolist()]
    src.close()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for item, data in items:
            if item.filename == "[Content_Types].xml":
                data = data.decode().replace(
                    "</Types>",
                    f'<Default Extension="wav" ContentType="{WAV_TYPE}"/>'
                    f'<Default Extension="mp4" ContentType="{MP4_TYPE}"/>'
                    f'<Override PartName="/ppt/presProps.xml" ContentType="{PROPS_TYPE}"/></Types>').encode()
            elif item.filename == "ppt/_rels/presentation.xml.rels":
                data = data.decode().replace(
                    "</Relationships>",
                    f'<Relationship Id="rIdProps" Type="{PROPS_REL}" Target="presProps.xml"/></Relationships>').encode()
            out.writestr(item, data)
        out.writestr("ppt/presProps.xml", pres_props(show_narration))


def slides_of(all_cases):
    slides = []
    for _, xml, rels, media, _ in all_cases:
        rel_list = [("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")] + rels
        if "rIdPoster" in xml:
            rel_list.append(("rIdPoster", IMAGE_REL, "../media/poster.png"))
            media = dict(media, **{"poster.png": POSTER})
        slides.append(Slide(xml, relationships(*rel_list), media))
    return slides


def main(out_dir):
    all_cases = cases()
    slides = slides_of(all_cases)
    for name, value in (("narration-on", "1"), ("narration-off", "0"), ("narration-unset", None)):
        path = os.path.join(out_dir, f"{name}.pptx")
        write_deck(BASE, path, slides)
        add_parts(path, value)
    recorded = recorded_cases()
    path = os.path.join(out_dir, "recorded.pptx")
    write_deck(BASE, path, slides_of(recorded))
    add_parts(path, "1")
    with open(os.path.join(out_dir, "recorded.json"), "w") as f:
        json.dump({"slides": [c[0] for c in recorded], "backgrounds": BACKGROUNDS,
                   "tones": {k: v for c in recorded for k, v in c[4].items()}}, f, indent=1)
    with open(os.path.join(out_dir, "cases.json"), "w") as f:
        json.dump({"slides": [c[0] for c in all_cases], "backgrounds": BACKGROUNDS,
                   "tones": {k: v for c in all_cases for k, v in c[4].items()}}, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
