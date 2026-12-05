-- Prints, for every shape holding text on every slide, its name, its first paragraph's
-- alignment, and the size and boldness of its text.
-- Usage: osascript read_paragraphs.applescript <deck.pptx> <deck file name>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 60 seconds
			open deckPath
			set p to active presentation
			if name of p is not expectedName then error "active presentation is " & (name of p)
			repeat with s from 1 to (count of slides of p)
				set theSlide to slide s of p
				repeat with i from 1 to (count of shapes of theSlide)
					set theShape to shape i of theSlide
					if has text frame of theShape then
						set tr to text range of text frame of theShape
						set para to paragraph 1 of tr
						set theAlign to alignment of paragraph format of para
						set report to report & (name of theShape) & tab & (theAlign as string) & tab & (font size of font of para) & tab & (bold of font of para) & linefeed
					end if
				end repeat
			end repeat
			close p saving no
		end timeout
	end tell
	return report
end run
