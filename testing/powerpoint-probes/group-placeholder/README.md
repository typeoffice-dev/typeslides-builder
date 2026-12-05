# Placeholders inside a group

Measures what PowerPoint does with a file whose group (`p:grpSp`) holds a placeholder, a table or
a chart. The readings are in `results.json`.

## Running

```bash
D=~/Library/Containers/com.microsoft.Powerpoint/Data/sg2-group-probe
mkdir -p "$D"
python3 make_cases.py "$D"     # needs python-pptx and lxml
for c in A_control B1_title_ph_inherit_in_group B2_title_ph_xfrm_in_group \
         C_body_ph_inherit_in_group D_table_in_group E_chart_in_group; do
  ./run_case.sh "$D" "$c"
done
for c in A_control B1_title_ph_inherit_in_group C_body_ph_inherit_in_group; do
  lockf -k /tmp/typeoffice-powerpoint.lock osascript export_pdf.applescript "$D/$c.pptx" "$D/$c.pdf" "$c.pptx"
  pdftotext -bbox "$D/$c.pdf" -
done
```

`run_case.sh` takes the PowerPoint lock for its case and closes the case's decks on every way out
(`../lib/powerpoint.sh`).

The decks live in PowerPoint for Mac's container folder, where PowerPoint opens and saves files
without a file-access prompt. The scripts save and close only a presentation whose name is the
deck's, so a document the user has open is not touched.

## Decks

| Deck | Content |
| --- | --- |
| `A_control` | The title and body placeholders of the "Title and Content" layout |
| `B1_title_ph_inherit_in_group` | A title placeholder that inherits its position, grouped with a rectangle |
| `B2_title_ph_xfrm_in_group` | A title placeholder with its own `a:xfrm`, grouped |
| `C_body_ph_inherit_in_group` | A body placeholder (`idx="1"`) that inherits its position, grouped |
| `D_table_in_group` | A table in a group |
| `E_chart_in_group` | A chart in a group |

Every group's child coordinate system equals its frame (`a:chOff` = `a:off`, `a:chExt` = `a:ext`).

## How each reading is taken

- **Repair**: a repair dialog keeps AppleScript's `open` from returning, so `run_case.sh` reads a deck
  opened and saved within 60 seconds as opened without repair. The structure comparison below
  confirms it a second time.
- **Structure kept**: the group's children and `p:ph` in PowerPoint's re-save (`out_*.pptx`) are
  compared with the original.
- **Inheritance**: word positions and sizes in PowerPoint's PDF export (`pdftotext -bbox`) are
  compared with the control.

## Results

Measured with Microsoft PowerPoint for Mac 16.113.4.

- Every deck opened without repair, and PowerPoint's re-save kept the placeholders, the table and
  the chart inside their groups. PowerPoint added no `a:xfrm` to a placeholder that inherited its
  position.
- The PDF word positions and sizes of `B1` and `C` equal the control's: a grouped placeholder
  inherits its position, font size and bullet from the slide layout.
- PowerPoint's UI disables the Group button when the selection holds a placeholder, a table, a
  worksheet or a GIF picture (Microsoft support article "Group or ungroup shapes, pictures, or other
  objects"). Such a group cannot be made in the UI, but PowerPoint opens and keeps one found in a
  file.
- Which coordinate system an inherited position is read in when a group's child coordinate system
  differs from its frame is outside this probe.
