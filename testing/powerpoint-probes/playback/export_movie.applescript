-- Opens a deck in PowerPoint and starts saving it as a movie at the second path; with a width
-- and a height, sets the save-as-movie frame size first. With a fifth argument, also saves the
-- deck as a PDF there (the VRT's reference path) once the movie has been started.
-- Usage: osascript export_movie.applescript <deck.pptx> <movie path> <deck file name> [<width> <height> [<pdf path>]]
-- Prints the save-as-movie settings PowerPoint held before and after, then "started".
-- PowerPoint 16.114 answers `save ... as save as movie` with error -2763 (no result) and writes
-- the movie afterwards; the caller waits for the file and closes the deck by name. The deck file
-- name must be unique (testing/reference names each job's copy after its case and process).
on run argv
	set inPath to POSIX file (item 1 of argv)
	set moviePath to item 2 of argv
	set expectedName to item 3 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 300 seconds
			-- The presentation is addressed by its file name: one already open under that name
			-- (another export still running, say) would be taken for this deck.
			if (name of every presentation) contains expectedName then error "a presentation named " & expectedName & " is already open" number 1
			open inPath
			set thePres to presentation expectedName
			set report to "before: " & my settingsOf(thePres)
			if (count of argv) ≥ 5 then
				try
					set s to save as movie settings of thePres
					set movie frame width of s to ((item 4 of argv) as integer)
					set movie frame height of s to ((item 5 of argv) as integer)
				on error msg
					set report to report & linefeed & "size not set: " & msg
				end try
				set report to report & linefeed & "after: " & my settingsOf(thePres)
			end if
			if (count of argv) ≥ 6 then save thePres in (POSIX file (item 6 of argv)) as save as PDF
			try
				save thePres in (POSIX file moviePath) as save as movie
			on error msg number n
				if n is not -2763 then error msg number n
			end try
		end timeout
	end tell
	return report & linefeed & "started"
end run

on settingsOf(thePres)
	tell application "Microsoft PowerPoint"
		try
			set s to save as movie settings of thePres
			return "width " & (movie frame width of s) & ", height " & (movie frame height of s) & ", optimization " & (optimization of s as text) & ", loop " & (auto loop enabled of s) & ", narration " & (include narration and sounds of s)
		on error msg
			return "unreadable: " & msg
		end try
	end tell
end settingsOf
