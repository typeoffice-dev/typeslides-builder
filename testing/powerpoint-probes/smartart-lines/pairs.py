"""Writes one copy of the exported mixed deck (mixed.tsx) a face pair: its theme's minor Latin and
East Asian fonts set to the pair, and the placeholders K1 to K5 in its diagram parts set to words
of the pair's script, so a node line holding Latin and East Asian words draws in both faces.

Usage: python3 -I pairs.py <exported.pptx> <out dir> [fit|sweep]
Writes <out dir>/<pair key>.pptx for every pair of PAIRS (of FIT with `fit`, for fit.tsx; of SWEEP
with `sweep`, for sweep.tsx) and prints the keys.
"""

import os
import re
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rezip import rezipped  # noqa: E402

# Pair key: Latin family, East Asian family, the five words K1 to K5 stand for. In the first four
# the Latin face's own line is shorter than the East Asian face's (1.3 times the single-line
# extent) above and below the baseline alike. In the last three the Latin face's line is the
# taller and reaches further above, the East Asian face's further below (Bauhaus 93 1.2275 above
# and 0.2329 below, Gabriola 1.3835 and 0.3164, MingLiU 0.9508 and 0.3492, Batang 1.0084 and
# 0.2916 of the size), so a line holding both is told apart as the taller line or the two joined.
WORDS = {
    "ko": ["계획", "구축", "초안", "검토", "출시"],
    "ja": ["計画", "構築", "下書き", "確認", "出荷"],
    "zh": ["计划", "构建", "草稿", "审核", "发布"],
    "tw": ["計劃", "構建", "草稿", "審核", "發佈"],
}
PAIRS = {
    "calibri-malgun": ("Calibri", "Malgun Gothic", WORDS["ko"]),
    "arial-meiryo": ("Arial", "Meiryo", WORDS["ja"]),
    "candara-yugothic": ("Candara", "Yu Gothic", WORDS["ja"]),
    "times-yahei": ("Times New Roman", "Microsoft YaHei", WORDS["zh"]),
    "bauhaus-mingliu": ("Bauhaus 93", "MingLiU", WORDS["tw"]),
    "gabriola-mingliu": ("Gabriola", "MingLiU", WORDS["tw"]),
    "bauhaus-batang": ("Bauhaus 93", "Batang", WORDS["ko"]),
}
# The fit deck's pairs: Arial and Meiryo, and each with another face of the same script.
FIT = {
    "arial-meiryo": ("Arial", "Meiryo", WORDS["ja"]),
    "calibri-meiryo": ("Calibri", "Meiryo", WORDS["ja"]),
    "arial-yugothic": ("Arial", "Yu Gothic", WORDS["ja"]),
    "arial-malgun": ("Arial", "Malgun Gothic", WORDS["ko"]),
}
# The sweep deck's pairs: Arial with Meiryo and with Yu Gothic, and four faces set as both fonts.
SWEEP = {
    "arial-meiryo": ("Arial", "Meiryo", WORDS["ja"]),
    "arial-yugothic": ("Arial", "Yu Gothic", WORDS["ja"]),
    "yugothic-yugothic": ("Yu Gothic", "Yu Gothic", WORDS["ja"]),
    "meiryo-meiryo": ("Meiryo", "Meiryo", WORDS["ja"]),
    "yahei-yahei": ("Microsoft YaHei", "Microsoft YaHei", WORDS["zh"]),
    "calibri-calibri": ("Calibri", "Calibri", WORDS["ja"]),
}


def themed(text, latin, ea):
    """The theme part with its minor Latin and East Asian typefaces set."""

    def minor(m):
        block = m.group(0)
        block, n = re.subn(r'(<a:latin typeface=")[^"]*(")', rf"\g<1>{latin}\g<2>", block, count=1)
        assert n == 1, "minor latin"
        block, n = re.subn(r'(<a:ea typeface=")[^"]*(")', rf"\g<1>{ea}\g<2>", block, count=1)
        assert n == 1, "minor ea"
        return block

    text, n = re.subn(r"<a:minorFont>.*?</a:minorFont>", minor, text, flags=re.S)
    assert n == 1, n
    return text


def worded(text, words):
    """A diagram part with K1 to K5 set to `words`."""
    return re.sub(r"K([1-5])(?=[<\s])", lambda m: words[int(m.group(1)) - 1], text)


SRC, OUT = sys.argv[1], sys.argv[2]
if sys.argv[3:] == ["fit"]:
    PAIRS = FIT
if sys.argv[3:] == ["sweep"]:
    PAIRS = SWEEP
os.makedirs(OUT, exist_ok=True)
zin = zipfile.ZipFile(rezipped(SRC))
for key, (latin, ea, words) in PAIRS.items():
    with zipfile.ZipFile(os.path.join(OUT, key + ".pptx"), "w", zipfile.ZIP_DEFLATED) as out:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if re.fullmatch(r"ppt/theme/theme\d+\.xml", item.filename):
                data = themed(data.decode(), latin, ea).encode()
            if re.fullmatch(r"ppt/diagrams/(data|drawing)\d+\.xml", item.filename):
                data = worded(data.decode(), words).encode()
            out.writestr(item.filename, data)
print(" ".join(PAIRS))
