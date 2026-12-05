-- Opens a binary presentation in PowerPoint, saves it as a PPTX and as a PDF, and closes it.
-- Usage: osascript convert.applescript <deck.ppt> <copy.pptx> <copy.pdf> <job folder name>
-- The presentation saved is the open one whose full name holds the job folder, never the
-- active one.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pptxFile to POSIX file (item 2 of argv)
	set pdfFile to POSIX file (item 3 of argv)
	set jobName to item 4 of argv
	with timeout of 200 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			save p in pdfFile as save as PDF
			save p in pptxFile as save as Open XML presentation
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then close presentation (item i of names as text) saving no
			end repeat
			return "saved"
		end tell
	end timeout
end run
