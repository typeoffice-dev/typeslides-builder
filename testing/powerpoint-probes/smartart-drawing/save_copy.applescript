-- Opens a deck in PowerPoint, saves it as a PPTX at the second path, and closes it.
-- Usage: osascript save_copy.applescript <deck.pptx> <copy.pptx> <deck file name> <copy file name>
on run argv
	set inPath to POSIX file (item 1 of argv)
	set savePath to POSIX file (item 2 of argv)
	set expectedName to item 3 of argv
	set copyName to item 4 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open inPath
			set thePres to active presentation
			if name of thePres is not expectedName then error "active presentation is " & (name of thePres)
			save thePres in savePath as save as Open XML presentation
			if name of active presentation is copyName then close active presentation saving no
		end timeout
	end tell
	return "saved " & copyName
end run
