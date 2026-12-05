-- Usage: osascript excel-chart.applescript <workbook> <copy> <rows>
-- Opens <workbook> (a workbook this probe wrote), adds one column chart per row 1..<rows>
-- (source data B<r>:E<r>, plotted by rows) so Excel writes the chart cache of a series that holds
-- an error cell, saves a copy as <copy> and closes the copy by name. Never touches another workbook.
on run argv
	set src to item 1 of argv
	set dst to item 2 of argv
	set nrows to (item 3 of argv) as integer
	set msg to "ok"
	tell application "Microsoft Excel"
		set theBook to open workbook workbook file name src
		try
			set theSheet to worksheet 1 of theBook
			repeat with r from 1 to nrows
				set theChartObject to make new chart object at theSheet with properties {left position:20, top:(20 + 220 * (r - 1)), width:360, height:200}
				set theChart to chart of theChartObject
				set chart type of theChart to column clustered
				set rng to "B" & r & ":E" & r
				set source data of theChart source range theSheet's range rng plot by by rows
			end repeat
			save workbook as theBook filename dst file format workbook normal file format
		on error m number n
			set msg to "FAILED: " & m & " (" & n & ")"
		end try
		set AppleScript's text item delimiters to "/"
		set bookName to last text item of dst
		set AppleScript's text item delimiters to ""
		try
			close workbook bookName saving no
		on error
			try
				close workbook (name of theBook) saving no
			end try
		end try
	end tell
	return msg
end run
