-- Prints, for every shape on every slide, its name and box, then one row per line and one
-- per character of its text range: `L` or `C`, the range's offset and length, its left and
-- top bounds and its bounds width and height (points on the slide), and for a character its
-- code point. Fields are tab separated.
-- The deck is found among the open presentations by its name, never taken as the active
-- presentation, and closed by that name without saving.
-- Usage: osascript read_places.applescript <deck.pptx> <deck file name>
on placeRow(kind, r)
	tell application "Microsoft PowerPoint"
		return kind & tab & (offset of r) & tab & (text length of r) & tab & (left bounds of r) & tab & (top bounds of r) & tab & (bounds width of r) & tab & (bounds height of r)
	end tell
end placeRow

on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open deckPath
			set thePres to missing value
			set names to name of every presentation
			repeat with i from 1 to count of names
				if (item i of names as text) is expectedName then set thePres to presentation expectedName
			end repeat
			if thePres is missing value then error "no open presentation is named " & expectedName
			repeat with s from 1 to (count of slides of thePres)
				set theSlide to slide s of thePres
				repeat with i from 1 to (count of shapes of theSlide)
					set theShape to shape i of theSlide
					set report to report & "S" & tab & (name of theShape) & tab & (left position of theShape) & tab & (top of theShape) & tab & (width of theShape) & tab & (height of theShape) & linefeed
					set tr to text range of text frame of theShape
					repeat with k from 1 to (count of lines of tr)
						set report to report & my placeRow("L", line k of tr) & linefeed
					end repeat
					repeat with k from 1 to (count of characters of tr)
						set c to character k of tr
						set report to report & my placeRow("C", c) & tab & (id of (content of c as text)) & linefeed
					end repeat
				end repeat
			end repeat
			if name of thePres is not expectedName then error "the presentation read is no longer " & expectedName
			close thePres saving no
		end timeout
	end tell
	return report
end run
