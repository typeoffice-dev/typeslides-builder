-- Animates the timing-tree probe's base deck (make_probe.py) through PowerPoint's own
-- `add effect` and saves it as PPTX, so the timing XML PowerPoint writes for after effects,
-- repeats and chart builds can be read with ../effects/extract.py.
--
-- Usage: osascript measure.applescript <in.pptx> <out.pptx>
-- Both paths inside PowerPoint's container. Each step that PowerPoint refuses is reported, not fatal.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 120 seconds
			open inPath
			set pres to active presentation
			-- Slide 1: fades, then after effects hide, hide on next click and dim.
			set s to slide 1 of pres
			set seq to main sequence of timeline of s
			repeat with i from 1 to 3
				add effect seq for (shape i of s) fx animation type fade
			end repeat
			try
				set after effect of animation settings of (shape 1 of s) to after effect hide
			on error m
				set report to report & "slide 1 hide: " & m & linefeed
			end try
			try
				set after effect of animation settings of (shape 3 of s) to after effect dim
			on error m
				set report to report & "slide 1 dim: " & m & linefeed
			end try
			-- Slide 2: spins repeated three times, for 2.5 s, and a rewound fade.
			set s to slide 2 of pres
			set seq to main sequence of timeline of s
			set e to add effect seq for (shape 1 of s) fx animation type spin
			try
				set repeat count of timing of e to 3
			on error m
				set report to report & "slide 2 repeat: " & m & linefeed
			end try
			set e to add effect seq for (shape 2 of s) fx animation type spin
			try
				set repeat duration of timing of e to 2.5
			on error m
				set report to report & "slide 2 repeat duration: " & m & linefeed
			end try
			set e to add effect seq for (shape 3 of s) fx animation type fade
			try
				set rewind of timing of e to true
			on error m
				set report to report & "slide 2 rewind: " & m & linefeed
			end try
			-- Slide 3: after effects through the old animation settings alone.
			set s to slide 3 of pres
			try
				set animate of animation settings of (shape 1 of s) to true
				set entry effect of animation settings of (shape 1 of s) to entry effect fade
				set after effect of animation settings of (shape 1 of s) to after effect hide
			on error m
				set report to report & "slide 3: " & m & linefeed
			end try
			-- Slide 4: a fade after the previous effect and one with it, smooth start and end.
			set s to slide 4 of pres
			set seq to main sequence of timeline of s
			add effect seq for (shape 1 of s) fx animation type fade
			set e to add effect seq for (shape 2 of s) fx animation type fade trigger after previous
			set e to add effect seq for (shape 3 of s) fx animation type fly trigger with previous
			try
				set smooth start of timing of e to true
				set smooth end of timing of e to true
			on error m
				set report to report & "slide 4 smooth: " & m & linefeed
			end try
			-- Slides 5 to 9: column charts by series, category, series element, category element,
			-- and at once.
			set levels to {chart by series, chart by category, chart by series elements, chart by ctageory elements, chart all at once}
			repeat with i from 1 to 5
				set s to slide (4 + i) of pres
				set seq to main sequence of timeline of s
				try
					add effect seq for (shape 1 of s) fx animation type fade level (item i of levels)
				on error m
					set report to report & "slide " & (4 + i) & ": " & m & linefeed
				end try
			end repeat
			-- Slide 10: a pie by category.
			set s to slide 10 of pres
			set seq to main sequence of timeline of s
			try
				add effect seq for (shape 1 of s) fx animation type wipe level chart by category
			on error m
				set report to report & "slide 10: " & m & linefeed
			end try
			-- Slides 11 and 12: lines by series and by series element.
			set s to slide 11 of pres
			set seq to main sequence of timeline of s
			try
				add effect seq for (shape 1 of s) fx animation type wipe level chart by series
			on error m
				set report to report & "slide 11: " & m & linefeed
			end try
			set s to slide 12 of pres
			set seq to main sequence of timeline of s
			try
				add effect seq for (shape 1 of s) fx animation type wipe level chart by series elements
			on error m
				set report to report & "slide 12: " & m & linefeed
			end try
			save pres in outPath as save as Open XML presentation
			close pres saving no
		end timeout
	end tell
	return "saved" & linefeed & report
end run
