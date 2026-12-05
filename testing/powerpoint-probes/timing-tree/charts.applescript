-- Animates the chart slides of the timing-tree probe's base deck (make_probe.py, slides 5 to 12)
-- through PowerPoint's animation settings, which state how a chart is built, and saves the deck
-- as PPTX. Usage: osascript charts.applescript <in.pptx> <out.pptx>; both inside PowerPoint's
-- container. A step PowerPoint refuses is reported, not fatal.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 120 seconds
			open inPath
			set pres to active presentation
			set units to {chart unit effect by series, chart unit effect by category, chart unit effect by series element, chart unit effect by series, chart unit effect by category, chart unit effect by category, chart unit effect by series, chart unit effect by series element}
			repeat with i from 1 to 8
				set s to slide (4 + i) of pres
				set c to shape 1 of s
				try
					set animate of animation settings of c to true
					set entry effect of animation settings of c to entry effect fade
					set chart unit effect of animation settings of c to (item i of units)
					if i is 4 then set animate background of animation settings of c to false
				on error m
					set report to report & "slide " & (4 + i) & ": " & m & linefeed
				end try
			end repeat
			save pres in outPath as save as Open XML presentation
			close pres saving no
		end timeout
	end tell
	return "saved" & linefeed & report
end run
