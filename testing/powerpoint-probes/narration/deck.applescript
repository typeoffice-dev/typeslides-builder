-- Opens a probe deck in PowerPoint and does one thing with it, then leaves it open for the caller
-- to close by name.
-- Usage: osascript deck.applescript <deck.pptx> <deck file name> <mode> <out path>
--   read-save  prints the deck's `show with narration` and saves a copy as PPTX at <out path>;
--   toggle-save  sets `show with narration` to the opposite of what PowerPoint read, prints both
--                values and saves a copy at <out path>;
--   movie  starts saving the deck as a movie at <out path> (PowerPoint 16.114 answers with
--          error -2763 and writes the file afterwards).
on run argv
	set inPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set mode to item 3 of argv
	set outPath to item 4 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 120 seconds
			open inPath
			set thePres to presentation expectedName
			set oldValue to show with narration of slide show settings of thePres
			if mode is "toggle-save" then
				set show with narration of slide show settings of thePres to (not oldValue)
				set report to "read " & oldValue & ", set " & (show with narration of slide show settings of thePres)
			else
				set report to "read " & oldValue
			end if
			if mode is "movie" then
				try
					save thePres in (POSIX file outPath) as save as movie
				on error msg number n
					if n is not -2763 then error msg number n
				end try
			else
				save thePres in (POSIX file outPath) as save as Open XML presentation
			end if
		end timeout
	end tell
	return report
end run
