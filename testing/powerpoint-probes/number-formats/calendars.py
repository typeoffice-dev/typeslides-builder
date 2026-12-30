"""Codes whose brackets name a calendar or a system of numerals, the names of months beside a day, and numbers in the
words of East Asia."""

from languages import DATES, INFLECTED, TAGS

DAYS = ("1", "60", "4596", "9857", "20000", "32517", "40000", "43587", "45255.90669675926", "45356.37855613426", "47000", "60000", "2958465")
WHOLE = 'yyyy"y"m"m"d"d"'

CALENDARS = (
    *(f"[$-1{byte:02X}0000]{WHOLE}" for byte in range(0x18)),
    "[$-1040404]e", "[$-1040404]ggge", "[$-1040404]gge", "[$-1040404]ge", "[$-1040404]yyyy", "[$-1040404]yy", '[$-1050412]yyyy"년"m"월"d"일"', "[$-1050412]ggge", "[$-1050412]yy", "[$-1030411]yyyy", "[$-1030411]yy", "[$-1030411]e", "[$-1030411]ggge",
    "[$-1030000]ge", "[$-1060401]d mmmm yyyy", "[$-1060000]d mmmm yyyy", "[$-1080000]d mmmm yyyy", "[$-108040D]d mmmm yyyy", "[$-1170401]d mmmm yyyy", "[$-107041E]d mmmm yyyy", "[$-107041E]bbbb", "[$-1070000]b", "b2d mmmm yyyy", "b2dddd", "[$-1060401]dddd",
    "[$-1080000]dddd", "[$-1080000]mmm", "[$-1060000]mmm", "[$-1060000]yy", "[$-1080000]yy", "[$-1080000]mmmmm", "[$-1060000]bbbb", "b1bbbb", "b2bbbb", "[$-1010411]ggge", "[$-1010409]yyyy", "[$-1090000]d mmmm yyyy", "[$-10B0000]d mmmm yyyy",
)

# Every digit in the numerals of each byte, in a language of its own and under English.
NUMERALS = (
    *(f"[$-{byte:X}000409]0.0" for byte in range(0x30)),
    *(f"[$-{byte:X}000{tag}]0.0" for byte in range(0x1B, 0x28) for tag in ("411", "804", "404", "412")),
    "[$-1B000411]General", "[$-1C000411]General", "[$-1D000411]General", "[$-1E000412]General", "[$-1E000804]General", "[$-21000404]General", "[$-24000412]General", "[$-2000000]0", "[$-2000401]0%", "[$-2000401]0.0E+0", "[$-2000401]# ?/?", "[$-2000401]h:mm:ss.0",
    "[$-2000401]yyyy", "[$-3000429]0123456789", "[$-3000429]0", "[$-2000420]0",
)
DIGITS = ("1234567890.5", "-20.25")

GENITIVE = [(f'[$-FC{int(TAGS[tongue], 16) & 0xFF:02X}]d mmmm"|"d mmm"|"mmmm', day) for tongue in INFLECTED for day in DATES]

EAST = (
    *(f"[DBNum{kind}][$-{tag}]General" for kind in (1, 2, 3) for tag in ("411", "804", "404", "412")), "[DBNum4][$-412]General",
)
EAST_NUMBERS = (
    "15", "100", "110", "111", "1000", "1001", "1010", "1100", "10001", "10010", "10100", "11000", "20000", "100000", "110000", "101000", "1000000", "1010101", "10000000", "10000001", "100010001", "1000000000", "10000000000", "1000000000000", "1000100010001",
    "123456789012345", "1000000000000000", "10000000000000000", "1E+20", "0.5", "0.05", "10.01", "-0.5", "0.0000000001", "1234.5",
)
EAST_CODES = (
    "[DBNum1]0%", "[DBNum1][$-411]0%", "[DBNum1]0.0%", "[DBNum1]0.0E+0", "[DBNum1]# ?/?", "[DBNum1]@", "[DBNum1][$-411]0.0%", "[DBNum2][$-804]0.0%", "[DBNum1]General%", '[DBNum1]General"x"', "[DBNum1];General", "[DBNum1]0;[DBNum2]0", "[DBNum1][Red]0",
    "[Red][DBNum1]0", "[DBNum1][>5]0;0", "[DBNum1]000", "[DBNum1]???", "[DBNum1]0.0,", "[DBNum1]h:mm AM/PM", "[DBNum1]mmmm", "[DBNum3]yyyy", "[DBNum1][$-411]d", "[DBNum1][$-804]d", "[DBNum2][$-804]d", "[DBNum3][$-411]d", "[DBNum1][$-411]yy", "[DBNum1][$-411]ss.0",
    "[DBNum1][$-411][h]", "[DBNum1][$-804]yyyy", "[DBNum4]d", "[DBNum4]yyyy", "[DBNum2]mm",
)
EAST_VALUES = ("0", "10", "20", "30.5", "1234.567", "-12", "45356.37855613426")

# The first days of the months of the calendar of Umm al-Qura: a day near the middle of each, and the day PowerPoint names there.
MIDDLES = tuple(str(round(121 + 15 + 29.530588 * month)) for month in range(2200))
QURA = "[$-1170000]yyyymmdd"
