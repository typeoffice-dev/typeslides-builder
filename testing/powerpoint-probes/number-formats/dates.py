"""Codes that write a serial number as a date or a time."""

# 5 March 2024 09:05:07.25 (a Tuesday), 25 November 2023 21:45:38.6 (a Saturday) and a quarter to three in the night of day 0.
MORNING, EVENING, NIGHT = "45356.37855613426", "45255.90669675926", "0.11458333333333333"
MOMENTS = (MORNING, EVENING, NIGHT)

# Times that a whole second, minute or hour rounds up, over 45356 and over day 0.
NEARLY = (
    "0.99999", "0.999994", "0.999995", "0.999999", "0.9999999", "0.5006828703703704", "0.500688657407", "0.5006944", "0.50068518518", "0.000005", "0.0000058",
    "0.02083333333", "1.99999999", "45356.99999999", "45356.9999943", "2.9999", "0.0416666666", "0.04166", "0.6875", "1.5", "100.25",
)
# Days at the edges of the two date systems and outside them.
EDGES = (
    "-45356.4", "-1.5", "-1", "-0.5", "-0.001", "0", "0.5", "1", "1.25", "31", "59", "60", "60.5", "61", "366", "367", "1461", "2957003", "2957004", "2958465",
    "2958465.99", "2958465.999999", "2958466", "10000000", "1E+15",
)

GROUPS = (
    ("days", (
        "m/d/yyyy", "m/d/yy", "mm-dd-yy", "mm/dd/yyyy", "yyyy-mm-dd", "yyyy/mm/dd", "d-mmm-yy", "d-mmm", "mmm-yy", "mmm\\-yy", "mmmm yyyy", "mmmmm", "mmmmm-yy",
        "mmmmmm", "mmmmmmm", "d", "dd", "ddd", "dddd", "ddddd", "dddddd", "y", "yy", "yyy", "yyyy", "yyyyy", "yyyyyy", "m", "mm", "mmm", "mmmm", "dddd, mmmm dd, yyyy",
        "d.m.yyyy", "d. mmmm yyyy", 'yyyy"년" m"월" d"일"', "yyyy년 m월 d일", "yyyy\\.mm\\.dd", "yyyymmdd", "YYYY-MM-DD", "D/M/Y", "Mmm d", "yyyy m d",
        "m/d/yyyy;@", "mmm;@", "[Red]m/d/yyyy", "_(m/d/yyyy_)", "* m/d/yyyy", "[>45300]yyyy;m/d", "yyyy;;", ";yyyy", 'm"/"d', "m\\/d", "d m d", "yyyy-mm-dd\\T",
    ), MOMENTS),
    ("times", (
        "h:mm AM/PM", "h:mm:ss AM/PM", "h AM/PM", "hh:mm AM/PM", "hAM/PM", "h:mm A/P", "h:mm a/p", "h:mm am/pm", "h:mm Am/Pm", "h:mm AM/pm", "AM/PM", "A/P", "AM/PM h:mm", "h:mm", "hh:mm",
        "h:mm:ss", "h", "hh", "hhh", "mm:ss", "mm:ss.0", "mm:ss.00", "mm:ss.000", "mm:ss.0000", "mmss.0", "ss.0", "s.00", "ss", "s", "sss", "m:ss", "h:m", "h:mm:ss.0", "h:mm:ss.00",
        "h:mm:ss.000", "h.00", "h:mm.0", "ss,00", "m/d/yyyy h:mm", "m/d/yy h:mm", "yyyy/m/d h:mm:ss AM/PM", 'hh"시" mm"분"', "m m", 'm"x"ss', 'h"x"m', "ss m", "mm\\:ss", "s m h",
        "d m h m s", "h m d m", "m h m", "s m m", "h s m", "[h]", "[hh]", "[hhh]", "[h]:mm", "[h]:mm:ss", "[hh]:mm:ss", "[h]:mm:ss.00", "[m]", "[mm]", "[mm]:ss", "[m]:ss.0", "[mmm]", "[s]", "[ss]",
        "[ss].00", "[sss]", "[H]:MM", "[h] [m] [s]", "d [h]:mm", "[h]:mm AM/PM", "HH:MM", "h:mm:ss a", "yyyy-mm-dd hh:mm:ss",
    ), MOMENTS),
    ("rounded-times", (
        "h:mm", "h:mm:ss", "h:mm:ss.0", "h:mm:ss.00", "mm:ss.0", "[h]:mm", "[h]:mm:ss", "[m]", "[s]", "[ss].00", "h", "s", "ss.000", "m/d/yyyy h:mm", "m/d/yyyy h:mm:ss", "h AM/PM", "m/d/yyyy", "[h]",
    ), NEARLY),
    ("edges", ("yyyy-mm-dd", "d", "mmm", "dddd", "ddd", "h:mm", "m/d/yyyy h:mm", "[h]:mm", "[m]", "[s]", "h:mm:ss.0", "yyyy"), EDGES),
    ("mixed", (
        "yyyy General", "General yyyy", "0 yyyy", "yyyy 0", "d 0", "0d", "d0", "#d", "yyyy.0", "d.00", "d%", "d@", "@ d", "d ?/?", "d E+0", "h:mm %", "d,", "d#,##0", "m,d", "yyyy, d", "d.m", "h.mm", "h-mm-ss",
        "h/mm", "d:m", "m:d", "m:d:s", "y d", "yd", "dm", "mdy", "hms", "msh", "smh", "e", "ee", "eee", "eeee", "g", "gg", "ggg", "gggg", "ge.m.d", "r", "rr", "rrr", "aaa", "aaaa", "aa", "a", "aaaaa", "b", "bb", "bbb", "bbbb",
        "bbbbb", "b1yyyy", "b2yyyy", "b2d/m/yyyy", "B1d/m/yyyy", "q", "ww", "n", "yyyy\"Q\"", "t0", "td", "ZZZ", "u", "l", "d l", "k d", "d w",
    ), MOMENTS[:2]),
)
# The same days under `c:date1904` on, off, without a value and left out.
SYSTEMS = (("yyyy-mm-dd", "dddd", "m/d/yyyy h:mm", "[h]:mm", "h:mm", "General", "m/d/yyyy"), EDGES[2:] + (MORNING,))
