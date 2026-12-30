"""Write the list-style default probe deck: does a list style's `a:defPPr` answer a field
its level's `a:lvlNpPr` leaves out, before the next list style of the chain does?

    python3 -I make_cases.py <out.pptx> <chain.pptx>

In the first deck, slide 1 holds text boxes and the later slides title placeholders. Every case puts a value in
`a:defPPr` (right alignment, 40 pt) that no later stage states: the presentation's
`p:defaultTextStyle` says left and 18 pt at every level, and the master's title style
says what the control case `P0_title_without_list_style` reads back. A shape's name is
its case.

The second deck moves the default up the chain. Three list styles state a default
pair of their own in `a:defPPr` and nothing for either field in `a:lvl1pPr`: the
presentation's `p:defaultTextStyle` right and 40 pt, the master's title style
justified and 30 pt, and the master's other style centred and 20 pt. Case
`E1_presentation_default` is a text box, which ends in the presentation's style, and
`M1_master_title_default` a title placeholder, which ends in the master's title style.
"""
import sys

from lxml import etree
from pptx import Presentation
from pptx.oxml.ns import qn
from pptx.util import Emu

A = "http://schemas.openxmlformats.org/drawingml/2006/main"

# (case, the shape's own a:lstStyle children, the paragraph's level)
BOX_CASES = [
    ("C0_level_states_it", '<a:lvl1pPr algn="r"><a:defRPr sz="4000"/></a:lvl1pPr>', 0),
    ("C1_no_list_style", "", 0),
    ("D1_level_without_the_field", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr><a:lvl1pPr marL="0"><a:defRPr b="1"/></a:lvl1pPr>', 0),
    ("D2_default_alone", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr>', 0),
    ("D3_default_at_level_two", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr>', 1),
    ("D4_level_two_without_the_field", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr><a:lvl2pPr marL="457200"><a:defRPr b="1"/></a:lvl2pPr>', 1),
]
PLACEHOLDER_CASES = [
    ("P0_title_without_list_style", ""),
    ("P1_title_default_alone", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr>'),
    ("P2_title_level_without_the_field", '<a:defPPr algn="r"><a:defRPr sz="4000"/></a:defPPr><a:lvl1pPr marL="0"><a:defRPr b="1"/></a:lvl1pPr>'),
]


def set_list_style(body, children):
    lst = body.find(qn("a:lstStyle"))
    if lst is None:
        lst = etree.SubElement(body, qn("a:lstStyle"))
        body.remove(lst)
        body.insert(1, lst)
    for child in list(lst):
        lst.remove(child)
    if children:
        for child in etree.fromstring(f'<a:lstStyle xmlns:a="{A}">{children}</a:lstStyle>'):
            lst.append(child)


def fill(shape, name, children, level):
    shape.name = name
    body = shape.text_frame._txBody
    set_list_style(body, children)
    paragraph = shape.text_frame.paragraphs[0]
    paragraph.text = "Probe text"
    if level:
        paragraph._p.get_or_add_pPr().set("lvl", str(level))


def main():
    prs = Presentation()
    boxes = prs.slides.add_slide(prs.slide_layouts[6])
    top = 228600
    for name, children, level in BOX_CASES:
        shape = boxes.shapes.add_textbox(Emu(457200), Emu(top), Emu(6400800), Emu(685800))
        fill(shape, name, children, level)
        top += 762000
    for name, children in PLACEHOLDER_CASES:
        slide = prs.slides.add_slide(prs.slide_layouts[5])
        fill(slide.shapes.title, name, children, 0)
    prs.save(sys.argv[1])
    chain(sys.argv[2])


def move_default_up(style, algn, sz):
    """Give `style` a default of `algn` and `sz` and take both off its first level."""
    for old in style.findall(qn("a:defPPr")):
        style.remove(old)
    default = etree.fromstring(f'<a:defPPr xmlns:a="{A}" algn="{algn}"><a:defRPr sz="{sz}"/></a:defPPr>')
    style.insert(0, default)
    level = style.find(qn("a:lvl1pPr"))
    level.attrib.pop("algn", None)
    run = level.find(qn("a:defRPr"))
    if run is not None:
        run.attrib.pop("sz", None)


def chain(path):
    prs = Presentation()
    move_default_up(prs.part._element.find(qn("p:defaultTextStyle")), "r", "4000")
    styles = prs.slide_master._element.find(qn("p:txStyles"))
    move_default_up(styles.find(qn("p:titleStyle")), "just", "3000")
    move_default_up(styles.find(qn("p:otherStyle")), "ctr", "2000")
    boxes = prs.slides.add_slide(prs.slide_layouts[6])
    shape = boxes.shapes.add_textbox(Emu(457200), Emu(228600), Emu(6400800), Emu(685800))
    fill(shape, "E1_presentation_default", "", 0)
    slide = prs.slides.add_slide(prs.slide_layouts[5])
    fill(slide.shapes.title, "M1_master_title_default", "", 0)
    prs.save(path)


if __name__ == "__main__":
    main()
