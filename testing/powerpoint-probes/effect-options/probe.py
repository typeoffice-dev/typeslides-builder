"""Reads the timing XML PowerPoint for macOS writes for the options of an effect: repeats,
reversal, rewinding, acceleration, speed, text builds, triggers, emphases and motion paths, each with
an effect after it whose group states when PowerPoint takes the first one to end.

    python3 -I probe.py <work-dir>              # the whole run: base.pptx, options.pptx, options.log
    python3 -I probe.py --list                  # the cases, a line each, in slide order
    python3 -I probe.py --script                # the AppleScript of the run
    python3 -I ../animation-xml/extract.py <work-dir>/options.pptx [<slide number>...]

`<work-dir>` is a folder under
~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/. The run holds the
PowerPoint lock (../lib/powerpoint.py), has PowerPoint add one case's effects to each slide of the base
deck and saves it; a case PowerPoint refuses is named in options.log and leaves its slide as far as
it came.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))

import powerpoint  # noqa: E402
from probe_deck import LAYOUT_REL, Slide, relationships, slide_xml, write_deck, xfrm  # noqa: E402

BASE = os.path.join(HERE, "..", "..", "corpus", "decks", "generated", "latin-bullets.pptx")

FLY = "set e to add effect seq for box fx animation type fly"
FADE = "set e to add effect seq for box fx animation type fade"
LEFT = "set e to add effect seq for box fx animation type left path"
# The effect after the case's own one: its group's delay is the end PowerPoint takes for the case.
NEXT = "add effect seq for nextBox fx animation type fade trigger after previous"


def timing(*settings, effect=FLY):
    """The effect with `settings` of its timing, each `(property, value)`."""
    return [effect, *(f"set {name} of timing of e to {value}" for name, value in settings)]


def read(*names):
    """Logs what PowerPoint answers for properties of the effect's timing."""
    return [f'set said to said & " {n}=" & ({n} of timing of e as text)' for n in names]


def path(kind):
    return [f"set e to add effect seq for box fx animation type {kind} path"]


def emphasis(kind, *settings):
    """An emphasis with `settings` of its parameters, each `(property, value)`."""
    lines = [f"set e to add effect seq for box fx animation type {kind}"]
    return lines + [f"set {name} of effect parameters of e to {value}" for name, value in settings]


COUNTS = ("repeat count", "repeat duration", "duration")

