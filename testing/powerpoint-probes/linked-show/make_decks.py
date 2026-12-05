"""Writes the decks of the linked-show probe over latin-bullets.pptx's masters.

`links.pptx` has four slides; its second holds one button per case of `CASES`, each a link to
another presentation: a file link (`ppaction://hlinkfile`), a hyperlink with no action, or a
link to a slide of another presentation (`ppaction://hlinkpres`). `other.pptx` has three slides,
its second holding a file link to `third.pptx` and one back to `links.pptx`; `third.pptx` has two
slides, its first holding a file link back to `other.pptx`. Each slide states its deck and number
in large type. The targets a case needs are written beside the deck: `sub/other2.pptx`, a copy
of `other.pptx` saved as `other.ppsx`, `locked.pptx` (a copy of the corpus deck protected by a
password) and `broken.pptx` (a graphic frame with empty graphic data, which PowerPoint asks to
repair); `gone.pptx` is not written. `timed.pptx` has a second slide that plays a video by
itself, moves on after `ADVANCE_MS` and links `other.pptx`.

Usage: python3 -I make_decks.py <out-dir>; also writes <out-dir>/buttons.json, each button's box
in points on a 960 x 540 slide.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROBES = os.path.dirname(HERE)
sys.path.insert(0, PROBES)

from probe_deck import IMAGE_REL, LAYOUT_REL, Slide, png, relationships, slide_xml, write_deck, xfrm  # noqa: E402

REPO = os.path.dirname(os.path.dirname(PROBES))
BASE = os.path.join(REPO, "testing", "corpus", "decks", "generated", "latin-bullets.pptx")
LOCKED = os.path.join(REPO, "testing", "corpus", "refused", "tika-protected-passtika.pptx")
HLINK_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
LAYOUT = ("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml")
FILE = "ppaction://hlinkfile"


def cases(out):
    """Each case: its name, the link's action (None for a hyperlink with no action) and target."""
    whole = "file://" + os.path.join(out, "other.pptx")
    return [
        ("file", FILE, "other.pptx"),
        ("plain", None, "other.pptx"),
        ("sub", FILE, "sub/other2.pptx"),
        ("whole", FILE, whole),
        ("show-file", FILE, "other.ppsx"),
        ("self", FILE, "links.pptx"),
        ("slide", "ppaction://hlinkpres?slideindex=3&amp;slidetitle=", "other.pptx"),
        ("fragment", FILE, "other.pptx#-1,3,"),
        ("gone", FILE, "gone.pptx"),
        ("locked", FILE, "locked.pptx"),
        ("broken", FILE, "broken.pptx"),
    ]


def box(i):
    """Button i's box in points: four columns of three rows."""
    return (40 + (i % 4) * 225, 40 + (i // 4) * 110, 200, 90)


def text_shape(shape_id, name, x, y, w, h, text, size, link_rid=None, action=None):
    click = ""
    if link_rid:
        act = f' action="{action}"' if action else ""
        click = f'<a:hlinkClick r:id="{link_rid}"{act}/>'
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{shape_id}" name="{name}">{click}</p:cNvPr><p:cNvSpPr/><p:nvPr/>'
        f'</p:nvSpPr><p:spPr>{xfrm(x, y, w, h)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        '<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr>'
        '<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/>'
        f'<a:r><a:rPr lang="en-US" sz="{size}"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f"</a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"
    )


def label(text):
    """The slide's own name, large, across the bottom of the slide, linking nowhere."""
    return text_shape(2, "label", 40, 400, 880, 120, text, 8000)


def bg(colour):
    return f'<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>'


def hyperlink_rels(links):
    body = "".join(
        f'<Relationship Id="{i}" Type="{t}" Target="{target}"'
        + (' TargetMode="External"' if t == HLINK_REL else "") + "/>"
        for i, t, target in links)
    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n"
            f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>')


def plain_slide(name, colour):
    return Slide(slide_xml(label(name), bg(colour)), relationships(LAYOUT))


def linking_slide(name, colour, links):
    """A slide named `name` with one button per `(case, action, target)` of `links`."""
    rels = [LAYOUT]
    tree = label(name)
    boxes = {}
    for i, (case, action, target) in enumerate(links):
        rid = f"rIdL{i}"
        rels.append((rid, HLINK_REL, target))
        tree += text_shape(10 + i, case, *box(i), case, 2000, rid, action)
        boxes[case] = list(box(i))
    return Slide(slide_xml(tree, bg(colour)), hyperlink_rels(rels)), boxes



VIDEO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video"
MEDIA_REL = "http://schemas.microsoft.com/office/2007/relationships/media"
MEDIA_EXT = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"
P14 = 'xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"'
# How long the timed deck's linking slide stands before it moves on by itself, in ms.
ADVANCE_MS = 8000


def clip():
    """A 30 s H.264 clip of ffmpeg's test pattern, whose frame counter reads where it stands, with an
    880 Hz tone."""
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, "clip.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=30:duration=30",
                        "-f", "lavfi", "-i", "sine=frequency=880:duration=30", "-c:v", "libx264", "-pix_fmt",
                        "yuv420p", "-c:a", "aac", "-shortest", out], check=True)
        return open(out, "rb").read()


def video(spid, box):
    """A video played by itself when its slide starts."""
    return (
        f'<p:pic><p:nvPicPr><p:cNvPr id="{spid}" name="clip"><a:hlinkClick r:id="" action="ppaction://media"/>'
        '</p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr>'
        f'<a:videoFile r:link="rIdV"/><p:extLst><p:ext uri="{MEDIA_EXT}"><p14:media {P14} r:embed="rIdM"/>'
        '</p:ext></p:extLst></p:nvPr></p:nvPicPr>'
        '<p:blipFill><a:blip r:embed="rIdPoster"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
        f'<p:spPr>{xfrm(*box)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
    )


