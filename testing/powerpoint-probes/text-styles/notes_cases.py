"""Notes pages and the notes master under a notes style that states a look, part of one, nothing or is left out."""

from pptx_deck import TESTING, read_package, replace_element, write_package
from style_parts import FULL, OTHER, level, shape, slot, wrapped

# A deck with a notes master and notes pages.
NOTED = TESTING / "corpus/decks/tika/testPPT_diagramData.pptx"
# Justified, italic, in accent 1 and Verdana, a size to a level.
NOTES = "".join(level(i, 'algn="just"', f'sz="{2100 + 100 * i}" i="1"',
                      slot("accent1") + '<a:latin typeface="Verdana"/>') for i in (1, 2, 3))
PAGE = "ppt/notesSlides/notesSlide1.xml"
NOTES_MASTER = "ppt/notesMasters/notesMaster1.xml"


def noted_deck(notes_style):
    """The base deck with words in the notes body and a shape on the first notes page."""
    files = read_package(NOTED)
    for part, tag, inside in ((NOTES_MASTER, "p:notesStyle", notes_style),
                              ("ppt/presentation.xml", "p:defaultTextStyle", FULL),
                              ("ppt/slideMasters/slideMaster1.xml", "p:otherStyle", OTHER)):
        replace_element(files, part, tag, wrapped(tag, inside))
    page = files[PAGE].decode()
    empty = '<a:p><a:endParaRPr lang="en-US"/></a:p>'
    assert empty in page
    page = page.replace(empty, '<a:p><a:r><a:rPr lang="en-US"/><a:t>notes body</a:t></a:r></a:p>', 1)
    files[PAGE] = page.replace("</p:spTree>", shape(20, 600000, 600000, "notes shape") + "</p:spTree>", 1).encode()
    return files


def notes(out):
    files = noted_deck(NOTES)
    added = shape(30, 600000, 1600000, "notes master shape") + "</p:spTree>"
    files[NOTES_MASTER] = files[NOTES_MASTER].decode().replace("</p:spTree>", added, 1).encode()
    write_package(out / "notes.pptx", files)


def notes_stated(out):
    for name, inside in (("some", '<a:lvl1pPr><a:defRPr i="1"/></a:lvl1pPr>'), ("empty", ""), ("none", None)):
        write_package(out / f"notes-{name}.pptx", noted_deck(inside))
