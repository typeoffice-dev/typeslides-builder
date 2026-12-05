-- Arguments: the deck, the PDF, the job folder's name and the file the deck is saved to as a
-- presentation. Opens the deck, writes the names of the open presentations (a repaired deck opens
-- under a name of its own) and its slide count, saves it as PDF and as a presentation, and closes it.
-- The presentation saved is the open one whose full name holds the job folder.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pdfFile to POSIX file (item 2 of argv)
	set jobName to item 3 of argv
	set savedFile to POSIX file (item 4 of argv)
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
			set openedAs to (name of p) & " | slides " & (count of slides of p)
			save p in pdfFile as save as PDF
			if (full name of p) does not contain jobName then error "the presentation saved is no longer this job's" number 1002
			save p in savedFile as save as Open XML presentation
			close presentation "saved.pptx" saving no
			return openedAs
		end tell
	end timeout
end run
