"""A deck written over a deck of this repository, and the XML its theme, master, layouts and slides are made of."""

import re
import struct
import zipfile
import zlib
from pathlib import Path

TESTING = Path(__file__).resolve().parents[2]
BASE = TESTING / "package-files/binary/powerpoint/backgrounds.pptx"

A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
RELS = "http://schemas.openxmlformats.org/package/2006/relationships"
NS = f'xmlns:a="{A}" xmlns:r="{R}" xmlns:p="{P}"'
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
SLIDE_TYPE = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml"
OVERRIDE_TYPE = "application/vnd.openxmlformats-officedocument.themeOverride+xml"

# Accents of the themes: of the master, of a slide's override, of a layout's and of a chart's.
MASTER_C = ("CC0000", "CC4444", "CC8888", "FF9999", "990000", "660000")
SLIDE_C = ("00AA00", "44AA44", "88CC88", "AAFFAA", "007700", "004400")
LAYOUT_C = ("0000CC", "4444CC", "8888CC", "AAAAFF", "000099", "000066")
CHART_C = ("CCAA00", "CCBB44", "DDCC88", "FFEE99", "998800", "665500")
# The colour of each picture, which tells where a drawn picture was taken from.
PICTURES = {"master": (200, 30, 30), "slide": (30, 150, 50), "layout": (30, 60, 210), "chart": (220, 150, 0),
            "other": (150, 40, 170), "third": (0, 160, 170)}

TILE = ('<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/>'
        '<a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/></a:blipFill>')
STRETCH = '<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>'
DUOTONE = ('<a:blipFill rotWithShape="1"><a:blip r:embed="{rid}"><a:duotone><a:prstClr val="black"/>'
           '<a:schemeClr val="phClr"/></a:duotone></a:blip><a:stretch><a:fillRect/></a:stretch></a:blipFill>')
GRADIENT = ('<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="{first}"/></a:gs>'
            '<a:gs pos="100000"><a:schemeClr val="phClr"/></a:gs></a:gsLst>'
            '<a:lin ang="5400000" scaled="0"/></a:gradFill>')
SOLID = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
LINES = "".join(f'<a:ln w="{width}">{SOLID}</a:ln>' for width in (6350, 12700, 19050))
NO_EFFECT = "<a:effectStyle><a:effectLst/></a:effectStyle>"

OWN_MAP = ('<p:clrMapOvr><a:overrideClrMapping bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" '
           'accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" '
           'folHlink="folHlink"/></p:clrMapOvr>')
MASTER_MAP = "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>"


def png(rgb, side=64):
    """A picture framed in black whose top left quarter is `rgb`, the rest a paler one, a white dot low on the right."""
    pale = tuple((channel + 255) // 2 for channel in rgb)

    def pixel(x, y):
        if x < 2 or y < 2 or x >= side - 2 or y >= side - 2:
            return (0, 0, 0)
        if 44 <= x < 54 and 44 <= y < 54:
            return (255, 255, 255)
        return rgb if x < side // 2 and y < side // 2 else pale

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(side)) for y in range(side))
    header = struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def read_package(path):
    with zipfile.ZipFile(path) as package:
        return {name: package.read(name) for name in package.namelist()}


def write_package(path, files):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as package:
        for name in sorted(files, key=lambda name: (name != "[Content_Types].xml", name)):
            package.writestr(name, files[name])
    print(path.name)


def rels(*entries):
    """A relationships part of (ID, type, target, further attributes) entries."""
    body = "".join(f'<Relationship Id="{ident}" Type="{kind if kind.startswith("http") else R + "/" + kind}" '
                   f'Target="{target}"{more}/>' for ident, kind, target, more in entries)
    return f'{HEAD}<Relationships xmlns="{RELS}">{body}</Relationships>'.encode()


def picture(name):
    return ("rId1", "image", f"../media/{name}.png", "")


def formats(name, second=None, third=None):
    """A format scheme whose second and third fills are pictures unless `second` and `third` say otherwise."""
    second = second or TILE.format(rid="rId1")
    third = third or DUOTONE.format(rid="rId1")
    fills = f"{SOLID}{second}{third}"
    return (f'<a:fmtScheme name="{name}"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{LINES}</a:lnStyleLst>'
            f'<a:effectStyleLst>{NO_EFFECT * 3}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst>'
            '</a:fmtScheme>')


