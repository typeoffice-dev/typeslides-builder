-- Arguments: the deck, the PDF, the folder for the pictures, the job folder's name and the slide
-- count. Opens the deck, saves it as PDF, saves the picture on each slide as a PNG picture drawn
-- by PowerPoint (`<folder>/slide-<n>.png`), and closes it by name. The presentation saved is the
-- open one whose full name holds the job folder, never the active one.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pdfFile to POSIX file (item 2 of argv)
	set picFolder to item 3 of argv
	set jobName to item 4 of argv
	set slideCount to (item 5 of argv) as integer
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
			save p in pdfFile as save as PDF
			repeat with n from 1 to slideCount
				save as picture (shape 1 of slide n of p) picture type save as PNG file file name (picFolder & "/slide-" & n & ".png")
			end repeat
			if (full name of p) does not contain jobName then error "the presentation saved is no longer this job's" number 1002
			close p saving no
			return "saved"
		end tell
	end timeout
end run