# (name, the AppleScript lines, whether the effect after it is added)
CASES = [
    ("plain", timing() + read(*COUNTS, "speed", "acceleration", "deceleration"), True),
    ("reverse", timing(("autoreverse", "true")), True),
    ("repeat-2", timing(("repeat count", 2)), True),
    ("repeat-3-reverse", timing(("repeat count", 3), ("autoreverse", "true")), True),
    ("repeat-duration", timing(("repeat duration", 2.5)), True),
    ("repeat-minus-1", timing(("repeat count", -1)) + read(*COUNTS), True),
    ("repeat-minus-2", timing(("repeat count", -2)) + read(*COUNTS), True),
    ("repeat-minus-3", timing(("repeat count", -3)) + read(*COUNTS), True),
    ("repeat-0", timing(("repeat count", 0)) + read(*COUNTS), True),
    ("rewind", timing(("rewind", "true")), True),
    ("rewind-repeat-2", timing(("rewind", "true"), ("repeat count", 2)), True),
    ("acceleration", timing(("acceleration", 0.3)) + read("smooth start", "smooth end"), True),
    ("deceleration", timing(("deceleration", 0.4)) + read("smooth start", "smooth end"), True),
    ("both-accelerations", timing(("acceleration", 0.3), ("deceleration", 0.4)), True),
    ("smooth-start", timing(("smooth start", "true")) + read("acceleration", "deceleration"), True),
    ("smooth-end", timing(("smooth end", "true")) + read("acceleration", "deceleration"), True),
    ("smooth-both", timing(("smooth start", "true"), ("smooth end", "true")), True),
    ("speed-2", timing(("speed", 2)) + read("duration"), True),
    ("speed-half", timing(("speed", 0.5)) + read("duration"), True),
    ("speed-2-repeat-2", timing(("speed", 2), ("repeat count", 2)), True),
    ("duration-2", timing(("duration", 2)), True),
    ("duration-2-reverse-repeat-2", timing(("duration", 2), ("autoreverse", "true"), ("repeat count", 2)), True),
    ("restart-always", timing(("restart", "restart always")), True),
    ("restart-when-off", timing(("restart", "restart when off")), True),
    ("restart-never", timing(("restart", "never restart")), True),
    ("fade-reverse-repeat-2", timing(("autoreverse", "true"), ("repeat count", 2), effect=FADE), True),
    ("words", [FADE, "convert to text unit effect seq Effect e unit by word"], True),
    ("letters", [FADE, "convert to text unit effect seq Effect e unit by character"], True),
    ("words-duration-2", [FADE, "set f to convert to text unit effect seq Effect e unit by word",
                          "set duration of timing of f to 2"], True),
    ("words-repeat-2", [FADE, "set f to convert to text unit effect seq Effect e unit by word",
                        "set repeat count of timing of f to 2"], True),
    ("fly-letters", [FLY, "convert to text unit effect seq Effect e unit by character"], True),
    ("paragraphs-click", ["add effect seq for box fx animation type fade level text by first level"], True),
    ("paragraphs-with", ["add effect seq for box fx animation type fade level text by first level "
                         "trigger with previous"], True),
    ("paragraphs-after", ["add effect seq for box fx animation type fade level text by first level "
                          "trigger after previous"], True),
    ("paragraphs-all-levels", ["add effect seq for box fx animation type fade level text by all levels"], True),
    ("paragraphs-second-level", ["add effect seq for box fx animation type fade level text by second level"], True),
    ("paragraphs-no-levels", ["add effect seq for box fx animation type fade level text by no levels"], True),
    ("trigger", ["set own to add sequence tl",
                 "add effect own for box fx animation type fade trigger on shape click"], False),
    ("trigger-chain", ["set own to add sequence tl",
                       "add effect own for box fx animation type fade trigger on shape click",
                       "add effect own for nextBox fx animation type fade trigger with previous",
                       "add effect own for button fx animation type fade trigger after previous"], False),
    ("trigger-twice", ["set own to add sequence tl",
                       "add effect own for box fx animation type fade trigger on shape click",
                       "add effect own for nextBox fx animation type fade trigger on shape click"], False),
    ("trigger-beside-main", [FADE, "set own to add sequence tl",
                             "add effect own for nextBox fx animation type fade trigger on shape click"], False),
    ("spin", emphasis("spin") + ['set said to said & " amount=" & (amount of effect parameters of e as text)'], True),
    ("spin-90", emphasis("spin", ("amount", 90)), True),
    ("spin-back", emphasis("spin", ("amount", -180)), True),
    ("grow", emphasis("grow shrink") + ['set said to said & " size2=" & (size2 of effect parameters of e as text)'], True),
    ("grow-50", emphasis("grow shrink", ("size2", 50)), True),
    ("grow-across", emphasis("grow shrink", ("direction", "horizontal")), True),
    ("transparency", emphasis("transparency") + [
        'set said to said & " amount=" & (amount of effect parameters of e as text)'], True),
    ("transparency-75", emphasis("transparency", ("amount", 0.75)), True),
    ("fill-colour", emphasis("change fill color"), True),
    ("line-colour", emphasis("change line color"), True),
    ("font-colour", emphasis("change font color"), True),
    ("font-size-200", emphasis("change font size", ("size2", 200)), True),
    ("pulse", emphasis("flash bulb"), True),
    ("colour-pulse", emphasis("flicker"), True),
    ("teeter", emphasis("teeter"), True),
    ("blink", emphasis("blast"), True),
    ("path-left", path("left"), True),
    ("path-right", path("right"), True),
    ("path-up", path("up"), True),
    ("path-down", path("down"), True),
    ("path-diagonal", path("diagonal down right"), True),
    ("path-circle", path("circle"), True),
    ("path-arc", path("arc down"), True),
    ("path-turn", path("turn right"), True),
    ("path-loops", path("loop de loop"), True),
    ("path-left-not-smooth", timing(("smooth start", "false"), ("smooth end", "false"), effect=LEFT), True),
    ("path-left-reverse", timing(("autoreverse", "true"), effect=LEFT), True),
    ("path-custom", ["set e to add effect seq for box fx animation type custom",
                     "set b to add behavior e type animation type motion",
                     'set path of motion effect of b to "M 0 0 L 0.25 0 C 0.3 0.1 0.35 0.1 0.4 0 E"'], True),
    ("path-edited", [LEFT, "set b to animation behavior 1 of e",
                     'set path of motion effect of b to "M 0 0 L 0.25 0 L 0.25 0.25 E"',
                     'set said to said & " path=" & (path of motion effect of b)'], True),
]


