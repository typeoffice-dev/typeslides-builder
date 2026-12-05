-- Adds entrance effects to the shapes of a deck the way PowerPoint's own UI would, and
-- saves the deck as PPTX so the timing XML PowerPoint writes for each can be read.
--
-- Usage: osascript measure.applescript <in.pptx> <out.pptx>
-- Both paths must be inside PowerPoint's container, which needs no file-access grant.
-- The deck needs five slides; slides 3 and 4 need three shapes, the rest one.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 90 seconds
			open inPath
			set pres to active presentation
			-- Slide 1: fly in from the left, then from the right, then from the top.
			set s to slide 1 of pres
			set seq to main sequence of timeline of s
			repeat with d in {left, right, up}
				set e to add effect seq for (shape 1 of s) fx animation type fly
				set direction of effect parameters of e to d
			end repeat
			-- Slide 2: wipe from the left, the right and the top.
			set s to slide 2 of pres
			set seq to main sequence of timeline of s
			repeat with d in {left, right, up}
				set e to add effect seq for (shape 1 of s) fx animation type wipe
				set direction of effect parameters of e to d
			end repeat
			-- Slide 3: appear, then a fade with the previous effect, then a fade after it.
			set s to slide 3 of pres
			set seq to main sequence of timeline of s
			add effect seq for (shape 1 of s) fx animation type appear
			add effect seq for (shape 2 of s) fx animation type fade trigger with previous
			add effect seq for (shape 3 of s) fx animation type fade trigger after previous
			-- Slide 4: a fade of one second, then two clicks.
			set s to slide 4 of pres
			set seq to main sequence of timeline of s
			set e to add effect seq for (shape 1 of s) fx animation type fade
			set duration of timing of e to 1.0
			add effect seq for (shape 2 of s) fx animation type zoom
			add effect seq for (shape 3 of s) fx animation type split
			-- Slide 5: float in and an exit fade.
			set s to slide 5 of pres
			set seq to main sequence of timeline of s
			add effect seq for (shape 1 of s) fx animation type ascend
			set e to add effect seq for (shape 1 of s) fx animation type fade
			set exit animation of e to true
			save pres in outPath as save as Open XML presentation
			close pres saving no
		end timeout
	end tell
	return "saved"
end run
