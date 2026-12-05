-- Makes a new presentation the way File > New does, saves it as PPTX, adds one blank slide
-- and saves that as a second PPTX, then closes it.
-- Usage: osascript blank.applescript <blank.pptx> <one-slide.pptx> <one-slide file name>
-- Both paths must be inside PowerPoint's container, which needs no file-access grant.
-- On PowerPoint 16.114 `make new presentation` makes the presentation but its AppleEvent
-- never returns; the presentation is taken as the active one once the event times out.
on run argv
	set blankPath to POSIX file (item 1 of argv)
	set slidePath to POSIX file (item 2 of argv)
	set slideName to item 3 of argv
	tell application "Microsoft PowerPoint"
		try
			with timeout of 20 seconds
				make new presentation
			end timeout
		on error number -1712
		end try
		with timeout of 60 seconds
			set pres to active presentation
			if (count of slides of pres) is not 0 then error "the active presentation is not a new one"
			save pres in blankPath as save as Open XML presentation
			set pres to active presentation
			make new slide at end of pres with properties {layout:slide layout blank}
			save pres in slidePath as save as Open XML presentation
			repeat with p in presentations
				if name of p is slideName then close p saving no
			end repeat
		end timeout
	end tell
	return "saved"
end run
