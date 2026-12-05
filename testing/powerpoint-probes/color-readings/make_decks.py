"""Writes the three probe decks and manifest.json into <out-dir>.

transforms.pptx    rectangles filled 9BBB59 with satMod and tint in both orders, and controls
default-text.pptx  text boxes whose run, paragraph, list styles, master text styles and shape
                   style state no fill, under a theme whose dk1 and dk2 are neither black nor
                   each other; slide 2 maps tx1 to dk2 through p:clrMapOvr
system-colors.pptx rectangles filled sysClr windowText and window without lastClr, and with
                   a lastClr no system colour has, on a grey background

Usage: python3 -I make_decks.py <out-dir>
"""

import io
import json
import re
import sys
import zipfile

from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.oxml.ns import qn
from pptx.util import Emu, Inches

A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
DK1 = "336699"
DK2 = "993366"
FILL_TAGS = ("solidFill", "gradFill", "pattFill", "blipFill", "grpFill", "noFill")


def blank():
    prs = Presentation()
    return prs, prs.slides.add_slide(prs.slide_layouts[6])


def rect(slide, name, x, y, fill_xml, manifest, deck):
    """A rectangle with no outline and no shape style, filled by `fill_xml`."""
    w = h = Inches(2.2)
    sh = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(x), Inches(y), w, h)
    sh.name = name
    el = sh._element
    el.remove(el.find(qn("p:style")))
    sp_pr = el.spPr
    sp_pr.append(etree.fromstring(f'<a:solidFill xmlns:a="{A}">{fill_xml}</a:solidFill>'))
    sp_pr.append(etree.fromstring(f'<a:ln xmlns:a="{A}"><a:noFill/></a:ln>'))
    manifest.append({"deck": deck, "shape": name,
                     "box_emu": [int(sh.left), int(sh.top), int(w), int(h)], "fill": fill_xml})


