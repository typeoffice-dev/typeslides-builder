-- Arguments: an open deck's name, a slide number, "bw" or "colour" and "slide" or "notes". Shows that
-- slide, or its notes page, whole in the deck's document window, in grayscale or in colour, for
-- `screencapture -l`; the caller opens and closes the deck.
on run argv
	set deckName to item 1 of argv
	set slideNumber to (item 2 of argv) as integer
	set mode to item 3 of argv
	set shown to item 4 of argv
	with timeout of 120 seconds
		tell application "Microsoft PowerPoint"
			set p to presentation deckName
			set w to document window 1 of p
			if shown is "notes" then
				set view type of w to page view
			else
				set view type of w to normal view
			end if
			set black and white of w to (mode is "bw")
			go to slide (view of w) number slideNumber
			try
				set zoom to fit of view of w to true
			end try
			return ((view type of w) as text) & " " & ((black and white of w) as text)
		end tell
	end timeout
end run
