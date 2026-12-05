-- Usage: osascript excel-read.applescript <workbook> <copy> <rows> <columns>
-- Opens <workbook> (a workbook this probe wrote) in a running Excel, prints each cell of the first
-- <rows> x <columns> block as `ref<TAB>formula<TAB>value<TAB>text`, saves a copy of the computed
-- workbook as <copy> (xlsx) so the file Excel wrote can be read, and closes the workbook by name
-- without saving over <workbook>. Never touches another workbook.
on run argv
	set src to item 1 of argv
	set dst to item 2 of argv
	set nrows to (item 3 of argv) as integer
	set ncols to (item 4 of argv) as integer
	set lineOut to ""
	set sep to ASCII character 9
	tell application "Microsoft Excel"
		set theBook to open workbook workbook file name src
		set bookName to name of theBook
		try
			set theSheet to worksheet 1 of theBook
			repeat with r from 1 to nrows
				repeat with c from 1 to ncols
					set cellRef to (ASCII character (64 + c)) & r
					set fm to ""
					set vl to ""
					set tx to ""
					try
						set fm to (formula of range cellRef of theSheet) as text
					end try
					try
						set vl to (value of range cellRef of theSheet) as text
					on error m
						set vl to "<error: " & m & ">"
					end try
					try
						set tx to (string value of range cellRef of theSheet) as text
					end try
					set lineOut to lineOut & cellRef & sep & fm & sep & vl & sep & tx & linefeed
				end repeat
			end repeat
			save workbook as theBook filename dst file format workbook normal file format
			-- A reference to the workbook goes stale when its name changes; the name is the copy's.
			set AppleScript's text item delimiters to "/"
			set bookName to last text item of dst
			set AppleScript's text item delimiters to ""
		on error m number n
			set lineOut to lineOut & "FAILED: " & m & " (" & n & ")" & linefeed
		end try
		close workbook bookName saving no
	end tell
	return lineOut
end run
