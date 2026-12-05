//! The pseudo random numbers and the values a mutation puts in a package.

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

pub(crate) const EXTREME: &[&str] = &[
    "0",
    "-1",
    "1",
    "2",
    "255",
    "256",
    "65535",
    "65536",
    "2147483647",
    "2147483648",
    "-2147483648",
    "-2147483649",
    "4294967295",
    "4294967296",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "18446744073709551615",
    "18446744073709551616",
    "99999999999999999999999999",
    "-99999999999999999999",
    "100000000",
    "1000000000000",
];

pub(crate) const STRINGY: &[&str] = &[
    "1e3",
    "1E400",
    "0x10",
    "+5",
    "5 ",
    " 5",
    "5.5",
    "-0",
    "NaN",
    "inf",
    "-inf",
    "1,5",
    "",
    "abc",
    "\u{663}",
    "\u{ff11}\u{ff12}",
    "1_000",
    "0.0000001",
    "1e-400",
    "--1",
    "5%",
    "50000%",
    "5pt",
    "rId1",
    "true",
    "false",
    "1e19",
    "-1e19",
    "18446744073709551616.5",
];

pub(crate) const IDS: &[&str] = &[
    "rId4294967295",
    "rId-1",
    "rId0",
    "rId",
    "rId99999999999999999999",
    "",
    "abc",
    "1",
    "0",
    "-1",
    "4294967296",
    "rId 1",
    "rId1 ",
    "RID1",
    "\u{1F600}",
    "../x",
    "a/b",
    "rId2147483648",
    "rId+1",
    "rId01",
];

pub(crate) const TARGETS: &[&str] = &[
    "",
    "../../../x",
    "/",
    "/ppt/presentation.xml",
    "../presentation.xml",
    "slide1.xml",
    "../slides/slide1.xml",
    "NUL",
    "#frag",
    "http://example.invalid/x",
    "../media/none.png",
    "..",
    "../..",
    "./",
    "a\\b",
    "%00",
    "../slideMasters/slideMaster1.xml",
    "../slideLayouts/slideLayout1.xml",
    "../charts/chart1.xml",
    "../embeddings/none.xlsx",
];

pub(crate) const ID_ATTRS: &[&str] = &[
    "id", "idx", "r:id", "r:embed", "r:link", "r:pict", "r:dm", "r:lo", "r:qs", "r:cs", "spid",
    "Id", "modelId", "srcId", "destId", "val", "r:blip", "ph",
];
