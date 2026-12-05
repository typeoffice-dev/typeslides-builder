-- Opens a deck in PowerPoint, reports its slide count and the kind of every shape on
-- each slide, and closes it without saving.
--
-- The deck is found among the open presentations by its name rather than taken as the
-- active presentation: when a person has another presentation open, that one can stay
-- in front, and it is never read or closed here.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 40 seconds
			open inPath
			set thePres to missing value
			set names to name of every presentation
			repeat with i from 1 to count of names
				if (item i of names as text) is expectedName then set thePres to presentation expectedName
			end repeat
			if thePres is missing value then error "no open presentation is named " & expectedName
			set slideCount to count of slides of thePres
			repeat with i from 1 to slideCount
				set kinds to shape type of every shape of slide i of thePres
				set AppleScript's text item delimiters to ","
				set report to report & " " & i & ":[" & (kinds as string) & "]"
				set AppleScript's text item delimiters to ""
			end repeat
			if name of thePres is not expectedName then error "the presentation read is no longer " & expectedName
			close thePres saving no
		end timeout
	end tell
	return "slides=" & slideCount & report
end run
