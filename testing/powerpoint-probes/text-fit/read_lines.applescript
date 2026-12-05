-- Prints, for every shape on every slide, its name, the number of lines PowerPoint
-- breaks its text into, and the width of its first line in points.
-- Usage: osascript read_lines.applescript <deck.pptx> <deck file name>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open deckPath
			set p to active presentation
			if name of p is not expectedName then error "active presentation is " & (name of p)
			set slideCount to count of slides of p
			repeat with s from 1 to slideCount
				set theSlide to slide s of p
				repeat with i from 1 to (count of shapes of theSlide)
					set theShape to shape i of theSlide
					set tr to text range of text frame of theShape
					set lineCount to count of lines of tr
					set firstWidth to bounds width of (line 1 of tr)
					set report to report & s & tab & (name of theShape) & tab & lineCount & tab & firstWidth & linefeed
				end repeat
			end repeat
			close p saving no
		end timeout
	end tell
	return report
end run
