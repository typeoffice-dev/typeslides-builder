on run argv
	set inPath to POSIX file (item 1 of argv)
	set savePath to POSIX file (item 2 of argv)
	set expectedName to item 3 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 40 seconds
			open inPath
			set thePres to active presentation
			if name of thePres is not expectedName then error "active presentation is " & (name of thePres)
			save thePres in savePath as save as PDF
			if name of active presentation is expectedName then close active presentation saving no
		end timeout
	end tell
end run
