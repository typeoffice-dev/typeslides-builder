# List style default probe

Settles whether PowerPoint for macOS reads a list style's `a:defPPr` for a field the
paragraph's level (`a:lvlNpPr`) leaves out, at any stage of the text inheritance chain.

```bash
./run.sh <out-dir>
```

`run.sh` takes the PowerPoint lock itself and closes each deck on every way out
(`../lib/powerpoint.sh`).

`make_cases.py` writes two decks. In the first, text boxes and title placeholders carry
a shape list style whose `a:defPPr` states right alignment and 40 pt; the style the text
ends in (the presentation's `p:defaultTextStyle` for a box, the master's title style for a
title) states its own level 1 values. In the second, three list styles state a default pair
in `a:defPPr` and nothing for either field in `a:lvl1pPr`: the presentation's
`p:defaultTextStyle` right and 40 pt, the master's title style justified and 30 pt, and the
master's other style centred and 20 pt, which neither shape of the deck takes
(`../text-styles`). `read_paragraphs.applescript` reads the first paragraph's alignment, size
and boldness of every shape; a shape's name is its case.

Results, PowerPoint 16.113.4 for Mac:

```
case                               alignment  size  bold
C0_level_states_it                 right      40    false
C1_no_list_style                   left       18    false
D1_level_without_the_field         left       18    true
D2_default_alone                   left       18    false
D3_default_at_level_two            left       18    false
D4_level_two_without_the_field     left       18    true
P0_title_without_list_style        center     44    false
P1_title_default_alone             center     44    false
P2_title_level_without_the_field   center     44    true
E1_presentation_default            left       18    false
M1_master_title_default            left       18    false
```

`a:defPPr` answers nothing at any stage measured:

- a shape's own list style (`D1` to `D4`): the next stage's level wins over the shape's
  default, at level 1 and level 2, whether the shape's level is missing or leaves the
  field out, and the shape's own level fields still apply (`D1`, `D4` are bold);
- a placeholder's own list style (`P1`, `P2`): the master title style's centre and 44 pt
  win over it;
- the presentation's default text style (`E1`, a text box): with no level stating either
  field its default does not apply, and the text is left-aligned at 18 pt;
- the master's title style (`M1`, a title): the same.