def video_timing(spid, play_ms):
    """The video's play command when the slide starts, and its media node."""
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
        '</p:seq><p:video><p:cMediaNode vol="80000">'
        '<p:cTn id="7" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst></p:cTn>'
        f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:video>'
        "</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )


def timed_deck(out, name="timed", with_video=True, timed=True, first=False):
    """<name>.pptx: four slides; the second plays a video by itself (`with_video`), moves on after
    ADVANCE_MS and holds a file link to other.pptx (the button of the `file` case of links.pptx)."""
    tree = label("timed 2") + (video(5, (520, 280, 320, 180)) if with_video else "")
    tree += text_shape(10, "file", *box(0), "file", 2000, "rIdL0", FILE)
    transition = f'<p:transition advClick="1" advTm="{ADVANCE_MS}"/>' if timed else ""
    timing = video_timing(5, 30000) if with_video else ""
    xml = slide_xml(tree, bg("F0F0D0")).replace("</p:sld>", transition + timing + "</p:sld>")
    rels = hyperlink_rels([LAYOUT, ("rIdL0", HLINK_REL, "other.pptx"), ("rIdV", VIDEO_REL, "../media/clip.mp4"),
                           ("rIdM", MEDIA_REL, "../media/clip.mp4"), ("rIdPoster", IMAGE_REL, "../media/poster.png")])
    media = {"clip.mp4": clip(), "poster.png": png(16, 16, lambda x, y: (40, 40, 40))}
    path = os.path.join(out, f"{name}.pptx")
    linking = Slide(xml, rels, media)
    slides = [plain_slide("timed 1", "F0F0D0"), linking, plain_slide("timed 3", "F0F0D0"),
              plain_slide("timed 4", "F0F0D0")]
    # `first`: the linking slide is the first, so the show is pressed on it the moment it starts.
    write_deck(BASE, path, [linking, slides[2]] if first else slides)
    # write_deck lists no content type for mp4.
    src = zipfile.ZipFile(path)
    items = [(i, src.read(i.filename)) for i in src.infolist()]
    src.close()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as dst:
        for item, data in items:
            if item.filename == "[Content_Types].xml" and b'Extension="mp4"' not in data:
                data = data.replace(b"</Types>", b'<Default Extension="mp4" ContentType="video/mp4"/></Types>')
            dst.writestr(item, data)

def main():
    out = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(out, "sub"), exist_ok=True)
    buttons = {}

    first, boxes = linking_slide("links 2", "D0E0F0", cases(out))
    buttons["links"] = boxes
    write_deck(BASE, os.path.join(out, "links.pptx"), [
        plain_slide("links 1", "D0E0F0"), first, plain_slide("links 3", "D0E0F0"), plain_slide("links 4", "D0E0F0"),
    ])

    middle, boxes = linking_slide("other 2", "F0E0C0", [("third", FILE, "third.pptx"), ("back", FILE, "links.pptx")])
    buttons["other"] = boxes
    other = [plain_slide("other 1", "F0E0C0"), middle, plain_slide("other 3", "F0E0C0")]
    write_deck(BASE, os.path.join(out, "other.pptx"), other)
    write_deck(BASE, os.path.join(out, "sub", "other2.pptx"), [
        plain_slide("sub 1", "C0F0C0"), plain_slide("sub 2", "C0F0C0")])

    start, boxes = linking_slide("third 1", "E0C0F0", [("other", FILE, "other.pptx")])
    buttons["third"] = boxes
    write_deck(BASE, os.path.join(out, "third.pptx"), [start, plain_slide("third 2", "E0C0F0")])

    # A show file: the same package as other.pptx under the show's own content type.
    write_deck(BASE, os.path.join(out, "other-show.pptx"), [
        plain_slide("show 1", "F0C0C0"), plain_slide("show 2", "F0C0C0")])
    src = zipfile.ZipFile(os.path.join(out, "other-show.pptx"))
    dst = zipfile.ZipFile(os.path.join(out, "other.ppsx"), "w", zipfile.ZIP_DEFLATED)
    for item in src.infolist():
        data = src.read(item.filename)
        if item.filename == "[Content_Types].xml":
            data = data.replace(b"presentationml.presentation.main+xml", b"presentationml.slideshow.main+xml")
        dst.writestr(item, data)
    dst.close()
    src.close()
    os.remove(os.path.join(out, "other-show.pptx"))

    shutil.copyfile(LOCKED, os.path.join(out, "locked.pptx"))
    frame = ('<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Frame"/><p:cNvGraphicFramePr/>'
             f'<p:nvPr/></p:nvGraphicFramePr>{xfrm(120, 80, 320, 200, "p:xfrm")}'
             '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"/>'
             "</a:graphic></p:graphicFrame>")
    write_deck(BASE, os.path.join(out, "broken.pptx"), [
        Slide(slide_xml(label("broken 1") + frame, bg("C0C0C0")), relationships(LAYOUT))])

    timed_deck(out)
    timed_deck(out, "timed-still", with_video=False)
    # The control: the same deck with no time of its own.
    timed_deck(out, "timed-control", with_video=False, timed=False)
    # The video slide first and with no time of its own, for its media under a linked show.
    timed_deck(out, "media", timed=False, first=True)
    buttons["timed"] = {"file": list(box(0))}

    with open(os.path.join(out, "buttons.json"), "w") as f:
        json.dump(buttons, f, indent=1)


main()
