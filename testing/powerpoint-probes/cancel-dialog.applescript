-- Clears the dialog PowerPoint stopped at and returns "cleared", "none" when there was no
-- dialog, or "stuck" when one is still up afterwards. PowerPoint is never brought to the front.
--
-- A dialog window that exposes its buttons has Cancel pressed by name through accessibility,
-- which does not activate PowerPoint. The repair prompt PowerPoint draws inside a document
-- window exposes neither its text nor its buttons, and it ignores Escape, Command-period and
-- keyboard focus moves; a click on it activates PowerPoint. What it takes in the background
-- is Return, posted to PowerPoint's process alone (CGEventPostToPid), which chooses Repair.
-- Return is posted only while that prompt is PowerPoint's focused window, so the key can never
-- reach a person's own presentation. Repair then shows a notice whose OK is pressed through
-- accessibility, the repaired copies that were not open before are closed without saving, and
-- the window the prompt was drawn in, left behind untitled with no presentation in it, is
-- closed, which leaves PowerPoint as it was before the open.
--
-- Cancel leaves that untitled window behind too, and its close button is disabled: neither a
-- click nor AXPress closes it. It is raised (AXRaise makes it PowerPoint's focused window
-- without bringing PowerPoint to the front) and closed with Command-W posted to PowerPoint's
-- process alone, and only while it is the focused window, so the key can never reach a
-- person's own presentation (a presentation window always has a title).
--
-- PowerPoint can also drop content with no prompt before it: the deck opens, and when it is saved a
-- notice comes alone, a dialog with text and one button, 확인 (「PowerPoint에서 <deck>의 읽을 수 없는
-- 내용을 제거했습니다」, measured in PowerPoint 16.114 with a picture layer under the image
-- relationship); the save waits for it. It has no Cancel; its 확인 is pressed through accessibility. Only a dialog
-- whose one button is 확인 or OK and whose text says unreadable content was removed is answered so.
--
-- The arguments, when given, are the window titles of the decks the caller opened. A PowerPoint
-- started hidden (open -g -j) lists each document window as an AXDialog titled with its deck's
-- name, with its three window buttons and no text, from the open to the close: such a window is
-- the caller's own deck, not a prompt, and is never pressed, raised or sent Return. The repair
-- prompt drawn inside a document window exposes no button, so it is never taken for one.
--
-- A window PowerPoint leaves behind with no presentation in it is an empty document frame: no
-- title, no text, its three window buttons, and the ribbon's tab group and the toolbar among its
-- children. PowerPoint started hidden lists it as an AXDialog, shown as an AXStandardWindow; either
-- way it is not a prompt and is closed as the windows a cancelled prompt leaves behind are.
--
-- Given "--empty-windows" as its first argument, the script only closes such windows, and
-- returns "closed", or "none" when there was none.
property ownTitles : {}

-- True when w is a text-less dialog with buttons, titled with one of the caller's decks.
on ownWindow(w)
	tell application "System Events"
		try
			if ((value of every static text of w) as text) is not "" then return false
			if (count of buttons of w) is 0 then return false
			return ownTitles contains (name of w as text)
		on error
			return false
		end try
	end tell
end ownWindow

-- True when w is a window with no presentation in it: untitled (no name, or an empty one) and
-- text-less, with its three window buttons and the ribbon's tab group and the toolbar among its
-- children, or an untitled standard window. The repair prompt drawn inside a document window
-- exposes no button, so it is never taken for one.
on emptyWindow(w)
	tell application "System Events"
		try
			set title to name of w
			if title is not missing value and (title as text) is not "" then return false
			if subrole of w is "AXStandardWindow" then return true
			if ((value of every static text of w) as text) is not "" then return false
			if (count of buttons of w) < 3 then return false
			if (count of (UI elements of w whose role is "AXTabGroup")) is 0 then return false
			return (count of (UI elements of w whose role is "AXToolbar")) > 0
		on error
			return false
		end try
	end tell
end emptyWindow

on emptyWindowUp()
	tell application "System Events" to tell process "Microsoft PowerPoint"
		repeat with w in windows
			if my emptyWindow(w) then return true
		end repeat
	end tell
	return false
end emptyWindowUp

on dialogWindows()
	set found to {}
	tell application "System Events" to tell process "Microsoft PowerPoint"
		repeat with w in windows
			try
				if subrole of w is "AXDialog" and not my ownWindow(w) and not my emptyWindow(w) then set end of found to contents of w
			end try
		end repeat
	end tell
	return found
