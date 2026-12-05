-- Opens a deck, saves it as PDF beside it and closes it without saving.
-- Usage: lockf /tmp/typeoffice-powerpoint.lock osascript pdf.applescript <deck path> <pdf path>
on run argv
	set deckPath to item 1 of argv
	set pdfPath to item 2 of argv
	set deckName to do shell script "basename " & quoted form of deckPath
	tell application "Microsoft PowerPoint"
		open (POSIX file deckPath)
		delay 3
		set p to presentation deckName
		save p in (POSIX file pdfPath) as save as PDF
	end tell
	repeat 60 times
		delay 1
		try
			set a to do shell script "stat -f %z " & quoted form of pdfPath
			delay 1
			set b to do shell script "stat -f %z " & quoted form of pdfPath
			if a is b and a is not "0" then exit repeat
		end try
	end repeat
	tell application "Microsoft PowerPoint" to close presentation deckName saving no
	return "pdf " & deckName
end run