def transforms(out, manifest):
    prs, s = blank()
    cases = [
        ("satMod-then-tint", '<a:srgbClr val="9BBB59"><a:satMod val="300000"/><a:tint val="50000"/></a:srgbClr>'),
        ("tint-then-satMod", '<a:srgbClr val="9BBB59"><a:tint val="50000"/><a:satMod val="300000"/></a:srgbClr>'),
        ("plain", '<a:srgbClr val="9BBB59"/>'),
        ("tint-only", '<a:srgbClr val="9BBB59"><a:tint val="50000"/></a:srgbClr>'),
        ("satMod-only", '<a:srgbClr val="9BBB59"><a:satMod val="300000"/></a:srgbClr>'),
    ]
    for i, (name, xml) in enumerate(cases):
        rect(s, name, 0.4 + (i % 3) * 3.1, 0.6 + (i // 3) * 3.3, xml, manifest, "transforms")
    prs.save(f"{out}/transforms.pptx")


def strip_fills(root, paths):
    """Removes every fill element under the elements `paths` select; returns the count."""
    n = 0
    for path in paths:
        for host in root.iterfind(path, {"a": A, "p": P}):
            for tag in FILL_TAGS:
                for f in list(host.iter(f"{{{A}}}{tag}")):
                    f.getparent().remove(f)
                    n += 1
    return n


def text_box(slide, name, text, manifest):
    tb = slide.shapes.add_textbox(Inches(0.5), Inches(1), Inches(9), Inches(3))
    tb.name = name
    run = tb.text_frame.paragraphs[0].add_run()
    run.text = text
    run.font.size = Emu(96 * 12700)
    manifest.append({"deck": "default-text", "shape": name,
                     "box_emu": [int(tb.left), int(tb.top), int(tb.width), int(tb.height)]})


def default_text(out, manifest):
    prs = Presentation()
    s1 = prs.slides.add_slide(prs.slide_layouts[6])
    text_box(s1, "master-clrMap", "Default", manifest)
    s2 = prs.slides.add_slide(prs.slide_layouts[6])
    text_box(s2, "clrMapOvr-tx1-dk2", "Override", manifest)
    old = s2._element.find(qn("p:clrMapOvr"))
    s2._element.replace(old, etree.fromstring(
        f'<p:clrMapOvr xmlns:p="{P}" xmlns:a="{A}"><a:overrideClrMapping bg1="lt1" tx1="dk2" '
        'bg2="lt2" tx2="dk1" accent1="accent1" accent2="accent2" accent3="accent3" '
        'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" '
        'folHlink="folHlink"/></p:clrMapOvr>'))
    buf = io.BytesIO()
    prs.save(buf)
    src = zipfile.ZipFile(buf)
    with zipfile.ZipFile(f"{out}/default-text.pptx", "w", zipfile.ZIP_DEFLATED) as dst:
        for item in src.infolist():
            data = src.read(item.filename)
            name = item.filename
            if name == "ppt/presentation.xml":
                root = etree.fromstring(data)
                strip_fills(root, ["p:defaultTextStyle"])
                data = etree.tostring(root, xml_declaration=True, encoding="UTF-8", standalone=True)
            elif name.startswith("ppt/slideMasters/") and name.endswith(".xml"):
                root = etree.fromstring(data)
                strip_fills(root, ["p:txStyles", ".//a:lstStyle"])
                data = etree.tostring(root, xml_declaration=True, encoding="UTF-8", standalone=True)
            elif name.startswith("ppt/slideLayouts/") and name.endswith(".xml"):
                root = etree.fromstring(data)
                strip_fills(root, [".//a:lstStyle"])
                data = etree.tostring(root, xml_declaration=True, encoding="UTF-8", standalone=True)
            elif name == "ppt/theme/theme1.xml":
                text = data.decode()
                text = re.sub(r"<a:dk1>.*?</a:dk1>", f'<a:dk1><a:srgbClr val="{DK1}"/></a:dk1>', text)
                text = re.sub(r"<a:dk2>.*?</a:dk2>", f'<a:dk2><a:srgbClr val="{DK2}"/></a:dk2>', text)
                text = re.sub(r"<a:objectDefaults>.*?</a:objectDefaults>", "<a:objectDefaults/>", text)
                data = text.encode()
            dst.writestr(item, data)
    check_no_text_fill(f"{out}/default-text.pptx")


def check_no_text_fill(path):
    """Fails unless no stage of the text boxes' chain states a text fill: the runs and
    paragraphs, every list style, the master's text styles, the presentation's default text
    style, a shape style, and the theme's object defaults."""
    z = zipfile.ZipFile(path)
    found = []
    for name in z.namelist():
        if not name.endswith(".xml") or not name.startswith("ppt/"):
            continue
        root = etree.fromstring(z.read(name))
        ns = {"a": A, "p": P}
        hosts = root.xpath("//p:defaultTextStyle | //p:txStyles | //a:lstStyle | //a:rPr"
                           " | //a:defRPr | //a:endParaRPr | //p:txBody//a:pPr", namespaces=ns)
        for host in hosts:
            for tag in FILL_TAGS:
                if host.find(f".//{{{A}}}{tag}") is not None:
                    found.append(f"{name}: {etree.QName(host).localname} holds a:{tag}")
        if name.startswith("ppt/slides/") and root.xpath("//p:sp/p:style", namespaces=ns):
            found.append(f"{name}: a shape states p:style")
        if name.startswith("ppt/theme/") and root.xpath("//a:objectDefaults/*", namespaces=ns):
            found.append(f"{name}: object defaults are not empty")
    if found:
        sys.exit("a stage states a text fill:\n" + "\n".join(found))


def system_colors(out, manifest):
    prs, s = blank()
    s._element.cSld.insert(0, etree.fromstring(
        f'<p:bg xmlns:p="{P}" xmlns:a="{A}"><p:bgPr><a:solidFill><a:srgbClr val="808080"/>'
        "</a:solidFill><a:effectLst/></p:bgPr></p:bg>"))
    cases = [
        ("windowText", '<a:sysClr val="windowText"/>'),
        ("window", '<a:sysClr val="window"/>'),
        ("windowText-lastClr-FF0000", '<a:sysClr val="windowText" lastClr="FF0000"/>'),
        ("window-lastClr-00FF00", '<a:sysClr val="window" lastClr="00FF00"/>'),
    ]
    for i, (name, xml) in enumerate(cases):
        rect(s, name, 0.4 + (i % 2) * 4.0, 0.6 + (i // 2) * 3.3, xml, manifest, "system-colors")
    prs.save(f"{out}/system-colors.pptx")


def main():
    out = sys.argv[1]
    manifest = []
    transforms(out, manifest)
    default_text(out, manifest)
    system_colors(out, manifest)
    with open(f"{out}/manifest.json", "w") as f:
        json.dump({"dk1": DK1, "dk2": DK2, "shapes": manifest}, f, indent=1)


main()
