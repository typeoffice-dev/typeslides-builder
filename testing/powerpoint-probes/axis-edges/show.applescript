-- Arguments: the deck, the job folder's name, a slide number and a zoom in percent. Opens the
-- deck without activating PowerPoint, shows that slide at that zoom in its own document window
-- and leaves it open for `screencapture -l`; the caller closes it by name.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set jobName to item 2 of argv
	set slideNumber to (item 3 of argv) as integer
	set zoomPercent to (item 4 of argv) as integer
	with timeout of 120 seconds
		tell application "Microsoft PowerPoint"
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then
				open deckFile
				set fullNames to full name of every presentation
				set names to name of every presentation
				repeat with i from 1 to count of fullNames
					if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
				end repeat
			end if
			if p is missing value then error "the deck did not open" number 1001
			set w to document window 1 of p
			set zoom of view of w to zoomPercent
			go to slide (view of w) number slideNumber
			return (zoom of view of w as text)
		end tell
	end timeout
end run
