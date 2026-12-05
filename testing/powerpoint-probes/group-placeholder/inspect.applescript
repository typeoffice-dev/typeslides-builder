on run argv
	set inPath to POSIX file (item 1 of argv)
	set savePath to POSIX file (item 2 of argv)
	set expectedName to item 3 of argv
	set saveName to item 4 of argv
	set reportText to ""
	tell application "Microsoft PowerPoint"
		with timeout of 40 seconds
			open inPath
			set thePres to active presentation
			if name of thePres is not expectedName then error "active presentation is " & (name of thePres) & ", not " & expectedName
			set theSlide to slide 1 of thePres
			set shapeCount to count of shapes of theSlide
			repeat with i from 1 to shapeCount
				set oneShape to shape i of theSlide
				set reportText to reportText & my describeShape(oneShape, "")
				if (shape type of oneShape) is shape type group then
					try
						set innerCount to count of shapes of oneShape
						repeat with j from 1 to innerCount
							set reportText to reportText & my describeShape(shape j of oneShape, "    ")
						end repeat
					on error errText
						set reportText to reportText & "    (group members unreadable: " & errText & ")" & linefeed
					end try
				end if
			end repeat
			save thePres in savePath as save as Open XML presentation
			if name of active presentation is saveName then close active presentation saving no
		end timeout
	end tell
	return reportText
end run

on describeShape(oneShape, indentText)
	tell application "Microsoft PowerPoint"
		set shapeKind to shape type of oneShape
		return indentText & (name of oneShape) & " | " & (shapeKind as string) & " | x=" & (left position of oneShape) & " y=" & (top of oneShape) & " w=" & (width of oneShape) & " h=" & (height of oneShape) & linefeed
	end tell
end describeShape