end dialogWindows

on dialogUp()
	return (count of my dialogWindows()) > 0
end dialogUp

-- Presses the first button of each exposed dialog whose name is in the list.
on pressButtons(names)
	repeat with w in my dialogWindows()
		tell application "System Events"
			try
				repeat with b in buttons of w
					if name of b is in names then
						click b
						exit repeat
					end if
				end repeat
			end try
		end tell
	end repeat
end pressButtons

-- Presses OK on each repair notice that came alone: a dialog with one button, 확인 or OK, whose
-- text says unreadable content was removed. Returns whether one was pressed.
on answerLoneNotices()
	set pressed to false
	repeat with w in my dialogWindows()
		tell application "System Events"
			try
				set noticeText to (value of every static text of w) as text
				if (count of buttons of w) is 1 and (noticeText contains "읽을 수 없는 내용" or noticeText contains "unreadable content") then
					set b to button 1 of w
					if name of b is in {"확인", "OK"} then
						click b
						set pressed to true
					end if
				end if
			end try
		end tell
	end repeat
	return pressed
end answerLoneNotices

-- True when PowerPoint's focused window is a dialog that exposes no button: the repair prompt.
on promptFocused()
	tell application "System Events" to tell process "Microsoft PowerPoint"
		try
			set w to value of attribute "AXFocusedWindow"
			if subrole of w is not "AXDialog" then return false
			if my ownWindow(w) then return false
			return (count of buttons of w) is 0 or (value of every static text of w) as text is ""
		on error
			return false
		end try
	end tell
end promptFocused

-- Closes the windows with no presentation in them ([emptyWindow]) PowerPoint leaves behind a
-- cancelled or repaired prompt or a close: through the close button where it is enabled, else
-- raised and closed with Command-W while it is the focused window. PowerPoint shows such a window
-- up to several seconds after the prompt is gone, so the windows are watched until none has
-- appeared for 10 s (30 s at most). Closing PowerPoint's last window can bring it to the front,
-- so the app that was in front before is put back in front afterwards.
on closeEmptyWindows()
	set frontBefore to ""
	tell application "System Events"
		try
			set frontBefore to name of first process whose frontmost is true
		end try
	end tell
	tell application "System Events" to tell process "Microsoft PowerPoint"
		repeat with w in windows
			try
				if my emptyWindow(w) then click (first button of w whose subrole is "AXCloseButton" and enabled is true)
			end try
		end repeat
	end tell
	set quiet to 0
	repeat 60 times
		delay 0.5
		set raised to false
		tell application "System Events" to tell process "Microsoft PowerPoint"
			repeat with w in windows
				try
					if my emptyWindow(w) then
						perform action "AXRaise" of w
						set raised to true
						exit repeat
					end if
				end try
			end repeat
		end tell
		if raised then
			set quiet to 0
			delay 0.3
			if my emptyWindowFocused() then
				tell application "System Events" to set processId to unix id of process "Microsoft PowerPoint"
				do shell script "osascript -l JavaScript -e 'ObjC.import(\"CoreGraphics\"); function run(argv) { var pid = parseInt(argv[0]); [true, false].forEach(function (down) { var e = $.CGEventCreateKeyboardEvent(null, 13, down); $.CGEventSetFlags(e, $.kCGEventFlagMaskCommand); $.CGEventPostToPid(pid, e); delay(0.03); }); }' " & processId
			end if
		else
			set quiet to quiet + 1
			if quiet is greater than or equal to 20 then exit repeat
		end if
	end repeat
	if frontBefore is not "" and frontBefore is not "Microsoft PowerPoint" then
		tell application "System Events"
			try
				if frontmost of process "Microsoft PowerPoint" then set frontmost of process frontBefore to true
			end try
		end tell
	end if
end closeEmptyWindows

-- True when PowerPoint's focused window has no presentation in it ([emptyWindow]).
on emptyWindowFocused()
	tell application "System Events" to tell process "Microsoft PowerPoint"
		try
			set w to value of attribute "AXFocusedWindow"
			return my emptyWindow(w)
		on error
			return false
		end try
	end tell
end emptyWindowFocused

-- Presses OK on the notice Repair shows, which comes a moment after the prompt is gone (several
-- seconds under load): waits up to 30 s for it to appear, then until it is gone.
on answerNotice()
	set seen to false
	repeat 60 times
		delay 0.5
		if dialogUp() then
			set seen to true
			pressButtons({"확인", "OK"})
		else if seen then
			exit repeat
		end if
	end repeat
