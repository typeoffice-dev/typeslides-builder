"""Codes that name a language, a calendar or a system of numerals, and labels in a language of their own."""

# A day of each month of 2024, on every day of the week, before and after noon in turn.
DAYS = (45292.25, 45328.75, 45357.25, 45386.75, 45415.25, 45444.75, 45480.25, 45509.75, 45538.25, 45574.75, 45610.25, 45632.75)
DATES = tuple(str(day) for day in DAYS)

# The languages whose names of months and days are read.
TAGS = {
    "en-US": "409", "en-GB": "809", "ko-KR": "412", "ja-JP": "411", "zh-CN": "804", "zh-TW": "404", "zh-HK": "C04", "de-DE": "407", "de-AT": "C07", "de-CH": "807", "fr-FR": "40C", "fr-CA": "C0C",
    "es-ES": "C0A", "es-ES-trad": "40A", "es-MX": "80A", "it-IT": "410", "pt-BR": "416", "pt-PT": "816", "nl-NL": "413", "nl-BE": "813", "ru-RU": "419", "uk-UA": "422", "be-BY": "423",
    "pl-PL": "415", "cs-CZ": "405", "sk-SK": "41B", "sl-SI": "424", "hr-HR": "41A", "sr-Latn": "81A", "sr-Cyrl": "C1A", "bg-BG": "402", "ro-RO": "418", "hu-HU": "40E", "el-GR": "408",
    "tr-TR": "41F", "sv-SE": "41D", "da-DK": "406", "nb-NO": "414", "nn-NO": "814", "fi-FI": "40B", "is-IS": "40F", "et-EE": "425", "lv-LV": "426", "lt-LT": "427", "ca-ES": "403", "eu-ES": "42D",
    "gl-ES": "456", "ar-SA": "401", "ar-EG": "C01", "ar-AE": "3801", "he-IL": "40D", "fa-IR": "429", "ur-PK": "420", "hi-IN": "439", "bn-IN": "445", "ta-IN": "449", "te-IN": "44A", "mr-IN": "44E",
    "th-TH": "41E", "vi-VN": "42A", "id-ID": "421", "ms-MY": "43E", "kk-KZ": "43F", "ka-GE": "437", "hy-AM": "42B", "az-Latn": "42C", "uz-Latn": "443", "mk-MK": "42F", "sq-AL": "41C", "mt-MT": "43A",
    "af-ZA": "436", "sw-KE": "441", "km-KH": "453", "lo-LA": "454", "mn-MN": "450", "ne-NP": "461", "si-LK": "45B",
}
NAMES = 'mmm"|"mmmm"|"mmmmm"|"ddd"|"dddd"|"h AM/PM'
WITH_DAY = 'd mmmm"|"d mmm'
# Languages that may write the name of a month otherwise beside its day.
INFLECTED = ("ru-RU", "uk-UA", "be-BY", "pl-PL", "cs-CZ", "sk-SK", "sl-SI", "hr-HR", "sr-Latn", "sr-Cyrl", "bg-BG", "el-GR", "fi-FI", "lt-LT", "lv-LV", "ca-ES", "hy-AM", "ka-GE", "kk-KZ", "mk-MK", "eu-ES", "mn-MN")