def colours(name, accents, dark="000000"):
    def slot(tag, value):
        return f'<a:{tag}><a:srgbClr val="{value}"/></a:{tag}>'

    slots = "".join(slot(f"accent{number}", value) for number, value in enumerate(accents, 1))
    return (f'<a:clrScheme name="{name}">{slot("dk1", dark)}{slot("lt1", "FFFFFF")}{slot("dk2", "444444")}'
            f'{slot("lt2", "EEEEEE")}{slots}{slot("hlink", "0000FF")}{slot("folHlink", "800080")}</a:clrScheme>')


def fonts(name, face, major=None):
    """A font scheme of one face, or of `major` for the headings."""
    def of(typeface):
        return f'<a:latin typeface="{typeface}"/><a:ea typeface=""/><a:cs typeface=""/>'

    return (f'<a:fontScheme name="{name}"><a:majorFont>{of(major or face)}</a:majorFont>'
            f'<a:minorFont>{of(face)}</a:minorFont></a:fontScheme>')


def style_refs(line, fill, effect, font="minor", colour=("accent1", "accent2", "accent1", "tx1"), tag="p:style"):
    """A shape style of line, fill, effect and font references, `colour` giving the colour of each."""
    of_line, of_fill, of_effect, of_font = colour
    return (f'<{tag}><a:lnRef idx="{line}"><a:schemeClr val="{of_line}"/></a:lnRef>'
            f'<a:fillRef idx="{fill}"><a:schemeClr val="{of_fill}"/></a:fillRef>'
            f'<a:effectRef idx="{effect}"><a:schemeClr val="{of_effect}"/></a:effectRef>'
            f'<a:fontRef idx="{font}"><a:schemeClr val="{of_font}"/></a:fontRef></{tag}>')


def xfrm(x, y, width, height):
    return f'<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm>'


def rectangle(x, y, width, height):
    return f'{xfrm(x, y, width, height)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'


def words(text, size=900, list_style=None):
    """A shape's text body, and the end of the shape."""
    listed = "<a:lstStyle/>" if list_style is None else f"<a:lstStyle>{list_style}</a:lstStyle>"
    return (f'<p:txBody><a:bodyPr/>{listed}<a:p><a:r><a:rPr lang="en-US" sz="{size}"/><a:t>{text}</a:t></a:r></a:p>'
            '</p:txBody></p:sp>')


def placeholder(ident, name, idx, props="", kind="body"):
    """The start of a placeholder up to the end of its properties."""
    of = f'type="{kind}"' + (f' idx="{idx}"' if idx is not None else "")
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{ident}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
            f'<p:nvPr><p:ph {of}/></p:nvPr></p:nvSpPr><p:spPr>{props}</p:spPr>')


def tree(shapes):
    return ('<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>'
            '<a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm>'
            f"</p:grpSpPr>{shapes}</p:spTree>")


def background(idx, colour="accent3"):
    return f'<p:bg><p:bgRef idx="{idx}"><a:schemeClr val="{colour}"/></p:bgRef></p:bg>'


def replace_element(files, part, tag, element):
    """Puts `element`, or nothing, in the place of the only `tag` element of a part."""
    xml, count = re.subn(rf"<{tag}>.*?</{tag}>", lambda match: element, files[part].decode(), count=1, flags=re.S)
    assert count == 1, (part, tag)
    files[part] = xml.encode()


