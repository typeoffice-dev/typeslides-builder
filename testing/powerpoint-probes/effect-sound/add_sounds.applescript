-- Gives effects of the base deck (../animation-xml/make_base.py) a sound through PowerPoint's own
-- `import sound file` on an effect's sound, and saves the deck as PPTX so the timing XML
-- PowerPoint writes for an effect's sound can be read (../animation-xml/extract.py).
--
-- Slide 1: a fade on click with the sound. Slide 2: a fade after the previous effect (the first,
-- so it starts with the slide) with the sound. Slide 3: two click fades, the first with the sound, the second with
-- 「이전 소리 중지」 (sound effect stop previous).
--
-- Usage: osascript add_sounds.applescript <in.pptx> <out.pptx> <sound.wav>, all inside
-- PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/), under the
-- PowerPoint lock. The deck needs three slides.
on run argv
	set inPath to POSIX file (item 1 of argv)
	set outPath to POSIX file (item 2 of argv)
	set soundPath to item 3 of argv
	tell application "Microsoft PowerPoint"
		with timeout of 120 seconds
			open inPath
			set pres to active presentation
			-- Slide 1
			set s to slide 1 of pres
			set seq to main sequence of timeline of s
			set e to add effect seq for (shape 1 of s) fx animation type fade
			import sound file (sound effect information of effect information of e) sound file name soundPath
			-- Slide 2
			set s to slide 2 of pres
			set seq to main sequence of timeline of s
			set e to add effect seq for (shape 1 of s) fx animation type fade trigger after previous
			import sound file (sound effect information of effect information of e) sound file name soundPath
			-- Slide 3
			set s to slide 3 of pres
			set seq to main sequence of timeline of s
			set e to add effect seq for (shape 1 of s) fx animation type fade
			import sound file (sound effect information of effect information of e) sound file name soundPath
			set e2 to add effect seq for (shape 1 of s) fx animation type fade
			set sound type of (sound effect information of effect information of e2) to sound effect stop previous
			save pres in outPath as save as Open XML presentation
			close pres saving no
		end timeout
	end tell
	return "added"
end run
