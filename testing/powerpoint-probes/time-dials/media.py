"""Writes the deck of commands aimed at a bookmark of a sound and at the sound of an effect (README.md
「Media targets」). The sound object plays a tone that rises by a step each second, so the pitch heard at
a time of the movie tells the place in the sound; it has the bookmarks `two` at 2000 ms and `six` at
6000 ms.

Usage: python3 -I media.py <out.pptx> bookmarks|effects
"""

import io
import math
import os
import struct
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from dials import A, B, C, Tree, shape_target, write  # noqa: E402
from ends import SOUND, add_parts, media_node, sound_case, stop_sounds  # noqa: E402

RATE = 16000
SECONDS = 10
# The pitch of the first second, and how much each later one adds.
FIRST_HZ, STEP_HZ = 400, 200
MARKS = '<p14:bmk name="two" time="2000"/><p14:bmk name="six" time="6000"/>'
STAIRS = "stairs.wav"
# The pitch an effect's own sound holds.
CHIME_HZ, CHIME_S = 3000, 4
CHIME = "chime.wav"
AUDIO_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio"


def wav(pitch, seconds):
    """A mono 16-bit sound whose pitch at the second `s` is `pitch(s)`, without a break in its wave."""
    turned, samples = 0.0, []
    for i in range(int(RATE * seconds)):
        turned += 2 * math.pi * pitch(i // RATE) / RATE
        samples.append(struct.pack("<h", int(12000 * math.sin(turned))))
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(samples))
    return out.getvalue()


def at_mark(name):
    return f'<p:tgtEl><p14:bmkTgt spid="{SOUND}" bmkName="{name}"/></p:tgtEl>'


CHIMING = f'<p:tgtEl><p:sndTgt r:embed="rIdChime" name="{CHIME}"/></p:tgtEl>'
OBJECT = shape_target(SOUND)


def call(tree, begin, command, target=OBJECT, ms=1, kind="call"):
    """An effect that sends `command` to `target`, `begin` ms into its group."""
    behaviour = (
        f'<p:cmd type="{kind}" cmd="{command}"><p:cBhvr><p:cTn id="{tree.id()}" dur="{ms}" fill="hold"/>{target}'
        "</p:cBhvr></p:cmd>"
    )
    return tree.effect(behaviour, str(begin), preset=(3, "mediacall", 0))


def chiming(tree, spid, begin):
    """An effect turning the dial `spid` that brings the chime as its own sound."""
    node = tree.id()
    sound = (
        f'<p:audio><p:cMediaNode><p:cTn id="{tree.id()}" display="0" masterRel="sameClick"><p:stCondLst>'
        f'<p:cond evt="begin" delay="0"><p:tn val="{node}"/></p:cond></p:stCondLst><p:endCondLst>'
        '<p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn>'
        f"{CHIMING}</p:cMediaNode></p:audio>"
    )
    return tree.effect(tree.turn(spid, 100, 2000), str(begin), after=sound, node=node)


def slide(name, build, length=6000):
    """A slide whose first step, which starts with it, holds the effects `build(tree)` and a steady turn
    of the dial C."""
    tree = Tree()
    node = tree.id()
    effects = [*build(tree), tree.effect(tree.turn(C, 250, 5000))]
    timing = tree.timing(tree.main([tree.click([tree.group(effects)], auto=True)]), media=media_node(node))
    case = sound_case(name, timing, 1.0, marks=MARKS)
    old = next(iter(m for m in case.media if m.endswith(".wav")))
    case.media = {**{k: v for k, v in case.media.items() if k != old}, STAIRS: STAIRS_WAV, CHIME: CHIME_WAV}
    case.rels = (
        *((rid, kind, target.replace(old, STAIRS)) for rid, kind, target in case.rels),
        ("rIdChime", AUDIO_REL, f"../media/{CHIME}"),
    )
    case.length = length
    return case


PLAYING = "playFrom(0.0)"


def bookmarks():
    """Commands aimed at a bookmark of the sound object."""
    # The sound taken to a bookmark while it plays, silent and paused; the command aimed at the
    # bookmark and at the sound object.
    yield slide("seek-playing", lambda t: [call(t, 500, PLAYING, ms=10000), call(t, 2000, "playFromBookmark(six)", at_mark("six"))])
    yield slide("seek-object", lambda t: [call(t, 500, PLAYING, ms=10000), call(t, 2000, "playFromBookmark(six)")])
    yield slide("seek-silent", lambda t: [call(t, 1000, "playFromBookmark(two)", at_mark("two"))])
    yield slide("seek-paused", lambda t: [
        call(t, 500, PLAYING, ms=10000), call(t, 1500, "togglePause"), call(t, 2500, "playFromBookmark(six)", at_mark("six")),
    ])
    # The command and its target name different bookmarks, then the command names none that is.
    yield slide("seek-other", lambda t: [call(t, 1000, "playFromBookmark(six)", at_mark("two"))])
    yield slide("seek-unknown", lambda t: [call(t, 500, PLAYING, ms=10000), call(t, 2000, "playFromBookmark(nine)", at_mark("nine"))])
    # The other commands aimed at a bookmark.
    yield slide("play-mark", lambda t: [call(t, 1000, PLAYING, at_mark("two"), ms=10000)])
    yield slide("stop-mark", lambda t: [
        call(t, 500, PLAYING, ms=10000), call(t, 2000, "togglePause", at_mark("two")), call(t, 3000, "togglePause", at_mark("two")),
        call(t, 4000, "stop", at_mark("six")),
    ])


def effects():
    """Commands and behaviours aimed at an effect's own sound."""
    yield slide("chime", lambda t: [chiming(t, A, 500)])
    yield slide("chime-stop", lambda t: [chiming(t, A, 500), call(t, 2000, "stop", CHIMING)])
    yield slide("chime-pause", lambda t: [chiming(t, A, 500), call(t, 2000, "togglePause", CHIMING)])
    yield slide("chime-play", lambda t: [call(t, 1000, PLAYING, CHIMING, ms=4000)])
    yield slide("chime-silenced", lambda t: [chiming(t, A, 500), stop_sounds(t, 2000)])

    # Turns aimed at the sound and at a bookmark, beside one of a dial in the same effect.
    def turned(tree):
        turn = tree.turn(B, 100, 2000)
        aimed = "".join(tree.turn(B, 100, 2000).replace(shape_target(B), at) for at in (CHIMING, at_mark("two")))
        return [chiming(tree, A, 500), tree.effect(aimed + turn, "1000")]

    yield slide("behaviours", turned)


if __name__ == "__main__":
    STAIRS_WAV = wav(lambda s: FIRST_HZ + STEP_HZ * s, SECONDS)
    CHIME_WAV = wav(lambda s: CHIME_HZ, CHIME_S)
    write(list({"bookmarks": bookmarks, "effects": effects}[sys.argv[2]]()), sys.argv[1])
    add_parts(sys.argv[1], "1")