def box(shape_id, name, frame, paragraphs, colour):
    runs = "".join(
        f'<a:p><a:pPr lvl="{level}"/><a:r><a:rPr lang="{lang}" sz="2400"/><a:t>{text}</a:t></a:r></a:p>'
        for text, lang, level in paragraphs
    )
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{shape_id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
        f'<p:spPr>{xfrm(*frame)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></p:spPr>'
        '<p:txBody><a:bodyPr wrap="square" anchor="ctr"><a:noAutofit/></a:bodyPr><a:lstStyle/>'
        f"{runs}</p:txBody></p:sp>"
    )


def base(path_out):
    shapes = (
        box(2, "box", (60, 60, 500, 260),
            [("Alpha bravo charlie", "en-US", 0), ("가나 다라", "ko-KR", 1), ("Delta echo", "en-US", 0)], "4472C4")
        + box(3, "next", (620, 60, 240, 120), [("Next", "en-US", 0)], "ED7D31")
        + box(4, "button", (620, 240, 240, 120), [("Button", "en-US", 0)], "70AD47")
    )
    rels = relationships(("rId1", LAYOUT_REL, "../slideLayouts/slideLayout1.xml"))
    write_deck(BASE, path_out, [Slide(slide_xml(shapes), rels) for _ in CASES])


def script():
    out = ["on run argv", "set inPath to POSIX file (item 1 of argv)", "set outPath to POSIX file (item 2 of argv)",
           'set report to ""', 'tell application "Microsoft PowerPoint"', "with timeout of 300 seconds", "open inPath",
           "set pres to active presentation"]
    for number, (name, lines, followed) in enumerate(CASES, 1):
        out += [f'set said to ""', "try", f"set s to slide {number} of pres", "set tl to timeline of s",
                "set seq to main sequence of tl", "set box to shape 1 of s", "set nextBox to shape 2 of s",
                "set button to shape 3 of s", *lines, *([NEXT] if followed else []),
                f'set report to report & "{number} {name}: added" & said & linefeed',
                "on error why number code",
                f'set report to report & "{number} {name}: refused " & code & " " & why & said & linefeed', "end try"]
    out += ["save pres in outPath as save as Open XML presentation", "close pres saving no", "end timeout", "end tell",
            "return report", "end run"]
    return "\n".join(out)


def main(work):
    powerpoint.hold_lock()
    os.makedirs(work, exist_ok=True)
    source, saved = os.path.join(work, "effect-options-base.pptx"), os.path.join(work, "options.pptx")
    base(source)
    with powerpoint.Session() as ppt:
        if not powerpoint.launch():
            print("FAILED: PowerPoint did not start")
            return 2
        ppt.refuse_if_blocked(source, os.path.basename(saved))
        ppt.watch(source)
        ppt.watch(saved)
        if os.path.exists(saved):
            os.remove(saved)
        status, said = ppt.osascript(script(), source, saved, timeout=330, output=saved)
        with open(os.path.join(work, "options.log"), "w", encoding="utf-8") as log:
            log.write(said + "\n")
        seen = powerpoint.dialog([os.path.basename(source), os.path.basename(saved)])
        if seen:
            powerpoint.escape()
            print(f"DIALOG: {seen}")
            return 1
    if status != 0 or not os.path.exists(saved):
        print(f"FAILED: status {status}: {said[-400:]}")
        return 2
    print(f"SAVED: {saved}; {said.count(': refused')} of {len(CASES)} cases refused")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--list"]:
        for number, (name, _, _) in enumerate(CASES, 1):
            print(number, name)
    elif sys.argv[1:] == ["--script"]:
        print(script())
    elif len(sys.argv) == 2:
        sys.exit(main(sys.argv[1]))
    else:
        sys.exit(__doc__)
