-- Opens a deck, saves it as a PowerPoint 97-2003 presentation at the second path, and closes
-- both without saving.
-- Usage: osascript save_ppt.applescript <deck.pptx> <copy.ppt> <deck file name> <copy file name>
on run argv
	set inPath to POSIX file (item 1 of argv)
	set savePath to POSIX file (item 2 of argv)
	set expectedName to item 3 of argv
	set copyName to item 4 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open inPath
			set thePres to presentation expectedName
			save thePres in savePath as save as presentation
			if copyName is in (name of every presentation) then close presentation copyName saving no
			if expectedName is in (name of every presentation) then close presentation expectedName saving no
		end timeout
	end tell
	return "saved " & copyName
end run