class Deck:
    """The base deck without its slides, to which theme overrides, layouts and slides are given."""

    def __init__(self):
        self.files = read_package(BASE)
        dropped = r"ppt/(slides|theme/themeOverride|media)/?|docProps/thumb"
        for name in [name for name in self.files if re.match(dropped, name)]:
            del self.files[name]
        types = self.files["[Content_Types].xml"].decode()
        types = re.sub(r'<Override PartName="/ppt/(slides|theme/themeOverride)[^>]*/>', "", types)
        if 'Extension="png"' not in types:
            default = r'\1<Default Extension="png" ContentType="image/png"/>'
            types = re.sub(r"(<Types [^>]*>)", default, types, count=1)
        self.types = types
        root = self.files["_rels/.rels"].decode()
        self.files["_rels/.rels"] = re.sub(r'<Relationship [^>]*thumbnail[^>]*/>', "", root).encode()
        for name, rgb in PICTURES.items():
            self.files[f"ppt/media/{name}.png"] = png(rgb)
        self.slides = 0
        self.overrides = 0

    def add(self, name, data, content_type):
        self.files[name] = data if isinstance(data, bytes) else data.encode()
        override = f'<Override PartName="/{name}" ContentType="{content_type}"/></Types>'
        self.types = self.types.replace("</Types>", override)

    def over(self, *parts, pictured=None):
        """Adds a theme override holding `parts`, related to the picture `pictured`; returns its file name."""
        self.overrides += 1
        name = f"themeOverride{self.overrides}.xml"
        xml = f'{HEAD}<a:themeOverride xmlns:a="{A}" xmlns:r="{R}">{"".join(parts)}</a:themeOverride>'
        self.add(f"ppt/theme/{name}", xml, OVERRIDE_TYPE)
        if pictured:
            self.files[f"ppt/theme/_rels/{name}.rels"] = rels(picture(pictured))
        return name

    def theme(self, *parts, pictured=None):
        """Puts each of `parts` in the place of the master theme's element of the same name."""
        xml = self.files["ppt/theme/theme1.xml"].decode()
        if "xmlns:r=" not in xml:
            xml = xml.replace("<a:theme ", f'<a:theme xmlns:r="{R}" ', 1)
        for part in parts:
            tag = re.match(r"<(a:\w+)", part).group(1)
            xml, count = re.subn(rf"<{tag}[ >].*?</{tag}>", lambda match: part, xml, count=1, flags=re.S)
            assert count == 1, tag
        self.files["ppt/theme/theme1.xml"] = xml.encode()
        if pictured:
            self.files["ppt/theme/_rels/theme1.xml.rels"] = rels(picture(pictured))

    def slide(self, layout, shapes, bg="", over=None, own_map=None, more=()):
        self.slides += 1
        number = self.slides
        own_map = (OWN_MAP if over else MASTER_MAP) if own_map is None else own_map
        xml = f"{HEAD}<p:sld {NS}><p:cSld>{bg}{tree(shapes)}</p:cSld>{own_map}</p:sld>"
        self.add(f"ppt/slides/slide{number}.xml", xml, SLIDE_TYPE)
        entries = [("rId1", "slideLayout", f"../slideLayouts/slideLayout{layout}.xml", "")]
        if over:
            entries.append(("rId2", "themeOverride", f"../theme/{over}", ""))
        self.files[f"ppt/slides/_rels/slide{number}.xml.rels"] = rels(*entries, *more)

    def layout(self, number, shapes, bg="", over=None, more=()):
        own_map = OWN_MAP if over else MASTER_MAP
        xml = (f'{HEAD}<p:sldLayout {NS} preserve="1" userDrawn="1"><p:cSld name="L{number}">{bg}{tree(shapes)}'
               f"</p:cSld>{own_map}</p:sldLayout>")
        self.files[f"ppt/slideLayouts/slideLayout{number}.xml"] = xml.encode()
        entries = [("rId1", "slideMaster", "../slideMasters/slideMaster1.xml", "")]
        if over:
            entries.append(("rId2", "themeOverride", f"../theme/{over}", ""))
        self.files[f"ppt/slideLayouts/_rels/slideLayout{number}.xml.rels"] = rels(*entries, *more)

    def master(self, shapes, bg):
        xml = self.files["ppt/slideMasters/slideMaster1.xml"].decode()
        xml, count = re.subn(r"<p:bg>.*?</p:bg>", bg, xml, count=1, flags=re.S)
        assert count == 1
        xml = xml.replace("</p:spTree>", shapes + "</p:spTree>", 1)
        self.files["ppt/slideMasters/slideMaster1.xml"] = xml.encode()

    def restyle(self, part, tag, element):
        replace_element(self.files, part, tag, element)

    def package(self):
        """The parts of the deck with the slides it was given."""
        presentation = self.files["ppt/presentation.xml"].decode()
        ids = "".join(f'<p:sldId id="{600 + i}" r:id="rIdS{i}"/>' for i in range(1, self.slides + 1))
        listed = f"<p:sldIdLst>{ids}</p:sldIdLst>"
        presentation, count = re.subn(r"<p:sldIdLst>.*?</p:sldIdLst>", listed, presentation, count=1, flags=re.S)
        assert count == 1
        presentation = re.sub(r"<p:extLst>.*</p:extLst>", "", presentation, flags=re.S)
        self.files["ppt/presentation.xml"] = presentation.encode()
        related = self.files["ppt/_rels/presentation.xml.rels"].decode()
        related = re.sub(r'<Relationship [^>]*relationships/slide"[^>]*/>', "", related)
        added = "".join(f'<Relationship Id="rIdS{i}" Type="{R}/slide" Target="slides/slide{i}.xml"/>'
                        for i in range(1, self.slides + 1))
        related = related.replace("</Relationships>", added + "</Relationships>")
        self.files["ppt/_rels/presentation.xml.rels"] = related.encode()
        self.files["[Content_Types].xml"] = self.types.encode()
        return self.files

    def save(self, out, name):
        write_package(out / f"{name}.pptx", self.package())
