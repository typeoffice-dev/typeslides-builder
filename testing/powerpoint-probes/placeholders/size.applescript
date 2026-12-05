-- Prints the font size PowerPoint gives the first shape of a slide.
-- Usage: osascript size.applescript <deck.pptx> <slide number>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set n to (item 2 of argv) as integer
	tell application "Microsoft PowerPoint"
		with timeout of 40 seconds
			open deckPath
			set p to active presentation
			set r to (font size of font of text range of text frame of shape 1 of slide n of p) as text
			close p saving no
		end timeout
	end tell
	return r
end run
