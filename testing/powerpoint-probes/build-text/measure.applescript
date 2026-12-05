-- Adds a fade entrance through PowerPoint's own `add effect` to every shape of slide 1, in
-- shape order, and saves the deck as PPTX so the build list PowerPoint writes can be read.
-- Usage: osascript measure.applescript <in.pptx> <out.pptx> <in file name> <out file name>
-- Both paths must be inside PowerPoint's container, which needs no file-access grant.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set inName to item 3 of argv
	set outName to item 4 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 90 seconds
			open inPath
			set pres to active presentation
			if name of pres is not inName then error "active presentation is " & (name of pres)
			set s to slide 1 of pres
			set seq to main sequence of timeline of s
			repeat with i from 1 to (count of shapes of s)
				add effect seq for (shape i of s) fx animation type fade
			end repeat
			save pres in outPath as save as Open XML presentation
			if name of active presentation is outName then close active presentation saving no
		end timeout
	end tell
	return "saved"
end run
