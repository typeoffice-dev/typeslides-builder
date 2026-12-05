-- Arguments: the deck, the output deck, the job folder's name and "opened" or "edited". Opens the
-- deck; with "edited" sets the text of every slide's first shape to the text it holds, which is a
-- text change PowerPoint refits the shape after; saves the presentation as a deck and closes it by
-- name. The presentation used is the open one whose full name holds the job folder.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set outFile to POSIX file (item 2 of argv)
	set jobName to item 3 of argv
	set mode to item 4 of argv
	set outName to last item of pathParts(item 2 of argv)
	with timeout of 300 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			if mode is "edited" then
				repeat with i from 1 to count of slides of p
					set sh to shape 1 of slide i of p
					set t to content of text range of text frame of sh
					set content of text range of text frame of sh to t
				end repeat
			end if
			save p in outFile as save as Open XML presentation
			-- The saved presentation now goes by the output's name; it is closed by that name.
			set q to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName and (item i of names as text) is outName then set q to presentation (item i of names as text)
			end repeat
			if q is missing value then error "the saved presentation is not open under its new name" number 1002
			close q saving no
			return "saved"
		end tell
	end timeout
end run

on pathParts(t)
	set saved to AppleScript's text item delimiters
	set AppleScript's text item delimiters to "/"
	set parts to text items of t
	set AppleScript's text item delimiters to saved
	return parts
end pathParts
