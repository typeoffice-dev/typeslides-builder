-- Opens a deck in PowerPoint, saves it as a PPTX at the second path, and closes it by name.
-- Usage: osascript save_copy.applescript <deck.pptx> <copy.pptx> <job folder name>
--
-- The presentation saved is the open one whose full name holds the job folder, never the active
-- presentation: a person's own presentation can stay in front of the one opened, and it is never
-- read, saved or closed here.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set copyFile to POSIX file (item 2 of argv)
	set jobName to item 3 of argv
	with timeout of 120 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			save p in copyFile as save as Open XML presentation
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then close presentation (item i of names as text) saving no
			end repeat
			return "saved"
		end tell
	end timeout
end run
