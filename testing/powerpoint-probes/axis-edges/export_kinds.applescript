-- Arguments: the deck, the PDF, the folder for the pictures and the job folder's name. Opens the
-- kinds deck, saves it as PDF, saves the group on slides 1 and 2 as PNG pictures
-- (`<folder>/group-<slide>.png`) and every shape of slides 3 and 4 alone
-- (`<folder>/<slide>-<shape name>.png`), and closes it by name. The presentation saved is the open
-- one whose full name holds the job folder, never the active one. A shape PowerPoint does not save
-- as a picture is listed in the result instead of failing the run.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pdfFile to POSIX file (item 2 of argv)
	set picFolder to item 3 of argv
	set jobName to item 4 of argv
	set failed to {}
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
			repeat with n from 1 to 2
				save as picture (shape 1 of slide n of p) picture type save as PNG file file name (picFolder & "/group-" & n & ".png")
			end repeat
			repeat with n from 3 to 4
				repeat with k from 1 to count of shapes of slide n of p
					set s to shape k of slide n of p
					set shapeName to name of s
					try
						save as picture s picture type save as PNG file file name (picFolder & "/" & n & "-" & shapeName & ".png")
					on error
						set end of failed to (n as text) & "-" & shapeName
					end try
				end repeat
			end repeat
			if (full name of p) does not contain jobName then error "the presentation saved is no longer this job's" number 1002
			close p saving no
			set AppleScript's text item delimiters to ","
			return "saved; not saved: " & (failed as text)
		end tell
	end timeout
end run
