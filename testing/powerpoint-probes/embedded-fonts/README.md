# Embedded fonts probe

Settles what PowerPoint for Mac writes when it saves a deck with 「파일에 글꼴 포함」 on: which
faces and style slots it embeds, how it subsets them, the part format, the presentation's
attributes, what `p:font` states, and which faces it refuses. It also opens decks TypeSlides
exported with `typeslides export --embed-fonts` and has PowerPoint draw them as PDF.

```bash
python3 -I fonts.py <OFL source dir> <faces dir>     # the Crimson Text and Gowun Dodum faces and their variants
python3 -I licence_faces.py <app font set> <faces dir>  # the SG Licence and SG Japanese faces
./save_each.sh <work dir> <deck>...                  # a menu save per deck, one per lock hold
python3 -I make_decks.py <work dir>                  # the decks and cases.json
lockf /tmp/typeoffice-powerpoint.lock osascript save.applescript <work dir>/<deck>.pptx
lockf /tmp/typeoffice-powerpoint.lock osascript pdf.applescript <deck>.pptx <deck>.pdf
python3 -I read.py <work dir> [<deck>...]            # what each saved deck embeds; readings.json
```

A deck named `*-used` states `embedTrueTypeFonts` and `saveSubsetFonts` (「사용된 문자만 포함」),
one named `*-all` `embedTrueTypeFonts` alone (「모든 문자 포함」); PowerPoint's Save pane shows the
deck's own setting. Each slide holds text in one family, regular then bold. `save.applescript`
saves from the File menu of PowerPoint brought forward: a scripted save (`save`, `save as`)
embeds nothing (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `save-*`). `fonts.py` makes, from Crimson Text and Gowun
Dodum (SIL Open Font License 1.1, google/fonts), the faces `SG Embed <Kind>` whose OS/2 `fsType`
is each embedding licence, a CFF copy and a two-face collection; the `crimson-*`, `gowun-*`,
`fstype-*`, `cff-*` and `ttc-*` decks name them, and PowerPoint reads them only when they are
installed before it starts. The `sys-*` decks name faces macOS 26 installs.

## Results

PowerPoint 16.114 (build 16.114.26101123) for Mac, macOS 26.6.

- **Licence bits** (`licence-*-used`, 2026-11-16, PowerPoint started after the `SG Licence` faces,
  Carlito Regular under each fsType, were installed): 0x0000, 0x0001, 0x0004, 0x0006, 0x0008,
  0x000A, 0x000C and 0x0200 embed as subsets (flags 0x5), 0x0100 whole (flags 0x4); 0x0002,
  0x0010, 0x0020, 0x0040 and 0x0080 stop the save at 「글꼴 저장」 and embed nothing. A bit of 0x00FE
  makes a face restricted unless 0x0004 or 0x0008 is also set; bit 0, 0x0100 and 0x0200 do not.
- **Japanese subset** (`japanese-used`): `SG Japanese`, Noto Sans CJK JP cut to ASCII, kana and the 47
  kanji and numerals of `licence_faces.JAPANESE` and made a `glyf` face of the Japanese code page alone (PowerPoint wrote its `charset`
  -128), saved under 「사용된 문자만 포함」: the subset maps printable ASCII, the deck's テスト and
  昭和曜午後前上下日月火水木金土亍三四五六七八九十, and none of the other kanji the face holds
  (一 二 〇 零 百 千 万 年 時 分 秒 元 平 成 令 大 正 明 治 猫 犬 空 海 桜). The characters were read with
  `testing/mtx-check --chars`.
- **Slots**: PowerPoint embeds every style face the family has, whichever the text takes:
  `sys-verdana-used` (text in regular and bold) lists Verdana's regular, bold, italic and bold
  italic; SignPainter and Apple SD Gothic Neo list regular and bold, the faces those families have
  in the four slots. STIX Two Text, a variable regular face beside an italic file, lists one part
  for regular and bold and one for the two italic slots.
