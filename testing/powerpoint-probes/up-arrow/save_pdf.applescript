-- Opens a deck, saves it as PDF, waits until the PDF's size holds for two seconds (PowerPoint
-- writes it after the save command returns) and closes the deck. The deck is found by its
-- name, never as the active presentation; a presentation of that name already open is an
-- error and is left alone.
-- Usage: osascript save_pdf.applescript <deck.pptx> <out.pdf> <deck file name>
on run argv
	set inPath to POSIX file (item 1 of argv)
	set pdfPosix to item 2 of argv
	set pdfPath to POSIX file pdfPosix
	set deckName to item 3 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			if exists presentation deckName then error "a presentation named " & deckName & " is already open"
			open inPath
			save (presentation deckName) in pdfPath as save as PDF
		end timeout
	end tell
	set lastSize to "-1"
	set steady to 0
	repeat 60 times
		delay 1
		set nowSize to do shell script "stat -f %z " & quoted form of pdfPosix & " 2>/dev/null || echo 0"
		if nowSize is not "0" and nowSize is lastSize then
			set steady to steady + 1
			if steady is 2 then exit repeat
		else
			set steady to 0
		end if
		set lastSize to nowSize
	end repeat
	tell application "Microsoft PowerPoint"
		with timeout of 30 seconds
			close (presentation deckName) saving no
		end timeout
	end tell
	return "saved " & deckName
end run
