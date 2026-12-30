# Line breaks probe

Settles after which signs and spaces PowerPoint breaks a line, and how it breaks a word that is longer than its line.

```bash
python3 -I make_deck.py <out-dir>       # the decks below and cases.json
# PowerPoint saves each deck as <pdf-dir>/<deck>.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
```

| Deck | Holds |
| --- | --- |
| `break-marks` | 15 slides. `nn nnn`, one of 130 signs, spaces and letters, `nnn`, with letters and digits on either side of it, in English, in a column that ends 10 pt past the sign, in one that ends before it and in one that holds everything |
| `break-languages` | 25 slides. The first of those columns for runs in Korean, Japanese, Chinese and German and for runs that state no language |
| `broken-words` | 9 slides. 54 words with hyphens beside letters of six scripts, digits, brackets, quotes, stops and signs, dates and numbers, and words of two runs, in English, Korean and Japanese, in columns that end before each hyphen, after it and one letter on |
| `long-word-marks` | 16 slides. A word longer than its line with one of 23 signs as the letter that passes the end of the line and as the last one that does not, in English, Korean, Japanese and Chinese; long words after spaces, tabs and breaks, and among East Asian letters and brackets |
| `words-without-spaces` | 10 slides. Thai, Lao, Khmer and Burmese in columns of many widths |
| `line-foots` | 12 slides. What stands past the end of a line: a hyphen before an East Asian sign, a sign or a space that hangs before a break, a tab or another sign, a soft hyphen before a break, at the end of a paragraph and in a column too narrow for its hyphen, more spaces than a line holds |
| `line-tails` | 8 slides. One and two of 20 spaces, a tab among them, behind a word at the end of its paragraph, before a break and where the line wraps, in lines that stand at the right and in the middle of 100 pt, in Arial and in Yu Gothic |

`readings.json` holds each box as it is stated with the baseline, the letters and the places of each of its lines.
`crates/typeslides-text/tests/letters_probe` lays each of them out again.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. Arial at 14 pt, East Asian letters in Yu Gothic. `|` is the end of
a line.

### Signs

- A line may break after a hyphen-minus (U+002D), an en dash (U+2013), an em dash (U+2014) and a soft hyphen (U+00AD), in
  every language alike and whatever stands on either side: letters of any script, digits, brackets, stops, quotes, another
  hyphen, the end of a run. `(nnn-|nnn)`, `nnn-|(nnn)`, `nnn-|.nnn`, `$55-|$66`, `2026-|12-30`, `nnn-|-nnn`, `nnn--|nnn`.
  The marks that may not open a line open one after a hyphen: `nnn-|」日日`, `nnn-|ー日日`, in English `nnn-|。日日`; one that
  hangs in the language of its run hangs past it, `nnn-。|日日` in Japanese and Chinese.
- It breaks after no other sign among Latin letters: none of ASCII's, `/` among them, and not U+2010, U+2011, U+2012, U+2015,
  U+058A, U+05BE, U+2212, U+2E3A, U+2E3B, U+FE58 or U+FE63.
- It breaks before a hyphen only where an ideograph stands before it, or a Hangul letter in a run whose words are not kept
  whole: English and Japanese `가가가|-가가가`, `日日日|-nnn`; Korean `nn|가가가-|가가가`.
- A soft hyphen is not drawn and takes no width inside a line. Where a line breaks at one a hyphen is drawn, and the line may
  break there only where it fits: `nn nnn<U+00AD>nnn` is `nn nnn-|nnn` in 57 pt and `nn|nnn-|nnn` in 44. None is drawn at the
  end of a paragraph, before a break or a space, or where a column too narrow for it breaks the word by its width.

### Spaces

- A space, an en space (U+2002), an em space (U+2003) and an ideographic space (U+3000) may stand past the end of a line,
  and the line breaks after them.
- No line breaks at U+00A0, U+1680, U+2000, U+2001, U+2004 to U+200D, U+202F, U+205F or U+2060, nor after a space that a
  no-break space follows.
- Spaces that open a paragraph and pass the end of its first line leave that line empty.
- Those four spaces take no room at the end of a line, one or two of them, at the end of a paragraph, before a break and where
  a line wraps alike: aligned to the right `nn` starts at 84.5 pt in 100. Every other space takes its width there, twice for
  two: a no-break space 3.88 pt (80.62 and 76.75), U+2001 14 pt (70.5 and 56.5), U+2009 2.75 pt (81.75). Centred, the word
  stands half of that to the left. A tab takes the room to its stop.

### What stands past the end of a line

- A mark hangs, and a space, where the line may break after it. `日日日日日。」日日` in Japanese, whose `」` neither hangs nor opens a
  line, is `日日日日|日。」日日`: the line ends at the last place before them where it may.
- A break right after a mark or spaces that hang ends the same line, and a tab after them opens the next one.

### Words longer than the line

- Such a word starts a line of its own and is broken at the letter where its width, kerning and tracking included, passes
  the width of the line. What follows it stands after its last piece. Spaces that open a paragraph stay on its first line,
  and the word begins on the second.
- Inside it neither the marks that may not end or open a line count nor those that hang: in English and Korean for every
  sign, in Japanese and Chinese for Latin signs, `…` and `·`.
- In a Japanese or Chinese run the East Asian signs are no part of the word: an opening bracket goes to the next line with
  what follows it, and a closing sign hangs or opens the next line as it does elsewhere.
- Among East Asian letters the word is broken the same way from a line of its own: `日日|Donaudampfsc|hifffahrtselektriz|ität日日`,
  `日日|「Donaudampf|schifffahrtselekt|rizität」日日`. Words of Korean kept whole start with it:
  `日日Donaudam|pfschifffahrtsele|ktrizität日日`.
- A row of signs none of which may open a line is broken like a word, the last letter before it with them:
  `日|日」」」」」」|」」」」日日`.

### Words without spaces

Thai is broken between the words of a dictionary, also between the parts of a compound (`เสมอ|ภาค`, `มโน|ธรรม`,
`ภราดร|ภาพ`).
