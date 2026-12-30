"""The cases `links` and `lost`: links that lead nowhere or stand in a comment, and pictures that are not there."""

import re

from pptx_deck import (MASTER_C, R, RELS, TESTING, Deck, colours, fonts, formats, read_package, rectangle, style_refs,
                       write_package)
from table_cases import styles_and_cells_deck
from theme_cases import shared_scope_deck

COMMENTS_BASE = TESTING / "corpus/decks/powerpoint/comments-modern.pptx"


def slide_links(out):
    """Links of a slide that name no relationship."""
    deck = Deck()
    deck.theme(colours("M", MASTER_C), fonts("M", "Georgia"), formats("M"), pictured="master")

    def linked(i, said, link):
        place = rectangle(300000 + i * 1700000, 300000, 1300000, 900000)
        return (f'<p:sp><p:nvSpPr><p:cNvPr id="{10 + i}" name="{said}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
                f"<p:spPr>{place}</p:spPr>{style_refs(1, 1, 0)}<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r>"
                f'<a:rPr lang="en-US" sz="900">{link}</a:rPr><a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')

    deck.slide(7, linked(0, "no id", '<a:hlinkClick action="ppaction://hlinksldjump"/>')
               + linked(1, "no id, no action", "<a:hlinkClick/>"))
    deck.save(out, "links")


JUMP = 'action="ppaction://hlinksldjump"'


def linked_shape(said, on_run="", on_shape=""):
    """A shape whose run or whose own properties carry a link."""
    grey = '<a:ln w="9525"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln>'
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="11" name="{said}">{on_shape}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            f"<p:spPr>{rectangle(600000, 600000, 4000000, 900000)}{grey}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>"
            f'<a:p><a:r><a:rPr lang="en-US" sz="1800">{on_run}</a:rPr><a:t>{said}</a:t></a:r></a:p></p:txBody></p:sp>')


def one_link_a_slide(out, name, cases):
    """A deck with a slide for each of `cases`: what the shape says, and where it carries which link."""
    deck = Deck()
    for said, how in cases:
        deck.slide(7, linked_shape(said, **how))
    deck.save(out, name)


def gone_and_empty_links(out):
    """Links whose relationship is gone, links with an empty ID and links without one."""
    def click(ident, more=""):
        return f'<a:hlinkClick r:id="{ident}"{more}/>'

    told = ' tooltip="told"'
    gone = click("rId77", told)
    jump = click("rId77", f" {JUMP}")
    one_link_a_slide(out, "links-gone", [
        ("run, id gone", {"on_run": gone}),
        ("run jump, id gone", {"on_run": jump}),
        ("shape, id gone", {"on_shape": gone}),
        ("shape jump, id gone", {"on_shape": jump}),
        ("shape hover, id gone", {"on_shape": '<a:hlinkHover r:id="rId77"/>'}),
        ("run over, id gone", {"on_run": '<a:hlinkMouseOver r:id="rId77"/>'}),
        ("run file, id gone", {"on_run": click("rId77", ' action="ppaction://hlinkfile"')}),
        ("run deck, id gone",
         {"on_run": click("rId77", ' action="ppaction://hlinkpres?slideindex=1&amp;slidetitle="')}),
        ("run next slide, id gone",
         {"on_run": click("rId77", ' action="ppaction://hlinkshowjump?jump=nextslide"')}),
        ("run, own invalid address", {"on_run": click("", f' invalidUrl="http://"{told}')}),
    ])
    one_link_a_slide(out, "links-empty", [
        ("run, empty", {"on_run": click("")}),
        ("run, empty, no action", {"on_run": click("", ' action="ppaction://noaction"')}),
        ("shape, empty", {"on_shape": click("")}),
        ("shape hover, empty", {"on_shape": '<a:hlinkHover r:id=""/>'}),
    ])
    unnamed = f"<a:hlinkClick{told}/>"
    one_link_a_slide(out, "links-no-id", [("run, no id", {"on_run": unnamed})])
    one_link_a_slide(out, "links-shape-no-id", [("shape, no id", {"on_shape": unnamed})])


def with_links(text, link):
    """The comment `text` with its first two runs linked by `link` of their place."""
    count = 0

    def one(found):
        nonlocal count
        count += 1
        run = found.group(0)
        if count > 2:
            return run
        props = re.search(r"<a:rPr([^>]*?)/>", run)
        if props:
            return run.replace(props.group(0), f"<a:rPr{props.group(1)}>{link(count)}</a:rPr>", 1)
        return run.replace("<a:r>", f'<a:r><a:rPr lang="en-US">{link(count)}</a:rPr>', 1)

    return re.sub(r"<a:r>.*?</a:r>", one, text, flags=re.S)


def comment_links(out):
    """Modern comments that link to an address and to a slide, with relationships and without."""
    files = read_package(COMMENTS_BASE)
    comment = next(name for name in files if name.startswith("ppt/comments/modernComment"))
    text = files[comment].decode()

    def named(place):
        if place == 1:
            return '<a:hlinkClick r:id="rId1"/>'
        return '<a:hlinkClick r:id="rId2" action="ppaction://hlinksldjump"/>'

    def unnamed(place):
        return "<a:hlinkClick/>" if place == 1 else '<a:hlinkClick action="ppaction://hlinksldjump"/>'

    body = with_links(text, named)
    if "xmlns:r=" not in body:
        body = re.sub(r"(<p188:cmLst )", rf'\1xmlns:r="{R}" ', body, count=1)
    folder, _, leaf = comment.rpartition("/")
    related = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
               f'<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/hyperlink" '
               'Target="https://example.com/" TargetMode="External"/>'
               f'<Relationship Id="rId2" Type="{R}/slide" Target="../slides/slide2.xml"/></Relationships>')
    linked = {comment: body.encode(), f"{folder}/_rels/{leaf}.rels": related.encode()}
    write_package(out / "links-comments.pptx", {**files, **linked})
    write_package(out / "links-comment-none.pptx", {**files, comment: with_links(text, unnamed).encode()})


def link_cases(out):
    slide_links(out)
    comment_links(out)
    gone_and_empty_links(out)


def lost(out):
    """Copies of two decks, each lacking a picture that a theme, a theme override or the table styles name, or the
    relationships that lead to it."""
    themed = shared_scope_deck().package()
    tabled = styles_and_cells_deck().package()

    def picture_gone(source, part):
        target, count = re.subn(r"media/\w+\.png", "media/gone.png", source[part].decode())
        assert count, part
        return {**source, part: target.encode()}

    def without(source, part):
        return {name: data for name, data in source.items() if name != part}

    override = "ppt/theme/_rels/themeOverride1.xml.rels"
    styles = "ppt/_rels/tableStyles.xml.rels"
    write_package(out / "lost-theme.pptx", picture_gone(themed, "ppt/theme/_rels/theme1.xml.rels"))
    write_package(out / "lost-override.pptx", picture_gone(themed, override))
    write_package(out / "lost-override-rel.pptx", without(themed, override))
    write_package(out / "lost-table.pptx", picture_gone(tabled, styles))
    write_package(out / "lost-table-rel.pptx", without(tabled, styles))
