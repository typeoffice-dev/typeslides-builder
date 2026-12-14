"""Writes a deck whose one slide plays the same effect sound twice: with the slide, box A at 0 s
and box B at 1 s, both with the sound `ab.wav`, whose first second is a 440 Hz tone and whose next
three seconds are an 880 Hz tone. A movie of it tells a second start of a sound playing from a
second copy beside the first (440 Hz and 880 Hz sound together from 1 s) from a start that
restarts it (440 Hz alone again from 1 s).

Usage: python3 -I same.py <out.pptx>
"""
import io
import math
import os
import struct
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))

from make_deck import BACKGROUNDS, BASE, box, rels, slide, sound, timing  # noqa: E402
from probe_deck import Slide, write_deck  # noqa: E402

RATE = 22050


def two_tones():
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        frames = []
        for i in range(int(RATE * 4.0)):
            freq = 440 if i < RATE else 880
            frames.append(struct.pack("<h", int(16384 * math.sin(2 * math.pi * freq * i / RATE))))
        w.writeframes(b"".join(frames))
    return out.getvalue()


def main(path):
    s1 = slide(box(2, 100) + box(3, 300), BACKGROUNDS[0], '<p:transition advTm="6000"/>', timing(
        [(2, 0, lambda n: sound(n, "rIdA", "ab.wav")), (3, 1000, lambda n: sound(n, "rIdA", "ab.wav"))], True))
    end = slide("", BACKGROUNDS[3], '<p:transition advTm="1000"/>')
    write_deck(BASE, path, [Slide(s1, rels(("rIdA", "ab.wav")), {"ab.wav": two_tones()}), Slide(end, rels(), {})])
    import zipfile
    src = zipfile.ZipFile(path)
    items = [(i, src.read(i.filename)) for i in src.infolist()]
    src.close()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for item, data in items:
            if item.filename == "[Content_Types].xml" and b'Extension="wav"' not in data:
                data = data.replace(b"</Types>", b'<Default Extension="wav" ContentType="audio/x-wav"/></Types>')
            out.writestr(item, data)


if __name__ == "__main__":
    main(sys.argv[1])
