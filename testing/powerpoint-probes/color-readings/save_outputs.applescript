-- Opens a deck, saves it as PDF and as a PPTX copy, and closes the copy. The deck is found
-- by its name, never as the active presentation; a presentation of that name already open
-- is an error and is left alone.
-- Usage: osascript save_outputs.applescript <deck.pptx> <out.pdf> <copy.pptx> <deck file name> <copy file name>
on run argv
	set inPath to POSIX file (item 1 of argv)
	set pdfPath to POSIX file (item 2 of argv)
	set copyPath to POSIX file (item 3 of argv)
	set deckName to item 4 of argv
	set copyName to item 5 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			if exists presentation deckName then error "a presentation named " & deckName & " is already open"
			if exists presentation copyName then error "a presentation named " & copyName & " is already open"
			open inPath
			set thePres to presentation deckName
			save thePres in pdfPath as save as PDF
			save (presentation deckName) in copyPath as save as Open XML presentation
			close (presentation copyName) saving no
		end timeout
	end tell
	return "saved " & deckName
end run
