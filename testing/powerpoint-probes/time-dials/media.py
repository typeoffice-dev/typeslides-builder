"""Writes the decks of commands that take a sound to a bookmark and of behaviours aimed at the sound of an
effect or at a bookmark (README.md 「Media targets」). The sound object plays a tone that rises by a step each
second, so the pitch heard at a time of the movie tells the place in the sound; it has the bookmarks
`two` at 2000 ms and `six` at 6000 ms.

PowerPoint takes a file whole or offers to repair it, so each form of target it may refuse has a deck of
its own.

Usage: python3 -I media.py <out.pptx> bookmarks|capitals|ended|unknown|effects|sound-commands|sound-turns|mark-commands|mark-turns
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
    """Commands that take the sound object to a bookmark while it plays, silent and paused."""
    yield slide("seek-playing", lambda t: [call(t, 500, PLAYING, ms=10000), call(t, 2000, "playFromBookmark(six)")])
    yield slide("seek-silent", lambda t: [call(t, 1000, "playFromBookmark(two)")])
    yield slide("seek-paused", lambda t: [
        call(t, 500, PLAYING, ms=10000), call(t, 1500, "togglePause"), call(t, 2500, "playFromBookmark(six)"),
    ])


def capitals():
    """A bookmark named in capitals."""
    yield slide("seek-capitals", lambda t: [call(t, 1000, "playFromBookmark(TWO)")])


def ended():
    """A bookmark a sound is taken to after it has played out."""
    yield slide("seek-ended", lambda t: [call(t, 500, "playFrom(9.0)", ms=1000), call(t, 2500, "playFromBookmark(two)")])


def unknown():
    """A bookmark the sound has not, while it plays and while it is silent."""
    yield slide("seek-unknown", lambda t: [call(t, 500, PLAYING, ms=10000), call(t, 2000, "playFromBookmark(nine)")])
    yield slide("seek-unknown-silent", lambda t: [call(t, 1000, "playFromBookmark(nine)")])


def effects():
    """An effect's own sound: played to its end, and silenced by a later effect."""
    yield slide("chime", lambda t: [chiming(t, A, 500)])
    yield slide("chime-silenced", lambda t: [chiming(t, A, 500), stop_sounds(t, 2000)])


def sound_commands():
    """Commands aimed at an effect's own sound."""
    yield slide("chime-stop", lambda t: [chiming(t, A, 500), call(t, 2000, "stop", CHIMING)])
    yield slide("chime-pause", lambda t: [chiming(t, A, 500), call(t, 2000, "togglePause", CHIMING)])
    yield slide("chime-play", lambda t: [call(t, 1000, PLAYING, CHIMING, ms=4000)])


def turned(target):
    """A turn aimed at `target`, after one of a dial in the same effect."""
    def build(tree):
        aimed = tree.turn(B, 100, 2000).replace(shape_target(B), target)
        return [chiming(tree, A, 500), tree.effect(tree.turn(B, 100, 2000) + aimed, "1000")]

    return build


def sound_turns():
    """A turn aimed at an effect's own sound."""
    yield slide("turn-sound", turned(CHIMING))


def mark_commands():
    """A command aimed at a bookmark."""
    yield slide("seek-mark", lambda t: [call(t, 1000, "playFromBookmark(two)", at_mark("two"))])


def mark_turns():
    """A turn aimed at a bookmark."""
    yield slide("turn-mark", turned(at_mark("two")))


DECKS = {
    "bookmarks": bookmarks,
    "capitals": capitals,
    "ended": ended,
    "unknown": unknown,
    "effects": effects,
    "sound-commands": sound_commands,
    "sound-turns": sound_turns,
    "mark-commands": mark_commands,
    "mark-turns": mark_turns,
}


if __name__ == "__main__":
    STAIRS_WAV = wav(lambda s: FIRST_HZ + STEP_HZ * s, SECONDS)
    CHIME_WAV = wav(lambda s: CHIME_HZ, CHIME_S)
    write(list(DECKS[sys.argv[2]]()), sys.argv[1])
    add_parts(sys.argv[1], "1")
