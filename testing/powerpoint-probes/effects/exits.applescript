-- Gives the two shapes of each slide an exit of PowerPoint's own through its `add effect` command, one
-- second long and each on a click, and saves the deck as PPTX: the timing PowerPoint writes for them.
-- `testing/vrt/playback/make_deck.py --exits` writes the deck, a slide for each row of `exits`. An
-- effect PowerPoint refuses is named in the answer, which begins with "saved" when the deck is. It
-- refuses to make the shimmer an exit, which stays the emphasis it is, and setting the direction of an
-- effect puts its length back to its own.
--
-- Usage: osascript exits.applescript <in.pptx> <out.pptx> <file name of in> <file name of out>
-- Both paths must be inside PowerPoint's container, which needs no file-access grant.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set inName to item 3 of argv
	set outName to item 4 of argv
	set said to "saved"
	tell application "Microsoft PowerPoint"
		with timeout of 180 seconds
			set exits to {¬
				{animation type fly, animation type fly}, ¬
				{animation type ascend, animation type descend}, ¬
				{animation type peek, animation type crawl}, ¬
				{animation type zoom, animation type fade zoom}, ¬
				{animation type spiral, animation type boomerang}, ¬
				{animation type swivel, animation type faded swivel}, ¬
				{animation type spinner, animation type grow and turn}, ¬
				{animation type pinwheel, animation type center revolve}, ¬
				{animation type credits, animation type ease in}, ¬
				{animation type light speed, animation type rise up}, ¬
				{animation type sling, animation type stretch}, ¬
				{animation type stretchy, animation type swish}, ¬
				{animation type whip, animation type unfold}, ¬
				{animation type glide, animation type expand}, ¬
				{animation type flip, animation type fold}, ¬
				{animation type float, animation type bounce}, ¬
				{animation type arc up, animation type zip}, ¬
				{animation type thin line, animation type shimmer}}
			open inPath
			repeat 60 times
				if (name of every presentation) contains inName then exit repeat
				delay 0.25
			end repeat
			set pres to presentation inName
			try
				repeat with n from 1 to count of exits
					set s to slide n of pres
					set seq to main sequence of timeline of s
					repeat with side from 1 to 2
						try
							set e to add effect seq for (shape side of s) fx (item side of item n of exits)
							set exit animation of e to true
							set duration of timing of e to 1.0
							if n is 1 and side is 1 then set direction of effect parameters of e to left
						on error message
							set said to said & linefeed & "slide " & n & ", shape " & side & ": " & message
						end try
					end repeat
				end repeat
				save pres in outPath as save as Open XML presentation
			on error message
				set said to "failed: " & message & linefeed & said
			end try
			repeat with own in {inName, outName}
				if (name of every presentation) contains (own as text) then close presentation (own as text) saving no
			end repeat
		end timeout
	end tell
	return said
end run
