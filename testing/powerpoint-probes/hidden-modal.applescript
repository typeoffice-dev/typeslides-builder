-- Returns why PowerPoint is modal with no dialog window listed, or "" when it is not:
-- File > Open (the File menu's third item, the same place in every language) disabled, or a
-- window the app counts that its window list does not hold, or no answer about its presentations
-- within 8 s (an alert such as "cannot read <deck>" that accessibility does not list). Each was
-- seen with every open failing (-9074 or -1712) and no dialog listed. Asked only while PowerPoint
-- runs, since an AppleEvent to a PowerPoint that is not running launches it in front. Shared by
-- the open probe and testing/reference.
on run argv
	tell application "System Events" to tell process "Microsoft PowerPoint"
		try
			if not (enabled of menu item 3 of menu 1 of menu bar item 3 of menu bar 1) then return "File > Open is disabled"
		end try
		try
			if (count of (value of attribute "AXWindows")) > (count of windows) then return "a window is not listed"
		end try
	end tell
	if application "Microsoft PowerPoint" is running then
		try
			tell application "Microsoft PowerPoint"
				with timeout of 8 seconds
					get name of every presentation
				end timeout
			end tell
		on error number -1712
			return "PowerPoint does not answer about its presentations"
		end try
	end if
	return ""
end run
