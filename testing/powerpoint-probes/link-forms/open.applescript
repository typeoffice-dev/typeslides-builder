-- Arguments: the deck and the job folder's name. Opens the deck, waits ten seconds, closes it
-- without saving and returns the name it opened under (a repaired deck opens under a name of its
-- own) and its slide count. A prompt PowerPoint raised meanwhile is still up for run.sh to read.
on run argv
	set deckPath to item 1 of argv
	set jobName to item 2 of argv
	with timeout of 300 seconds
		tell application "Microsoft PowerPoint"
			open (POSIX file deckPath)
			set fullNames to full name of every presentation
			set names to name of every presentation
			set openedAs to ""
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then
					set deckName to (item i of names as text)
					set openedAs to deckName & " | slides " & (count of slides of presentation deckName)
				end if
			end repeat
		end tell
	end timeout
	if openedAs is "" then error "the deck did not open" number 1001
	delay 10
	tell application "Microsoft PowerPoint" to close presentation deckName saving no
	return openedAs
end run
