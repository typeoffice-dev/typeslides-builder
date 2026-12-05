-- Adds one of PowerPoint's own effects to each slide of the base deck (make_base.py) through its
-- `add effect` command, the text-unit ones converted by word or by character as the animation
-- pane does, and saves the deck as PPTX so the timing XML PowerPoint writes for each can be read
-- (extract.py).
--
-- Usage: osascript add_effects.applescript <in.pptx> <out.pptx>, both inside PowerPoint's
-- container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/), under the PowerPoint lock.
-- The deck needs as many slides as fxList has entries.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	tell application "Microsoft PowerPoint"
		-- {effect, text unit: 0 the whole shape, 1 by word, 2 by character}
		set fxList to {¬
			{animation type change fill color, 0}, ¬
			{animation type change font color, 0}, ¬
			{animation type change line color, 0}, ¬
			{animation type complementary color, 0}, ¬
			{animation type complementary color 2, 0}, ¬
			{animation type constrasting color, 0}, ¬
			{animation type darken, 0}, ¬
			{animation type lighten, 0}, ¬
			{animation type desaturate, 0}, ¬
			{animation type bold flash, 0}, ¬
			{animation type bold reveal, 0}, ¬
			{animation type change font size, 0}, ¬
			{animation type change font style, 0}, ¬
			{animation type brush on underline, 0}, ¬
			{animation type color blend, 0}, ¬
			{animation type color wave, 0}, ¬
			{animation type brush on color, 0}, ¬
			{animation type grow with color, 0}, ¬
			{animation type change font, 0}, ¬
			{animation type style emphasis, 0}, ¬
			{animation type fade, 1}, ¬
			{animation type fade, 2}, ¬
			{animation type appear, 2}, ¬
			{animation type fly, 1}, ¬
			{animation type change font color, 1}, ¬
			{animation type transparency, 0}, ¬
			{animation type flicker, 0}, ¬
			{animation type flash bulb, 0}, ¬
			{animation type wave, 0}}
		with timeout of 120 seconds
			open inPath
			set pres to active presentation
			repeat with i from 1 to count of fxList
				set pair to item i of fxList
				set s to slide i of pres
				set seq to main sequence of timeline of s
				set e to add effect seq for (shape 1 of s) fx (item 1 of pair)
				if (item 2 of pair) is 1 then
					convert to text unit effect seq Effect e unit by word
				else if (item 2 of pair) is 2 then
					convert to text unit effect seq Effect e unit by character
				end if
			end repeat
			save pres in outPath as save as Open XML presentation
			close pres saving no
		end timeout
	end tell
	return "saved"
end run