GROUPS = (
    ("currency", (
        "[$€-407]#,##0.00", "#,##0.00\\ [$€-407]", "[$₩-412]#,##0", "[$USD]\\ 0", "[$-409]0.0", "[$-407]#,##0.00", "[$-40C]#,##0.00", "[$-419]#,##0.00", "[$$-409]0", "[$¥-411]0", "[$₽-419]0", "[$kr.-406] 0", "[$€-x-euro2]0",
        "[$]0", "[$-]0", "[$-0]0", "[$x]0", "[$a-b-409]0", "[$-409]", "0[$ kg]", "0[$ kg-409]", "[$-409]General", "[$€-2] #,##0", '[$"a"-409]0', "[$;-409]0", "[$\\a-409]0", "[$£-809]#,##0.00;[Red]-[$£-809]#,##0.00",
        "[$-en-US]0.0", "[$-de-DE]#,##0.00", "[$-ko-KR]0", "[$€-de-DE]0", "[$-FFFFFFFF]0", "[$-100000409]0", "[$-409][$-412]0",
    ), ("1234.567", "-5", "0")),
    ("numerals", (
        "[$-2000401]0", "[$-2000401]#,##0.00", "[$-3000429]0", "[$-D00041E]0", "[$-4000439]0", "[$-5000445]0", "[$-6000446]0", "[$-9000449]0", "[$-1000409]0", "[$-F000804]0", "[$-10000804]0", "[$-1B000411]0",
        "[$-1C000411]0", "[$-1D000411]0", "[$-1E000412]0", "[$-D000409]0.0%", "[$-2000401]General", "[$-2010401]d/mm/yyyy", "[$-107041E]d mmm yy", "[$-D07041E]d mmm yy", "[$-1010409]d mmm yyyy",
        "[$-1020404]e", "[$-1030411]ge.m.d", "[$-1050412]yyyy", "[$-1060401]d/m/yyyy", "[$-2060401]d/m/yyyy", "[$-1070000]d/mm/yyyy", "[$-1080000]d/m/yyyy", "[$-10B0000]d/m/yyyy", "[$-1170000]d/m/yyyy", "[$-20B0000]d/m/yyyy",
        "t0", "t#,##0.00", "t0.00E+00", "[$-41E]t0", "[$-41E]d/m/bb", "[$-41E]d mmmm bbbb", "[$-41E]yyyy", "[$-41E]d mmm yy",
    ), ("1234.567", "45356.37855613426")),
    ("east", (
        "[DBNum1]0", "[DBNum2]0", "[DBNum3]0", "[DBNum4]0", "[DBNum1]General", "[DBNum2]General", "[DBNum3]General", "[DBNum4]General", "[DBNum1]#,##0.00", "[dbnum1]0", "[DBNum1][$-411]General", "[DBNum1][$-804]General", "[DBNum1][$-404]General",
        "[DBNum1][$-412]General", "[DBNum2][$-411]General", "[DBNum2][$-804]General", "[DBNum2][$-404]General", "[DBNum2][$-412]General", "[DBNum3][$-411]General", "[DBNum3][$-804]General", "[DBNum3][$-404]General", "[DBNum3][$-412]General",
        "[DBNum4][$-411]General", "[DBNum4][$-804]General", "[DBNum4][$-404]General", "[DBNum4][$-412]General", "[$-411][DBNum1]0", "[DBNum1][$-411]0", "[DBNum1][$-804]0.00", "[DBNum2][$-804]0%", "[DBNum1][$-411]#,##0", "[DBNum2][$-804]\"人民币\"0\"元\"",
    ), ("0", "5", "10", "12", "20", "105", "1234.567", "10000", "12345678", "100000000", "-12", "2024")),
    ("east-dates", (
        '[DBNum1][$-411]yyyy"年"m"月"d"日"', '[DBNum1][$-804]yyyy"年"m"月"d"日"', '[DBNum1][$-404]yyyy"年"m"月"d"日"', '[DBNum1][$-412]yyyy"년" m"월" d"일"', '[DBNum1][$-411]e"年"', "[DBNum1][$-411]h:mm", "[DBNum2][$-804]yyyy", "[DBNum3][$-411]d",
        '[$-411]ggge"年"m"月"d"日"', "[$-411]gge", "[$-411]ge", "[$-411]gggee", "[$-411]e", "[$-411]ee", "[$-411]g", "[$-411]gg", "[$-411]ggg", "[$-411]r", "[$-411]rr", "[$-411]ge\\.m\\.d;@", "[$-404]e/m/d", '[$-404]ggge"年"', "[$-404]e", "[$-404]ee", "[$-404]g",
        "[$-404]gg", "[$-404]ggg", "[$-412]e", "[$-412]ggg", "[$-804]e", "[$-804]g", "[$-409]e", "[$-409]g", "[$-804]aaaa", "[$-804]aaa", "[$-412]aaaa", "[$-412]aaa", "[$-411]aaaa", "[$-411]aaa", "[$-404]aaaa", "[$-404]aaa", "[$-409]aaaa", "[$-407]aaaa",
        '[$-804]上午/下午h"时"mm"分"', '[$-404]上午/下午hh"時"mm"分"', '[$-412]AM/PM h"시" mm"분"', "[$-411]AM/PM h:mm", "[$-412]yyyy", "[$-804]yyyy", "[$-411]yyyy", "[$-404]yyyy", '[$-412]yyyy"년" m"월" d"일" dddd',
    ), ("45356.37855613426", "45255.90669675926", "32515", "32516", "9855", "9856", "4594", "4595", "43585", "43586")),
    ("system", (
        "[$-F800]dddd\\,\\ mmmm\\ dd\\,\\ yyyy", "[$-F400]h:mm:ss\\ AM/PM", "[$-F800]", "[$-F400]", "[$-F800]0", "[$-x-sysdate]dddd, mmmm dd, yyyy", "[$-x-systime]h:mm:ss AM/PM", "[$-FC19]d mmmm yyyy\\ \\г\\.;@", "[$-FC19]mmmm yyyy",
        "[$-F419]d mmmm yyyy", "[$-FC22]d mmmm yyyy", "[$-1009]d/m/yyyy", "[$-409]m/d/yyyy", "[$-407]m/d/yyyy", "[$-407]d/m/yyyy", "[$-412]m/d/yyyy", "[$-407]h:mm", "[$-40B]h:mm", "[$-409]m/d/yy h:mm AM/PM;@", "[$-409]mmmm d, yyyy;@", "[$-409]d-mmm-yy;@",
        "[$-409]mmmmm;@", "[$-409]mmmmm-yy;@", "[$-en-US]mmmm d, yyyy;@", "[$-de-DE]d. mmmm yyyy", "[$-ko-KR]mmmm", "[$-zh-CN]mmmm", "[$-0]mmmm", "[$-9]mmmm", "[$-7]mmmm", "[$-12]mmmm", "[$-2C09]mmmm", "[$-1000]mmmm", "[$-ABC]mmmm",
    ), ("45356.37855613426", "45255.90669675926")),
)

