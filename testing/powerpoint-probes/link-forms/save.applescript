-- Arguments: the deck, the job folder's name and the file the deck is saved to as a presentation.
-- Opens the deck, returns the names it opened under (a repaired deck opens under a name of its
-- own), saves it as a presentation, waits until the saved file's size holds across two reads,
-- and closes the deck it opened by its name.
on run argv
	set deckPath to item 1 of argv
	set jobName to item 2 of argv
	set savedPath to item 3 of argv
	with timeout of 300 seconds
		tell application "Microsoft PowerPoint"
			open (POSIX file deckPath)
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			set deckName to ""
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then
					set deckName to (item i of names as text)
					set p to presentation deckName
				end if
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			set openedAs to deckName & " | slides " & (count of slides of p)
			save p in (POSIX file savedPath) as save as Open XML presentation
		end tell
	end timeout
	set lastSize to -1
	repeat 30 times
		delay 1
		set sizeNow to (do shell script "stat -f%z " & quoted form of savedPath & " 2>/dev/null || echo 0") as integer
		if sizeNow > 0 and sizeNow = lastSize then exit repeat
		set lastSize to sizeNow
	end repeat
	tell application "Microsoft PowerPoint"
		set openNames to name of every presentation
		repeat with n in openNames
			if (n as text) is "saved.pptx" or (n as text) is deckName then close presentation (n as text) saving no
		end repeat
	end tell
	return openedAs
end run
