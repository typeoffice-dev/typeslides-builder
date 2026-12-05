//! Compound files (MS-CFB) written for tests, so a test owns the bytes it feeds the reader. A test
//! includes this file as a module (`#[path = "../../../testing/package-files/compound_file.rs"]`).
//!
//! The file is a valid compound file by the rules a reader applies without a mini stream: every
//! stream is padded to the mini stream cutoff and so lives in regular sectors, the header holds the
//! first 109 FAT sector numbers and DIFAT sectors hold the rest, and the members of the root storage
//! form a binary tree ordered by the name comparison MS-CFB gives (shorter names first, then by
//! upper case).

const FREE: u32 = 0xFFFF_FFFF;
const END_OF_CHAIN: u32 = 0xFFFF_FFFE;
const FAT_SECTOR: u32 = 0xFFFF_FFFD;
const DIFAT_SECTOR: u32 = 0xFFFF_FFFC;
const MINI_STREAM_CUTOFF: usize = 4096;
const ENTRY_LEN: usize = 128;
const HEADER_DIFAT: usize = 109;

/// A compound file whose root storage holds `members`, each a stream of the bytes given (zero
/// padded to 4096 when shorter). Sectors are `1 << shift` bytes: 9 writes a version 3 file, 12 a
/// version 4 one. The data of the streams comes first, then the directory, the FAT and the DIFAT
/// sectors.
pub fn compound_file(shift: u32, members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    assert!(shift == 9 || shift == 12, "a sector is 512 or 4096 bytes");
    let size = 1usize << shift;
    let per_sector = size / 4;
    let padded: Vec<Vec<u8>> = members
        .iter()
        .map(|(_, data)| {
            let mut data = data.clone();
            data.resize(data.len().max(MINI_STREAM_CUTOFF), 0);
            data
        })
        .collect();
    let data_sectors: Vec<usize> = padded.iter().map(|d| d.len().div_ceil(size)).collect();
    let directory_sectors = (members.len() + 1).div_ceil(size / ENTRY_LEN);
    let data_total: usize = data_sectors.iter().sum();
    // The FAT has an entry for every sector including its own, and the DIFAT holds the FAT
    // sectors the header cannot: both counts are found by growing them until they hold.
    let (mut fat_sectors, mut difat_sectors) = (0, 0);
    loop {
        let total = data_total + directory_sectors + fat_sectors + difat_sectors;
        let fat = total.div_ceil(per_sector);
        let difat = fat.saturating_sub(HEADER_DIFAT).div_ceil(per_sector - 1);
        if (fat, difat) == (fat_sectors, difat_sectors) {
            break;
        }
        (fat_sectors, difat_sectors) = (fat, difat);
    }
    let directory_start = data_total;
    let fat_start = directory_start + directory_sectors;
    let difat_start = fat_start + fat_sectors;
    let total = difat_start + difat_sectors;

    let mut fat = vec![FREE; fat_sectors * per_sector];
    let chain = |fat: &mut Vec<u32>, first: usize, count: usize| {
        for i in 0..count {
            fat[first + i] = if i + 1 == count {
                END_OF_CHAIN
            } else {
                u32::try_from(first + i + 1).expect("a sector number")
            };
        }
    };
    let mut starts = Vec::new();
    let mut next = 0;
    for count in &data_sectors {
        starts.push(next);
        chain(&mut fat, next, *count);
        next += count;
    }
    chain(&mut fat, directory_start, directory_sectors);
    for i in 0..fat_sectors {
        fat[fat_start + i] = FAT_SECTOR;
    }
    for i in 0..difat_sectors {
        fat[difat_start + i] = DIFAT_SECTOR;
    }

    // The members as a binary search tree over the order MS-CFB gives their names.
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|&i| {
        let name = members[i].0;
        (name.encode_utf16().count(), name.to_uppercase())
    });
    let mut left = vec![FREE; members.len()];
    let mut right = vec![FREE; members.len()];
    fn grow(order: &[usize], left: &mut [u32], right: &mut [u32]) -> u32 {
        if order.is_empty() {
            return FREE;
        }
        let middle = order.len() / 2;
        let node = order[middle];
        left[node] = grow(&order[..middle], left, right);
        right[node] = grow(&order[middle + 1..], left, right);
        u32::try_from(node + 1).expect("an entry number")
    }
    let tree_root = grow(&order, &mut left, &mut right);

    let mut directory = vec![0u8; directory_sectors * size];
    let mut entry = |index: usize, name: &str, kind: u8, links: [u32; 3], start: u32, len: u64| {
        let at = index * ENTRY_LEN;
        let units: Vec<u16> = name.encode_utf16().collect();
        assert!(units.len() <= 31, "a name is 31 units at most");
        for (i, unit) in units.iter().enumerate() {
            directory[at + 2 * i..at + 2 * i + 2].copy_from_slice(&unit.to_le_bytes());
        }
        let name_len = u16::try_from(2 * (units.len() + 1)).expect("a name length");
        directory[at + 0x40..at + 0x42].copy_from_slice(&name_len.to_le_bytes());
        directory[at + 0x42] = kind;
        directory[at + 0x43] = 1; // black
        directory[at + 0x44..at + 0x48].copy_from_slice(&links[0].to_le_bytes());
        directory[at + 0x48..at + 0x4C].copy_from_slice(&links[1].to_le_bytes());
        directory[at + 0x4C..at + 0x50].copy_from_slice(&links[2].to_le_bytes());
        directory[at + 0x74..at + 0x78].copy_from_slice(&start.to_le_bytes());
        directory[at + 0x78..at + 0x80].copy_from_slice(&len.to_le_bytes());
    };
    entry(0, "Root Entry", 5, [FREE, FREE, tree_root], END_OF_CHAIN, 0);
    for (i, (name, _)) in members.iter().enumerate() {
        let start = u32::try_from(starts[i]).expect("a sector number");
        entry(
            i + 1,
            name,
            2,
            [left[i], right[i], FREE],
            start,
            padded[i].len() as u64,
        );
    }
    // Entries past the last member are unallocated: zeros, with the links pointing at nothing.
    for index in members.len() + 1..directory_sectors * (size / ENTRY_LEN) {
        let at = index * ENTRY_LEN;
        directory[at + 0x44..at + 0x50].copy_from_slice(&[0xFF; 12]);
    }

    let header_len = size.max(512);
    let mut out = vec![0u8; header_len + total * size];
    let put32 = |out: &mut Vec<u8>, at: usize, value: u32| {
        out[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    out[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    out[0x18..0x1A].copy_from_slice(&0x003Eu16.to_le_bytes());
    let major: u16 = if shift == 9 { 3 } else { 4 };
    out[0x1A..0x1C].copy_from_slice(&major.to_le_bytes());
    out[0x1C..0x1E].copy_from_slice(&0xFFFEu16.to_le_bytes());
    out[0x1E..0x20].copy_from_slice(&u16::try_from(shift).expect("a shift").to_le_bytes());
    out[0x20..0x22].copy_from_slice(&6u16.to_le_bytes());
    let directory_count = if shift == 9 { 0 } else { directory_sectors };
    put32(
        &mut out,
        0x28,
        u32::try_from(directory_count).expect("a count"),
    );
    put32(&mut out, 0x2C, u32::try_from(fat_sectors).expect("a count"));
    put32(
        &mut out,
        0x30,
        u32::try_from(directory_start).expect("a sector"),
    );
    put32(&mut out, 0x38, MINI_STREAM_CUTOFF as u32);
    put32(&mut out, 0x3C, END_OF_CHAIN);
    put32(
        &mut out,
        0x44,
        if difat_sectors == 0 {
            END_OF_CHAIN
        } else {
            u32::try_from(difat_start).expect("a sector")
        },
    );
    put32(
        &mut out,
        0x48,
        u32::try_from(difat_sectors).expect("a count"),
    );
    for i in 0..HEADER_DIFAT {
        let value = if i < fat_sectors {
            u32::try_from(fat_start + i).expect("a sector")
        } else {
            FREE
        };
        put32(&mut out, 0x4C + 4 * i, value);
    }

    let sector_at = |n: usize| header_len + n * size;
    for (i, data) in padded.iter().enumerate() {
        let at = sector_at(starts[i]);
        out[at..at + data.len()].copy_from_slice(data);
    }
    out[sector_at(directory_start)..sector_at(directory_start) + directory.len()]
        .copy_from_slice(&directory);
    for (i, value) in fat.iter().enumerate() {
        put32(&mut out, sector_at(fat_start) + 4 * i, *value);
    }
    // DIFAT sector k holds the FAT sector numbers after the first 109 and 127 or 1023 at a time,
    // then the number of the next DIFAT sector.
    for k in 0..difat_sectors {
        let at = sector_at(difat_start + k);
        for j in 0..per_sector - 1 {
            let fat_index = HEADER_DIFAT + k * (per_sector - 1) + j;
            let value = if fat_index < fat_sectors {
                u32::try_from(fat_start + fat_index).expect("a sector")
            } else {
                FREE
            };
            put32(&mut out, at + 4 * j, value);
        }
        let link = if k + 1 < difat_sectors {
            u32::try_from(difat_start + k + 1).expect("a sector")
        } else {
            END_OF_CHAIN
        };
        put32(&mut out, at + 4 * (per_sector - 1), link);
    }
    out
}