- **Part format**: each part is an Embedded OpenType container of version 0x00020002, its payload
  MicroType Express compressed, without the XOR flag: flags 0x5 (subset, compressed) under
  「사용된 문자만 포함」 and 0x4 under 「모든 문자 포함」. The header's character set is 0 and its
  italic byte 0xFF for an italic face. Parts are `ppt/fonts/font<N>.fntdata` under the default
  content type `application/x-fontdata`.
- **Subset**: the Verdana subset keeps all 950 glyph IDs of the face PowerPoint embeds, 92 of them
  with outlines, and maps 95 characters: the printable ASCII PowerPoint adds (92 characters with
  the space), the deck's characters, U+00A0, U+00AD and U+037E. A CFF face (Apple
  SD Gothic Neo, a CFF collection) is embedded whole under either setting: the `-used` and `-all`
  parts are byte for byte the same size.
- **p:font**: `panose` is the face's PANOSE (left out where it is every digit 0, STIX Two Text),
  `pitchFamily` the pitch and family class Windows derives from it (Verdana 34, Charter 18,
  SignPainter, Apple SD Gothic Neo and STIX Two Text 2), `charset` 0, or -127 (129, Hangul) for
  Apple SD Gothic Neo.
- **Refused faces**: Ayuthaya (fsType 2) and Songti SC (a collection whose first face states 2)
  are left out for their licence: PowerPoint reads a face as restricted when its fsType sets a bit
  of 0x00FE and neither 0x0008 nor 0x0004, so fsType 6 is preview and print. Futura (fsType 6)
  and Apple Chancery (0) are left out for their `morx` table, PT Sans (0) for a character map
  holding only a Unicode record and a Macintosh format 6 one, DIN Alternate (4) because its only
  face is bold and PowerPoint writes nothing for a regular slot that resolves to a bold or italic
  face. None of these prompts.
- **「글꼴 저장」 prompt**: PowerPoint stops the save at 「글꼴 저장」, naming the face with
  「글꼴을 사용할 수 없습니다」, for a face installed after it started, whatever its outlines: a
  TrueType face and a CFF face installed into `~/Library/Fonts` while it runs both raise it. Its
  font list is read once at start, so such a face is not found and nothing is written for it.
  Noto Sans CJK KR (CFF
  OpenType, 65,535 glyphs, 16.4 MB) raised it only for that reason: with PowerPoint started after
  it was installed, `sys-notokr-used` and `-all` embed it whole without a prompt, a 13.9 MB
  compressed part. Only a face with `loca` and `glyf` is subset, so a CFF face is embedded whole.
  The compressed container states its stream offsets in 24 bits (MicroType Express) and so holds
  no stream past 16 MiB; Noto's compressed face stays under it. Decks TypeSlides exported with an uncompressed Noto part of
  16.4 MB, and copies of a CFF face renamed and padded to 17.4 MB, open and save in PowerPoint
  without a prompt; a deck PowerPoint saves under 「모든 문자 포함」 keeps such a part as it is.
- **Licences, measured on the `SG Embed` faces** (Crimson Text renamed, installed before
  PowerPoint started): installable (0), editable (8), preview and print (4) and bitmap only
  (0x0208) embed as compressed subsets; restricted (2) is left out with no prompt; no subsetting
  (0x0108) embeds the whole face (flags 0x4) under 「사용된 문자만 포함」 too. The second face of a
  collection embeds alone, and a CFF OpenType face embeds whole under either setting.
- **Crimson Text and Gowun Dodum**: text in Crimson Text's regular only lists its four faces,
  as text in all four does. Gowun Dodum lists one face under `charset="-127"`; its subset is
  25 KB, the whole face 2 MB.
- **TypeSlides's parts**: decks TypeSlides exported with `--embed-fonts used` and `all`, text
  in Crimson Text regular and bold and Gowun Dodum renamed `SG Roundtrip Serif` and
  `SG Roundtrip Hangul` (installed nowhere), opened in a freshly started PowerPoint with no repair
  prompt and drew every run in the embedded faces in its PDF, the `used` deck again on a second
  open. An earlier session, which had Crimson Text installed after it started, drew the face in
  Calibri on a second open: a family installed under a running PowerPoint hides the embedded face
  of that name.
