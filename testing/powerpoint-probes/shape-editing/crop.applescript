-- Opens the crop deck, prints the crop PowerPoint reports for slides 1 and 2 (points, one line
-- each: slide, left, top, right, bottom), sets slide 3's crop left to 20 pt and slide 4's to
-- -20 pt, saves a copy at the second path and closes the deck.
-- Usage: osascript crop.applescript <deck.pptx> <copy.pptx> <deck file name> <copy file name>
on run argv
	set inPath to POSIX file (item 1 of argv)
	set savePath to POSIX file (item 2 of argv)
	set expectedName to item 3 of argv
	set copyName to item 4 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open inPath
			set thePres to active presentation
			if name of thePres is not expectedName then error "active presentation is " & (name of thePres)
			repeat with i from 1 to 2
				set f to picture format of shape 1 of slide i of thePres
				set report to report & i & " " & (crop left of f) & " " & (crop top of f) & " " & (crop right of f) & " " & (crop bottom of f) & linefeed
			end repeat
			set crop left of picture format of shape 1 of slide 3 of thePres to 20
			set crop left of picture format of shape 1 of slide 4 of thePres to -20
			repeat with i from 3 to 4
				set f to picture format of shape 1 of slide i of thePres
				set s to shape 1 of slide i of thePres
				set report to report & i & " " & (crop left of f) & " " & (crop top of f) & " " & (crop right of f) & " " & (crop bottom of f) & " frame " & (left position of s) & " " & (top of s) & " " & (width of s) & " " & (height of s) & linefeed
			end repeat
			save thePres in savePath as save as Open XML presentation
			if name of active presentation is copyName then close active presentation saving no
		end timeout
	end tell
	return report
end run
