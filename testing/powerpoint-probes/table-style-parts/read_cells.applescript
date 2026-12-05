-- Prints the fill colour PowerPoint gives each cell of the first table on slide 1, row
-- by row, as hex.
-- Usage: osascript read_cells.applescript <deck.pptx> <deck file name>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 40 seconds
			open deckPath
			set p to active presentation
			if name of p is not expectedName then error "active presentation is " & (name of p)
			set t to table object of shape 1 of slide 1 of p
			repeat with r from 1 to 4
				repeat with c from 1 to 4
					set theCell to get cell from t row r column c
					set rgbList to fore color of fill format of shape of theCell
					set report to report & my hex(rgbList) & " "
				end repeat
				set report to report & linefeed
			end repeat
			close p saving no
		end timeout
	end tell
	return report
end run

on hex(rgbList)
	set digits to "0123456789ABCDEF"
	set out to ""
	repeat with v in rgbList
		set n to v as integer
		set out to out & (character ((n div 16) + 1) of digits) & (character ((n mod 16) + 1) of digits)
	end repeat
	return out
end hex