# Codes in labels whose words state each language, and none.
SPOKEN = (
    'dddd"|"mmmm"|"mmm"|"mmmmm"|"h AM/PM', "m/d/yyyy", "#,##0.00", "aaaa", "[$-F800]dddd, mmmm dd, yyyy", "[$-F400]h:mm:ss AM/PM", "[DBNum1]General", "ggge", "0.0%", "h:mm:ss", "bbbb", "[$-409]mmmm", "[Red]0", "e",
)
LANGUAGES = ("ko-KR", "ja-JP", "zh-CN", "zh-TW", "de-DE", "fr-FR", "ru-RU", "th-TH", "ar-SA", None)
# Codes a Korean label writes, beside the same in an English one.
KOREAN = (
    "General", "#,##0", "#,##0.00", '#,##0"원"', "₩#,##0", "[$₩-412]#,##0", '0.0"억"', "0%", "m/d/yyyy", "yyyy-mm-dd", 'yyyy"년" m"월" d"일"', 'm"월" d"일"', 'yyyy"年" m"月" d"日"', "yy.mm.dd", "mmm-yy", "mmmm", "dddd", "ddd", "aaa", "aaaa", "h:mm AM/PM", "AM/PM h:mm",
    'h"시" mm"분"', "[$-412]AM/PM h:mm", "[$-409]h:mm AM/PM;@", '_-* #,##0_-;-* #,##0_-;_-* "-"_-;_-@_-', '_-"₩"* #,##0_-', "[h]:mm:ss", "m/d/yyyy h:mm", "[$-F800]dddd, mmmm dd, yyyy", "[$-F400]h:mm:ss AM/PM", "e", "ggge", "b", "bbbb", "[DBNum4]General", "[DBNum1]General", "@", "0.0E+0", "# ?/?",
)
