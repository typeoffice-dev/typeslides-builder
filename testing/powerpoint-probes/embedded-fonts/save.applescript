-- Opens a deck, brings PowerPoint forward, saves the deck from the File menu (the user
-- interface's save, which embeds the faces; a scripted save does not) and closes it from the
-- same menu. A presentation opened in a hidden PowerPoint is not reachable by name, so both
-- steps go through the menu of the front window.
-- Usage: lockf /tmp/typeoffice-powerpoint.lock osascript save.applescript <deck path>
on run argv
	set deckPath to item 1 of argv
	set deckName to do shell script "basename " & quoted form of deckPath
	set startStamp to do shell script "stat -f %m " & quoted form of deckPath
	tell application "Microsoft PowerPoint" to open (POSIX file deckPath)
	delay 4
	tell application "Microsoft PowerPoint" to activate
	delay 1
	tell application "System Events" to tell process "Microsoft PowerPoint"
		click menu item "저장" of menu "파일" of menu bar 1
	end tell
	set saved to false
	repeat 90 times
		delay 1
		set now to do shell script "stat -f %m " & quoted form of deckPath
		if now is not startStamp then
			set saved to true
			exit repeat
		end if
	end repeat
	delay 3
	tell application "System Events" to tell process "Microsoft PowerPoint"
		click menu item "닫기" of menu "파일" of menu bar 1
	end tell
	delay 2
	tell application "System Events" to set visible of process "Microsoft PowerPoint" to false
	if saved then
		return "saved " & deckName
	else
		return "NOT SAVED " & deckName
	end if
end run