end answerNotice

-- Closes without saving the repaired copies Repair opened: every presentation not open
-- before the prompt was answered.
on closeRepaired(openBefore)
	try
		repeat with n in presentationNames()
			if openBefore does not contain (contents of n) then
				tell application "Microsoft PowerPoint"
					with timeout of 15 seconds
						close (every presentation whose name is (contents of n)) saving no
					end timeout
				end tell
			end if
		end repeat
	end try
end closeRepaired

on presentationNames()
	tell application "Microsoft PowerPoint"
		with timeout of 10 seconds
			set found to name of every presentation
		end timeout
	end tell
	if class of found is not list then return {}
	return found
end presentationNames

-- True when PowerPoint is modal with no dialog window listed: File > Open (the File menu's
-- third item in every language) disabled, or a window the app counts missing from its list.
on hiddenModal()
	tell application "System Events" to tell process "Microsoft PowerPoint"
		try
			if not (enabled of menu item 3 of menu 1 of menu bar item 3 of menu bar 1) then return true
		end try
		try
			if (count of (value of attribute "AXWindows")) > (count of windows) then return true
		end try
	end tell
	-- An alert accessibility does not list ("cannot read <deck>") leaves PowerPoint answering
	-- nothing about its presentations. Asked only while it runs: an AppleEvent to a PowerPoint
	-- that is not running launches it in front.
	if application "Microsoft PowerPoint" is running then
		try
			tell application "Microsoft PowerPoint"
				with timeout of 8 seconds
					get name of every presentation
				end timeout
			end tell
		on error number -1712
			return true
		end try
	end if
	return false
end hiddenModal

-- True when a window with a title is up: a presentation, which may be a person's own.
on titledWindowUp()
	tell application "System Events" to tell process "Microsoft PowerPoint"
		repeat with w in windows
			try
				if (name of w as text) is not "" then return true
			end try
		end repeat
	end tell
	return false
end titledWindowUp

on run argv
	if (count of argv) > 0 and item 1 of argv is "--empty-windows" then
		if not emptyWindowUp() then return "none"
		closeEmptyWindows()
		return "closed"
	end if
	set ownTitles to argv
	if not dialogUp() then
		if not hiddenModal() then return "none"
		-- The modal state no dialog shows cleared with Return both times it was seen, once
		-- turning into the repair prompt it hid. Return is posted only while no presentation
		-- window is up, so it cannot reach a person's work.
		if titledWindowUp() then return "stuck"
		tell application "System Events" to set processId to unix id of process "Microsoft PowerPoint"
		do shell script "osascript -l JavaScript -e 'ObjC.import(\"CoreGraphics\"); function run(argv) { var pid = parseInt(argv[0]); [true, false].forEach(function (down) { $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent(null, 36, down)); delay(0.03); }); }' " & processId
		delay 2
		if not dialogUp() then
			closeEmptyWindows()
			if hiddenModal() then return "stuck"
			return "cleared"
		end if
	end if
	pressButtons({"취소", "Cancel"})
	delay 0.5
	if not dialogUp() then
		closeEmptyWindows()
		return "cleared"
	end if
	if answerLoneNotices() then
		delay 1
		if not dialogUp() then return "cleared"
	end if
	if not promptFocused() then
		tell application "System Events" to tell process "Microsoft PowerPoint"
			repeat with w in my dialogWindows()
				try
					perform action "AXRaise" of w
				end try
			end repeat
		end tell
		delay 0.3
		if not promptFocused() then return "stuck"
	end if
	set openBefore to {}
	try
		set openBefore to presentationNames()
	end try
	tell application "System Events" to set processId to unix id of process "Microsoft PowerPoint"
	do shell script "osascript -l JavaScript -e 'ObjC.import(\"CoreGraphics\"); function run(argv) { var pid = parseInt(argv[0]); [true, false].forEach(function (down) { $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent(null, 36, down)); delay(0.03); }); }' " & processId
	answerNotice()
	closeRepaired(openBefore)
	delay 0.5
	closeEmptyWindows()
	-- Under load the notice can come after the windows were watched: answer it then too.
	if dialogUp() then
		answerNotice()
		closeRepaired(openBefore)
		closeEmptyWindows()
	end if
	if dialogUp() then return "stuck"
	return "cleared"
end run
