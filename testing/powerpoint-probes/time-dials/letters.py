"""Writes the deck of effects aimed at a range of characters (`p:txEl/p:charRg`, README.md 「Ranges of
characters」): texts of three words whose letters move, turn, grow, fade, take a colour or appear by
ranges; or, with `pieces`, ranges over wrapped lines, letters of two sizes and wide lines, and ranges
that share letters or stand beside an effect on the whole text; or, with `turns`, ranges played after one
another, some after the whole text, and ranges of paragraphs of one level and of two; or, with `built`,
ranges after an entrance of the whole text or of its paragraphs that a build names; or, with `named`,
ranges that name a build themselves. Each letter is read in the area it stands in.

Usage: python3 -I letters.py <out.pptx> [pieces|turns|built|named]
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import Case, Tree, write, xfrm  # noqa: E402

# The texts, two columns of three rows left of the clock: H of 40 pt Arial, 0.722 em wide, whose space
# is 0.278 em.
SIZE = 40
LETTER, SPACE = 0.722 * SIZE, 0.278 * SIZE
PLACES = {30: (20, 20), 31: (350, 20), 32: (20, 170), 33: (350, 170), 34: (20, 320), 35: (350, 320)}
LINE = 48
MS = 2000
PARAGRAPHS, WHOLE = "paragraphs", "whole"
# A line one level down, and the starts of effects one after another.
INNER = ">"
FIRST, NEXT = "500", "3000"
WORDS, LINES = ("HHH HHH HHH",), ("HHHH", "HHHH")
# The ends of the range PowerPoint writes for a text whose old animation it reads.
NO_LETTER = 2**32 - 1
# Two runs of a line, the second in half the size; a paragraph that wraps after its second word; and
# lines far apart.
SIZES, WRAPPED, WIDE = ((("HH", SIZE), ("HH", SIZE / 2)),), "HHH HHH HHH HHH", ("HHHH", "HHHH", 72)


def run(text, size=SIZE):
    return (
        f'<a:r><a:rPr lang="en-US" sz="{round(size * 100)}" b="0"><a:solidFill><a:srgbClr val="000000"/></a:solidFill>'
        f'<a:latin typeface="Arial"/></a:rPr><a:t>{text}</a:t></a:r>'
    )


def text(spid, lines):
    x, y = PLACES[spid]
    wrapped = isinstance(lines, str)
    lines, line = ((lines,) if wrapped else lines), LINE
    if isinstance(lines[-1], int):
        *lines, line = lines
    level = lambda runs: ' lvl="1" marL="0" indent="0"' if isinstance(runs, str) and runs.startswith(INNER) else ""
    paragraphs = "".join(
        f'<a:p><a:pPr{level(runs)} algn="l"><a:lnSpc><a:spcPts val="{line * 100}"/></a:lnSpc></a:pPr>'
        f'{run(runs.removeprefix(INNER)) if isinstance(runs, str) else "".join(run(*each) for each in runs)}</a:p>'
        for runs in lines
    )
    width = 7 * LETTER if wrapped else 9 * LETTER + 2 * SPACE + 10
    wrap = "square" if wrapped else "none"
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="letters {spid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(x, y, width, 100)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
        f'<p:txBody><a:bodyPr wrap="{wrap}" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t"/><a:lstStyle/>'
        f"{paragraphs}</p:txBody></p:sp>"
    )


def range_target(spid, first, end):
    """The characters from `first` to before `end`; the paragraphs `end` where `first` is `PARAGRAPHS`; the
    whole shape where it is `WHOLE`."""
    if first == WHOLE:
        return f'<p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>'
    if first == PARAGRAPHS:
        return (
            f'<p:tgtEl><p:spTgt spid="{spid}"><p:txEl><p:pRg st="{end[0]}" end="{end[1]}"/></p:txEl></p:spTgt></p:tgtEl>'
        )
    return f'<p:tgtEl><p:spTgt spid="{spid}"><p:txEl><p:charRg st="{first}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl>'


def common(tree, target, names=(), ms=MS):
    listed = "".join(f"<p:attrName>{name}</p:attrName>" for name in names)
    listed = f"<p:attrNameLst>{listed}</p:attrNameLst>" if names else ""
    return f'<p:cBhvr><p:cTn id="{tree.id()}" dur="{ms}" fill="hold"/>{target}{listed}</p:cBhvr>'


def moved(tree, target):
    return (
        '<p:animMotion origin="layout" path="M 0 0 L 0 0.08 E" pathEditMode="relative" ptsTypes="AA">'
        f'{common(tree, target, ("ppt_x", "ppt_y"))}</p:animMotion>'
    )


def rotated(tree, target):
    return f'<p:animRot by="5400000">{common(tree, target, ("r",))}</p:animRot>'


def grown(tree, target):
    return f'<p:animScale>{common(tree, target)}<p:by x="150000" y="150000"/></p:animScale>'


def shown(tree, target):
    return (
        f'<p:set>{common(tree, target, ("style.visibility",), 1)}<p:to><p:strVal val="visible"/></p:to></p:set>'
        f'<p:animEffect transition="in" filter="fade">{common(tree, target)}</p:animEffect>'
    )


def coloured(tree, target):
    return (
        f'<p:animClr clrSpc="rgb" dir="cw">{common(tree, target, ("style.color",))}<p:to><a:srgbClr val="FFFFFF"/></p:to></p:animClr>'
    )


KINDS = {
    moved: (42, "path", 0), rotated: (8, "emph", 0), grown: (6, "emph", 0), shown: (10, "entr", 0), coloured: (3, "emph", 2),
}


def slide(name, *aimed, builds="", length=4000, grouped=None):
    """A slide of texts, each `(lines, [(behaviours, first, end), ...])`; every effect begins 1000 ms
    into the slide, or at a fourth value. With `builds` every effect names the build's group, or only
    those on the targets `grouped` names; a fifth value is the group an effect names whatever they say."""
    tree = Tree()
    effects, shapes = [], ""
    for spid, (lines, ranges) in zip(PLACES, aimed):
        shapes += text(spid, lines)
        for build, first, end, *start in ranges:
            begins = start[0] if start else "1000"
            group = start[1] if start[1:] else "0" if builds and (grouped is None or first in grouped) else None
            named = "" if group is None else f' grpId="{group}"'
            effects.append(tree.effect(build(tree, range_target(spid, first, end)), begins, preset=KINDS[build], attrs=named))
    main = tree.main([tree.click([tree.group(effects)], auto=True)])
    return Case(name, tree.timing(main, builds=builds), dials=(), shapes=shapes, length=length)


def cases():
    # Which letters a range holds: its ends, one place, over a paragraph's end, past the text.
    yield slide(
        "ranges", (WORDS, [(moved, 0, 3)]), (WORDS, [(moved, 4, 7)]), (WORDS, [(moved, 1, 1)]),
        (LINES, [(moved, 2, 7)]), (WORDS, [(moved, 0, 11)]), (WORDS, [(moved, 8, 20)]),
    )
    yield slide(
        "ranges-edges", (WORDS, [(moved, 1, 2)]), (WORDS, [(moved, 3, 4)]), (LINES, [(moved, 5, 6)]),
        (LINES, [(moved, 4, 5)]), (WORDS, [(moved, 5, 2)]), (WORDS, [(moved, 20, 30)]),
    )
    # What each kind of behaviour does with a range, and the point it turns and grows about.
    yield slide(
        "kinds", (WORDS, [(rotated, 0, 3)]), (WORDS, [(grown, 0, 3)]), (WORDS, [(shown, 0, 3)]), (WORDS, [(coloured, 0, 3)]),
        (LINES, [(rotated, 2, 7)]), (LINES, [(grown, 2, 7)]),
    )
    # Two ranges that share letters, and a range beside one of a later effect.
    yield slide(
        "shared", (WORDS, [(moved, 0, 7), (rotated, 4, 11)]), (WORDS, [(shown, 0, 3), (shown, 4, 7)]),
        (WORDS, [(moved, 0, 5), (moved, 3, 8)]), (LINES, [(shown, 0, 9)]), (WORDS, [(coloured, 2, 6), (moved, 4, 9)]),
        (LINES, [(shown, 1, 3), (moved, 6, 8)]),
    )


def pieces():
    # What a range turns and grows about: over a wrapped line, in one size of two, over both, between
    # wide lines, and beside a range of paragraphs.
    yield slide(
        "pieces", (WRAPPED, [(rotated, 4, 11)]), (WRAPPED, [(grown, 4, 11)]), (SIZES, [(rotated, 2, 4)]),
        (SIZES, [(rotated, 1, 3)]), (WIDE, [(rotated, 0, 4)]), (LINES, [(rotated, PARAGRAPHS, (0, 1))]),
    )
    yield slide(
        "overlapping", (WORDS, [(rotated, 0, 7), (moved, 4, 11)]), (WORDS, [(rotated, 2, 6), (moved, 4, 9)]),
        (WORDS, [(shown, 2, 6), (moved, 4, 9)]), (WORDS, [(coloured, 0, 3), (moved, 4, 7)]),
        (WORDS, [(coloured, WHOLE, None), (moved, 4, 7)]), (WORDS, [(moved, 4, 11), (rotated, 0, 7)]),
    )
    yield slide(
        "nested", (WORDS, [(coloured, 0, 7), (moved, 4, 11)]), (WORDS, [(moved, 0, 7), (shown, 0, 7)]),
        (WORDS, [(moved, 0, 11), (rotated, 4, 7)]), (WORDS, [(rotated, 4, 7), (moved, 0, 11)]),
        (WORDS, [(moved, 0, 3), (rotated, 0, 7)]), (WORDS, [(moved, WHOLE, None), (rotated, 4, 7)]),
    )
    yield slide(
        "whole", (WORDS, [(rotated, 5, 2)]), (WORDS, [(rotated, 0, 11)]), (WORDS, [(rotated, WHOLE, None)]),
        (WORDS, [(shown, 5, 2)]), (WORDS, [(shown, 20, 30)]), (LINES, [(rotated, 5, 2)]),
    )


def turns():
    # One effect after another, on the whole text and on a range of it.
    yield slide(
        "after", (WORDS, [(shown, WHOLE, None, FIRST), (moved, 4, 7, NEXT)]), (WORDS, [(moved, 4, 7, FIRST), (moved, WHOLE, None, NEXT)]),
        (WORDS, [(moved, WHOLE, None, FIRST), (rotated, 4, 7, NEXT)]), (WORDS, [(moved, 0, 11, FIRST), (rotated, 4, 7, NEXT)]),
        (WORDS, [(rotated, 0, 3, FIRST), (moved, 0, 7, NEXT)]), (WORDS, [(coloured, WHOLE, None, FIRST), (moved, 4, 7, NEXT)]),
        length=5500,
    )
    yield slide(
        "after-shared", (WORDS, [(rotated, 0, 7, FIRST), (moved, 4, 11, NEXT)]), (WORDS, [(shown, 0, 7, FIRST), (moved, 4, 11, NEXT)]),
        (WORDS, [(coloured, 0, 7, FIRST), (moved, 4, 11, NEXT)]), (WORDS, [(shown, 0, 3, FIRST), (shown, 0, 7, NEXT)]),
        (LINES, [(rotated, PARAGRAPHS, (0, 0), FIRST), (moved, 1, 3, NEXT)]), (LINES, [(moved, 1, 3, FIRST), (moved, PARAGRAPHS, (0, 0), NEXT)]),
        length=5500,
    )
    # Paragraphs named together: of one level, the second a level down, and a third after them; without
    # and with the build that names their levels.
    ranges = (
        (LINES, [(rotated, PARAGRAPHS, (0, 1))]), (("HHHH", INNER + "HHHH"), [(rotated, PARAGRAPHS, (0, 1))]),
        (LINES, [(moved, PARAGRAPHS, (0, 1))]), (("HHHH", INNER + "HHHH"), [(moved, PARAGRAPHS, (0, 1))]),
        (("HH", "HH", "HH", 32), [(shown, PARAGRAPHS, (0, 1))]), (("HH", INNER + "HH", "HH", 32), [(moved, PARAGRAPHS, (0, 2))]),
    )
    yield slide("paragraphs", *ranges)
    builds = "".join(f'<p:bldP spid="{spid}" grpId="0" build="p"/>' for spid in PLACES)
    yield slide("paragraphs-built", *ranges, builds=f"<p:bldLst>{builds}</p:bldLst>")


def built_as(*kinds):
    listed = "".join(f'<p:bldP spid="{spid}" grpId="0" build="{kind}"/>' for spid, kind in zip(PLACES, kinds))
    return f"<p:bldLst>{listed}</p:bldLst>"


def built():
    # An entrance or a move of the whole text, or of its paragraphs, then an effect on letters of it, with
    # the builds PowerPoint writes: `whole` for a text as one object, `p` for one by paragraphs.
    first, second = [PARAGRAPHS, (0, 0)], [PARAGRAPHS, (1, 1)]
    ranges = (
        (WORDS, [(shown, WHOLE, None, FIRST), (moved, 4, 7, NEXT)]), (WORDS, [(moved, WHOLE, None, FIRST), (rotated, 4, 7, NEXT)]),
        (WORDS, [(shown, *first, FIRST), (moved, 4, 7, NEXT)]), (WORDS, [(shown, *first, FIRST), (coloured, 4, 7, NEXT)]),
        (WORDS, [(shown, WHOLE, None, FIRST), (coloured, 4, 7, NEXT)]),
        (LINES, [(shown, *first, FIRST), (shown, *second, FIRST), (moved, 1, 3, NEXT)]),
    )
    builds = built_as("whole", "whole", "p", "p", "whole", "p")
    yield slide("built", *ranges, builds=builds, length=5500)
    yield slide("built-paragraphs", *ranges, builds=builds, length=5500, grouped=(WHOLE, PARAGRAPHS))


def named():
    # An effect on letters that names a build and stands alone, and the range without a letter, with and
    # without a build that names it.
    yield slide(
        "named-alone", (WORDS, [(moved, 4, 7)]), (WORDS, [(shown, 4, 7)]), (WORDS, [(shown, NO_LETTER, NO_LETTER)]),
        (WORDS, [(shown, NO_LETTER, NO_LETTER, "1000", None)]), (WORDS, [(moved, 4, 7)]),
        (LINES, [(shown, PARAGRAPHS, (0, 0), "500"), (shown, PARAGRAPHS, (1, 1), "1500")]),
        builds=built_as("whole", "whole", "whole", "whole", "p", "p"),
    )
    # When the second paragraph starts beside an effect on letters, by the place and the start of that effect;
    # two effects on letters; one that names a group no build has.
    first, second = (shown, PARAGRAPHS, (0, 0)), (shown, PARAGRAPHS, (1, 1))
    yield slide(
        "named-beside", (WORDS, [(moved, 0, 3, "500"), (moved, 8, 11, "3000")]),
        (LINES, [(*first, "500"), (*second, "1500"), (moved, 1, 3, "3000")]),
        (LINES, [(*first, "500"), (*second, "1500"), (moved, 6, 8, "3000")]),
        (LINES, [(*first, "500"), (moved, 1, 3, "1500"), (*second, "3000")]),
        (LINES, [(moved, 1, 3, "500"), (*first, "1500"), (*second, "3000")]),
        (WORDS, [(shown, WHOLE, None, "500"), (moved, 4, 7, "3000", "1")]),
        builds=built_as("whole", "p", "p", "p", "p", "whole"), length=5500,
    )


if __name__ == "__main__":
    asked = sys.argv[2:]
    decks = {"pieces": pieces, "turns": turns, "built": built, "named": named}
    write(list(decks.get(asked[0] if asked else "", cases)()), sys.argv[1])
