"""Writes justified-text.pptx, justified-cells.pptx, justified-words.pptx and cases.json into <out-dir>: where
PowerPoint puts the room of the lines of justified and distributed paragraphs (`a:pPr@algn` just, justLow, dist,
thaiDist).

One text a slide on a 720 x 405 pt slide, in six boxes of the same size: flush left, which gives every
character its natural place and the lines their breaks, then `just`, `justLow`, `dist`, `thaiDist`, and
`just` in a paragraph of the other direction. The texts are Latin, Korean, Japanese, Chinese, Thai, Arabic,
Hebrew and Hindi words, alone and mixed, with runs of spaces, tabs, line breaks, no-break spaces, runs of
other sizes and faces, lines of one word and of one letter. Then the bodies: columns, turned, vertical and
stacked ones, shrunk text, text that does not wrap, centred blocks and warps; then what tells which
letters are spread: Latin lines among Korean ones, words under the other's language, signs, the short
words of a form and an equation among words. justified-cells.pptx holds the same questions in the cells of
tables, which PowerPoint lays out alike whatever else their deck holds (`make_state_decks.py`), and
justified-words.pptx, in cells too, an Arabic word a line, which tells where a word is drawn out.

Usage: python3 -I make_deck.py <out-dir>
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from text_boxes import Deck, E, chinese, equation, japanese, korean, paragraph, run, thai, write_decks  # noqa: E402

ALGNS = ("l", "just", "justLow", "dist", "thaiDist")
WIDE, HIGH = 210, 180
PLACES = [(x, y) for y in (15, 210) for x in (20, 255, 490)]


class Aligned(Deck):
    def texts(self, name, paragraphs, rtl=None, wide=WIDE, algns=ALGNS, other=True, **more):
        """The six boxes of one text; `rtl` is the direction all but the last state."""
        columns = [(a, rtl) for a in algns] + ([("just", 0 if rtl else 1)] if other else [])
        self.add(name, [self.box(name, (x, y, wide, HIGH), algn, paragraphs, rtl=way, **more) for (x, y), (algn, way) in zip(PLACES, columns)])


LATIN = "The quick brown fox jumps over the lazy dog, and then it sleeps in the warm sun until the evening comes."
KOREAN = "모든 국민은 법 앞에 평등하다. 누구든지 성별이나 종교 또는 사회적 신분에 의하여 차별을 받지 아니한다."
HANGUL = "대한민국헌법전문유구한역사와전통에빛나는우리대한국민은삼일운동으로건립된대한민국임시정부의법통을계승한다"
JAPANESE = "吾輩は猫である。名前はまだ無い。どこで生れたか、とんと見当がつかぬ。何でも「薄暗い」じめじめした所で泣いていた事だけは記憶している。"
CHINESE = "人人生而自由，在尊严和权利上一律平等。他们赋有理性和良心，并应以兄弟关系的精神相对待。"
THAI = "มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ ต่างมีเหตุผลและมโนธรรม และควรปฏิบัติต่อกันด้วยเจตนารมณ์แห่งภราดรภาพ"
ARABIC = "يولد جميع الناس أحرارا متساوين في الكرامة والحقوق وقد وهبوا عقلا وضميرا وعليهم أن يعامل بعضهم بعضا بروح الإخاء"
HEBREW = "כל בני האדם נולדו בני חורין ושווים בערכם ובזכויותיהם. כולם חוננו בתבונה ובמצפון, לפיכך חובה עליהם לנהוג איש ברעהו"
HINDI = "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता और समानता प्राप्त है। उन्हें बुद्धि और अन्तरात्मा की देन प्राप्त है"
SHORT = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen"


def fill(deck):
    deck.texts("latin", [paragraph(LATIN)])
    deck.texts("korean", [paragraph(korean(KOREAN))])
    deck.texts("hangul without spaces", [paragraph(korean(HANGUL))])
    deck.texts("korean and latin", [paragraph(run("PowerPoint 2024에서 justify를 쓰면 한글과 English 단어가 함께 놓인 줄의 남는 폭을 어떻게 나누는지 (예: A와 B) 본다.",
                                                  ea="Malgun Gothic", lang="ko-KR"))])
    deck.texts("japanese", [paragraph(japanese(JAPANESE))])
    deck.texts("japanese, no hanging punctuation", [paragraph(japanese(JAPANESE), hangingPunct=0)])
    deck.texts("chinese", [paragraph(chinese(CHINESE))])
    deck.texts("ideographs and latin", [paragraph(run("日本語ABC漢字123かなDEF カタカナ (4) と「引用」、そしてabc漢字と 数字45を並べた長い文で、境目を見る。",
                                                      ea="Yu Gothic", lang="ja-JP"))])
    deck.texts("thai", [paragraph(thai(THAI))])
    deck.texts("thai and latin", [paragraph(thai("ทุกคนมีสิทธิ PowerPoint 2024 และ justify ในข้อความ ABC เดียวกัน ตัวอย่าง 12345 ของการจัดแนว text ไทย"))])
    deck.texts("arabic", [paragraph(run(ARABIC, lang="ar-SA"))], rtl=1)
    deck.texts("hebrew and latin", [paragraph(run(HEBREW + " PowerPoint 2024 test one two", lang="he-IL"))], rtl=1)
    deck.texts("hindi", [paragraph(run(HINDI, face="Kohinoor Devanagari", lang="hi-IN"))])
    deck.texts("several spaces", [paragraph("one two  three   four    five six  seven eight   nine ten     eleven twelve  thirteen fourteen fifteen")])
    deck.texts("tabs", [paragraph("one two\tthree four five six seven eight nine ten eleven\ttwelve\tthirteen fourteen fifteen sixteen\tseventeen eighteen")])
    deck.texts("tab stops", [paragraph("one two\tthree four five six seven eight nine\tten eleven twelve thirteen fourteen fifteen",
                                       tabs=((70 * E, "l"), (150 * E, "r")))])
    deck.texts("breaks", [paragraph("one two three\nfour\nfive six\nseven eight nine ten eleven twelve thirteen\nlast words\n")])
    deck.texts("breaks and one letter", [paragraph("a\nb c\n\nd e f"), paragraph(korean("가\n나 다\n라마바"))])
    deck.texts("no-break spaces", [paragraph("one two\u00a0three four five\u00a0six seven eight nine\u00a0ten eleven twelve\u00a0thirteen fourteen fifteen")])
    deck.texts("other spaces", [paragraph("one\u2003two\u2009three\u3000four\u2002five six\u200bseven\u2003eight nine\u3000ten eleven twelve\u2009thirteen fourteen")])
    deck.texts("sizes and faces", [paragraph(run("one two "), run("three four ", size=24, face="Times New Roman"), run("five six ", size=9),
                                             korean("일곱 여덟 ", size=18), run("nine ten eleven ", size=24), run("twelve thirteen fourteen", size=11))])
    deck.texts("runs inside words", [paragraph(run("on"), run("e tw", b=1), run("o thr", size=20), run("ee four fi"), run("ve", i=1), run(" "),
                                               run("six"), run(" seven", size=20), run(" eight nine ten eleven twelve"))])
    deck.texts("one word a line", [paragraph("internationalization characteristically incomprehensibilities")])
    deck.texts("words longer than the line", [paragraph("Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft and more")])
    deck.texts("spaces at the ends", [paragraph("one two three four five six      seven eight nine ten eleven     twelve thirteen   ", lvl=0),
                                      paragraph("   one two three four five six seven eight nine ten")])
    deck.texts("spacing and kerning", [paragraph(run("one two three four five ", spc=300), run("AVA To Ty six seven ", kern=0), run("eight nine ten eleven", spc=-50))])
    deck.texts("marks", [paragraph(run("one "), run("two three four", u="sng"), run(" five "), run("six seven eight", highlight="FFFF00"),
                                   run(" 10"), run("5", baseline=30000), run(" nine ten "), run("eleven twelve", strike="sngStrike"), run(" page "),
                                   run("28", field="slidenum"), run(" thirteen"))])
    deck.texts("hyphens and signs", [paragraph("a well-known self-contained state-of-the-art thing \u2013 dash \u2014 em/slash.and.dots, 12.5% of $1,000 (ten) x")])
    deck.texts("single letters", [paragraph("A"), paragraph(korean("가")), paragraph("AB"), paragraph(korean("가나")), paragraph("A B"), paragraph("a b c"),
                                  paragraph("(A)"), paragraph("")])
    indent = {"marL": 27 * E, "indent": -18 * E, "bullet": "•"}
    deck.texts("bullets", [paragraph(SHORT[:58], **indent), paragraph(SHORT[:47], marL=45 * E, marR=20 * E, indent=-18 * E, bullet="•", lvl=1)])
    deck.texts("indents", [paragraph(SHORT[:58], marL=10 * E, indent=30 * E, marR=15 * E), paragraph(SHORT[:47], marL=30 * E, indent=-30 * E)])
    deck.texts("insets", [paragraph(SHORT)], insets=(20, 5, 10, 5))
    deck.texts("columns", [paragraph(SHORT)], body='wrap="square" numCol="2" spcCol="254000"')
    deck.texts("shrunk", [paragraph(run(SHORT, size=20))], inside='<a:normAutofit fontScale="62500" lnSpcReduction="20000"/>')
    deck.texts("turned", [paragraph(SHORT)], turn=90, wide=180)
    deck.texts("vert", [paragraph(SHORT)], body='wrap="square" vert="vert"')
    deck.texts("vert270", [paragraph(SHORT)], body='wrap="square" vert="vert270"')
    deck.texts("eaVert", [paragraph(korean("세로로 쓴 글도 줄의 남는 폭을 나누어 놓는지 ABC 단어와 12 숫자를 함께 본다."))], body='wrap="square" vert="eaVert"')
    deck.texts("eaVert ideographs", [paragraph(japanese("吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。"))], body='wrap="square" vert="eaVert"')
    deck.texts("stacked", [paragraph("one two three four five six")], body='wrap="square" vert="wordArtVert"')
    deck.texts("not wrapped", [paragraph("one two three\nfour five\nsix"), paragraph(korean("일곱 여덟"))], body='wrap="none"')
    deck.texts("centred block", [paragraph("one two three four\nfive six\nseven eight nine"), paragraph(SHORT[:40])], body='wrap="square" anchorCtr="1"')
    for warp in ("textPlain", "textArchUp", "textWave1"):
        deck.texts(warp, [paragraph(run("one two three four", size=20)), paragraph(run("five six", size=20))],
                   inside=f'<a:prstTxWarp prst="{warp}"><a:avLst/></a:prstTxWarp><a:noAutofit/>')
    deck.texts("latin lines among korean", [paragraph(run("one two three four five six seven eight "), korean("모든 국민은 법 앞에 평등하다 "),
                                                      run("nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen"))])
    deck.texts("latin under korean", [paragraph(run(SHORT, ea="Malgun Gothic", lang="ko-KR"))])
    deck.texts("korean under english", [paragraph(run(KOREAN, face="Malgun Gothic", lang="en-US"))])
    deck.texts("one hangul letter", [paragraph(run("one two three four "), korean("가"), run(" five six seven eight nine ten eleven twelve thirteen fourteen"))])
    deck.texts("signs", [paragraph(run("one two \u203b three four \u2192 five \u2460 six \u201cseven\u201d eight \u00b7 nine\u2026 ten eleven twelve",
                                       ea="Malgun Gothic", lang="ko-KR"))])
    deck.texts("words of a form", [paragraph(korean("성명")), paragraph(korean("생년월일")), paragraph(korean("성 명")), paragraph("Name"),
                                   paragraph("Date of birth"), paragraph("12345"), paragraph(run("가A", ea="Malgun Gothic", lang="ko-KR"))])
    deck.texts("an equation among words", [paragraph(run("one two three "), equation(), run(" four five six seven eight nine ten "), equation(), run(" eleven twelve")),
                                           paragraph(korean("이 식 "), equation(), korean(" 다음에 오는 글도 줄을 채우는지 본다"))])


def languages():
    """The same words under other languages and faces, each line but the last ended by a break."""
    words, hangul = "one two\nthree four\nfive six", "모든 국민은\n법 앞에\n평등하다"

    def latin(lang, face="Arial", ea=None, **more):
        return paragraph(run(words, face=face, ea=ea, lang=lang, **more))

    yield "latin words", [
        [latin("en-US"), latin("en-US", ea="Malgun Gothic"), latin("ko-KR", ea="Malgun Gothic"), latin("ko-KR"), latin("ja-JP", ea="Yu Gothic")],
        [latin("zh-CN", ea="Microsoft YaHei"), latin("en-US", face="Malgun Gothic"), latin("ko-KR", face="Malgun Gothic"), latin("th-TH"), latin("fr-FR")],
        [latin(None), latin("en-US", altLang="ko-KR"), latin("ko-KR", altLang="en-US"), paragraph(run(words), end="ko-KR"),
         paragraph(run(words, ea="Malgun Gothic", lang="ko-KR"), end="en-US")],
    ]
    yield "korean words", [
        [paragraph(korean(hangul)), paragraph(run(hangul, face="Malgun Gothic")), paragraph(run(hangul, face="Malgun Gothic", lang=None)),
         paragraph(run(hangul, face="Malgun Gothic", lang="ja-JP")), paragraph(run(hangul, ea="Malgun Gothic"))],
        [paragraph(japanese("吾輩は猫\n名前は無い\nどこ")), paragraph(run("吾輩は猫\n名前は無い\nどこ", face="Yu Gothic")), paragraph(chinese("人人生而\n自由，在\n尊严")),
         paragraph(run("人人生而\n自由，在\n尊严", face="Microsoft YaHei")), paragraph(run("2024 12 30\n1 2\n3", lang="ko-KR", ea="Malgun Gothic"))],
        [paragraph(run("2024 12 30\n1 2\n3")), paragraph(run("“one” … two\n· ① ※ →\nx", lang="ko-KR", ea="Malgun Gothic")), paragraph(run("“one” … two\n· ① ※ →\nx")),
         paragraph(run("(가) 나\n- 다 라 -\n마", lang="ko-KR", ea="Malgun Gothic")), paragraph(run("(가) 나\n- 다 라 -\n마", ea="Malgun Gothic"))],
    ]


def mixtures():
    """Fifteen paragraphs whose lines hold the runs of two languages or scripts."""
    def under_korean(text):
        return run(text, ea="Malgun Gothic", lang="ko-KR")

    hindi, arabic, hebrew = run("में जन्म ", face="Kohinoor Devanagari", lang="hi-IN"), run("الناس في ", lang="ar-SA"), run("בני חורין ", lang="he-IL")
    return [
        [paragraph("one two\n", korean("모든 국민은\n"), "three four\n", korean("법 앞에\n"), "end"),
         paragraph(korean("모든 국민은\n"), "one two\n", korean("법 앞에\n"), "three four\n", korean("끝")),
         paragraph("one two ", korean("모든\n"), "three ", korean("국민은 "), "four\n", korean("법 앞에 "), "five\n", "end"),
         paragraph("one two ", under_korean("three\n"), under_korean("four five "), "six\n", "end"),
         paragraph("inter", under_korean("natio\n"), under_korean("chara"), "cters\n", "end")],
        [paragraph("Power", korean("에서는\n"), "ABC", korean("가나"), "DEF\n", korean("끝")),
         paragraph(korean("모든"), " ", korean("국민은\n법"), " ", korean("앞에\n끝")),
         paragraph("one two", under_korean(" "), "three\n", "four", under_korean(" "), "five six\n", "end"),
         paragraph(thai("ทุกคน "), korean("모든 국민\n"), thai("มีสิทธิ"), korean("법앞\n끝")),
         paragraph(thai("ทุกคน "), "one two\n", thai("มีสิทธิ"), "ABC\n", "end")],
        [paragraph(hindi, korean("모든 국민\n끝")), paragraph(hindi, "one two\n", "end"), paragraph(arabic, "one two\n", "end"),
         paragraph(hebrew, "one two\n", "end"), paragraph(japanese("日本"), "ABC", japanese("語\n漢字 "), "one two\n", japanese("終"))],
    ]


def fill_cells(deck):
    korean_words = korean("모든 국민은 법 앞에 평등하다. 누구든지")
    broken = "one two three\nfour\nfive six seven eight nine ten"
    deck.table("words", [[[(algn, paragraph(SHORT)), (algn, paragraph(korean_words))] for algn in ALGNS]])
    deck.table("words of a form", [[[("dist", paragraph(text))] for text in (korean("성명"), korean("생년월일"), "Name", "Date of birth", korean("성 명"))],
                                   [[(algn, paragraph(broken))] for algn in ALGNS]])
    deck.table("ideographs and syllables", [[[(algn, paragraph(japanese("吾輩猫名前未無何処生見当。一向附湿地泣事記憶")))] for algn in ALGNS],
                                            [[(algn, paragraph(korean("가나다라마바사아자차카타파하")))] for algn in ALGNS]])
    deck.table("other scripts", [[[(algn, paragraph(thai(THAI[:60])))] for algn in ALGNS],
                                 [[(algn, paragraph(run(HINDI[:60], face="Kohinoor Devanagari", lang="hi-IN")))] for algn in ALGNS]])
    deck.table("scripts read from the right", [[[(algn, paragraph(run(ARABIC[:70], lang="ar-SA"), rtl=1))] for algn in ALGNS],
                                               [[(algn, paragraph(run(HEBREW[:70], lang="he-IL"), rtl=1))] for algn in ALGNS]])
    for name, rows in languages():
        deck.table(name, [[[("just", p)] for p in row] for row in rows])
    for algn in ALGNS:
        deck.table(f"mixtures, {algn}", [[[(algn, p)] for p in row] for row in mixtures()])


# Arabic, Persian and Urdu words that tell between which two letters a word is drawn out: words whose letters all join
# alike, then words that end in or hold alef, reh, waw, ain, heh, teh marbuta, dal and the seen class, words with several
# of them, words of a joined pair, words with a tatweel of their own, words that hold one of the letters which join only
# to the one before them ahead of an end of another kind, and words that hold a dal or a thal so ahead of a last beh or
# teh.
WORDS = [
    "منهم بينهم علم نحن تحت لحم حجم ملح فتح بنت",
    "يتكلم يتعلم مجتمعين يعلمهم تعليمهم معلمين ملتهب يكتبن مكتب منتخب",
    "عنب ثمن يمن حين لبن بيت كتب تجمعت تنتج يحتج",
    "من عن هم بم في هي لي به له هو",
    "كبير خير غير نظير تغيير منبر قمر بحر عمر خبز",
    "بني مبني حتى على إلى يمشي علي نبي منفي يحكى",
    "عفو يدعو نحو حلو نوع جمع مع بيع قطع يتبع",
    "حق فوق طريق كيف ألف مختلف موقف عميق حقوق هتف",
    "ما هنا عاما كتاب قال علماء بها عليها كلاهما لما",
    "جميل ملك لك خط حفظ طفل مثل فعل شبك بل",
    "بلد كتابه مدينة محمد جديد لغة عهد منذ عليه وعليهم",
    "سلام مسجد شمس نفس مستشفى صباح رئيس قصص يسأل خاص",
    "مشكلة مكتبة المدرسة الكتاب المستقبل الجامعة الطلاب الحياة العربية التعليم",
    "بعضهم يعامل الإخاء بروح المهندسين استقلالهم المسلمين يستعملونها مصطلحات تفصيلية",
    "محـمد سـلام بيـنهم كتـاب جمـيل تعلـيم عـلم الـمدرسة بـلـد مـن",
    "بزرگ خوبی سنگ رنگ پنجم چیست کتابچه یک گفتم میکنم",
    "يتقدم يهتم ينتقم يفهم مهتم منتظم معظم يختم تكلمتم فهمتم",
    "تلميح تنقيح تلقيح منح نفخ يفتح بهيج نهج خليج تحتج",
    "عامر حاكم كتابي جانب قانون مانع عالمين حالهم خلافي",
    "كلامي اختلافهم مقالي تأمر مداخل عندما يدخل مذكر حديثي",
    "تركتم عرفت عربي قريب مرحبين يرحم كرهتم حرمين عزمهم",
    "يترفع خبيرهم تبريك يومين قومي توفيت نوعهم كوني منور",
    "مبنی علی کمک نیک جنگ مثلث بليغ مؤلف مئتين",
    "خذلت بذلت عدلت بدلت مدبب حدبت قدمت خدمت تهذبت",
]


def fill_words(deck):
    """A word a line, nine in a cell, flush left and in the cell beside it `justLow`; then equations with letters right
    beside them."""
    words = " ".join(WORDS).split()

    def lines(some):
        return paragraph(run("".join(f"{word}\n" for word in some) + "و", size=12, lang="ar-SA"), rtl=1)

    cells = [[(algn, lines(words[i : i + 9]))] for i in range(0, len(words), 9) for algn in ("l", "justLow")]
    for i in range(0, len(cells), 8):
        deck.table("arabic words", [cells[i : i + 4], cells[i + 4 : i + 8]])
    beside = [
        paragraph(korean("이식"), equation(), korean("다음글\n끝")),
        paragraph(korean("식"), equation(), korean("둘 셋\n끝")),
        paragraph("ab", equation(), "cd ef\nend"),
        paragraph(equation(), "gh ij\nend"),
        paragraph("kl mn", equation(), "\nend"),
    ]
    deck.table("equations beside letters", [[[(algn, p) for p in beside] for algn in ALGNS]])


def main():
    decks = {}
    for name, filled in (("justified-text", fill), ("justified-cells", fill_cells), ("justified-words", fill_words)):
        decks[name] = Aligned()
        filled(decks[name])
    write_decks(sys.argv[1], decks)


if __name__ == "__main__":
    main()
