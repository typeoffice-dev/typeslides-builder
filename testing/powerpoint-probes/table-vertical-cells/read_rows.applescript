-- Prints each slide's first table name and the height of its first row, in points.
-- Usage: osascript read_rows.applescript <deck.pptx> <deck file name>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 60 seconds
			open deckPath
			set p to active presentation
			if name of p is not expectedName then error "active presentation is " & (name of p)
			repeat with s from 1 to (count of slides of p)
				set theShape to shape 1 of slide s of p
				set t to table object of theShape
				set report to report & (name of theShape) & tab & (height of row 1 of t) & linefeed
			end repeat
			close p saving no
		end timeout
	end tell
	return report
end run
