//! A package encrypted with a password is a compound file, not a ZIP. Reading recognises it by
//! its members and refuses it as encrypted, and leaves every other file to the ZIP reader: a
//! compound file that holds no encrypted package (a binary `.ppt`) and a damaged one fail as a
//! ZIP does, and a ZIP is read.

use std::fs;
use std::path::Path;

use typeslides_pptx::{PptxError, read};

#[path = "../../../testing/package-files/compound_file.rs"]
mod compound_file;

use compound_file::compound_file;

/// The streams MS-OFFCRYPTO puts in the root storage: a version 4.4 `EncryptionInfo` header and
/// the size of the package followed by its encrypted bytes.
fn encryption_streams() -> [(&'static str, Vec<u8>); 2] {
    let mut info = vec![4, 0, 4, 0, 0x40, 0, 0, 0];
    info.resize(5000, 7);
    let mut package = 1234u64.to_le_bytes().to_vec();
    package.resize(9000, 9);
    [("EncryptionInfo", info), ("EncryptedPackage", package)]
}

fn encrypted(shift: u32) -> Vec<u8> {
    compound_file(shift, &encryption_streams())
}

fn is_encrypted(bytes: &[u8]) -> bool {
    matches!(read(bytes), Err(PptxError::Encrypted))
}

#[test]
fn an_encrypted_package_is_refused_with_an_error_that_names_encryption() {
    let error = read(&encrypted(9)).expect_err("a compound file is not a package");
    assert!(matches!(error, PptxError::Encrypted), "{error:?}");
    let message = error.to_string();
    assert!(message.starts_with("encrypted: "), "{message}");
    assert!(message.contains("password"), "{message}");
}

#[test]
fn a_version_4_file_with_4096_byte_sectors_is_recognised() {
    assert!(is_encrypted(&encrypted(12)));
}

#[test]
fn the_streams_are_found_wherever_the_directory_tree_puts_them() {
    // Names shorter than both sort before them and a longer one after, so the two streams sit
    // deep in the tree; 40 members make the directory span several sectors.
    for shift in [9, 12] {
        let mut members: Vec<(String, Vec<u8>)> = (0..40)
            .map(|i| (format!("m{i:02}"), vec![i as u8; 100]))
            .collect();
        members.push(("A-member-with-a-longer-name".into(), vec![1; 10]));
        let [info, package] = encryption_streams();
        members.insert(17, (info.0.into(), info.1));
        members.insert(3, (package.0.into(), package.1));
        let borrowed: Vec<(&str, Vec<u8>)> = members
            .iter()
            .map(|(n, d)| (n.as_str(), d.clone()))
            .collect();
        assert!(
            is_encrypted(&compound_file(shift, &borrowed)),
            "shift {shift}"
        );
    }
}

#[test]
fn a_fat_that_continues_in_difat_sectors_is_followed() {
    // 7.3 MB of sectors before the directory need 112 FAT sectors, three more than the header
    // lists, and the directory's sector is indexed by one of those three.
    let [info, package] = encryption_streams();
    let bytes = compound_file(9, &[("Filler", vec![0; 7_300_000]), info, package]);
    assert!(is_encrypted(&bytes));
}

#[test]
fn a_compound_file_without_both_encryption_streams_is_not_an_encrypted_package() {
    let [info, package] = encryption_streams();
    let files = [
        // A binary .ppt holds a PowerPoint Document stream and no encryption stream.
        compound_file(9, &[("PowerPoint Document", vec![1; 5000])]),
        compound_file(9, std::slice::from_ref(&info)),
        compound_file(9, std::slice::from_ref(&package)),
        // Names that only resemble the two.
        compound_file(
            9,
            &[
                ("EncryptionInfo2", info.1.clone()),
                ("EncryptedPackages", package.1.clone()),
            ],
        ),
        compound_file(9, &[]),
    ];
    for (i, bytes) in files.iter().enumerate() {
        let error = read(bytes).expect_err("not a ZIP");
        assert!(matches!(error, PptxError::Zip(_)), "file {i}: {error:?}");
    }
}

#[test]
fn eight_signature_bytes_alone_do_not_make_an_encrypted_package() {
    let mut header = vec![0u8; 512];
    header[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    for bytes in [&header[..8], &header[..]] {
        let error = read(bytes).expect_err("not a ZIP");
        assert!(matches!(error, PptxError::Zip(_)), "{error:?}");
    }
}

#[test]
fn a_damaged_compound_file_fails_without_panicking() {
    let file = encrypted(9);
    for length in 0..file.len() {
        assert!(read(&file[..length]).is_err(), "cut to {length}");
    }
    // Every byte of the header, the FAT sector and the directory sector, set to each extreme.
    let sectors_from = file.len() - 2 * 512;
    for at in (0..512).chain(sectors_from..file.len()) {
        for value in [0x00, 0x01, 0x80, 0xFF] {
            let mut damaged = file.clone();
            damaged[at] = value;
            assert!(read(&damaged).is_err(), "byte {at} set to {value:#x}");
        }
    }
}

#[test]
fn a_zip_package_is_read() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/content-parts.pptx");
    let package = read(&fs::read(path).unwrap()).expect("a ZIP package reads");
    assert!(!package.parts.is_empty());
}

#[test]
fn password_protected_decks_from_other_projects_are_refused_as_encrypted() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/refused");
    let mut count = 0;
    for entry in fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "pptx") {
            let error =
                read(&fs::read(&path).unwrap()).expect_err("an encrypted deck is not a package");
            assert!(
                matches!(error, PptxError::Encrypted),
                "{}: {error:?}",
                path.display()
            );
            count += 1;
        }
    }
    assert_eq!(count, 2);
}

fn refused(deck: &str) -> Vec<u8> {
    fs::read(Path::new("../../testing/corpus/refused").join(deck)).expect("the corpus deck")
}

#[test]
fn a_standard_encrypted_package_reads_with_its_password() {
    let bytes = refused("tika-protected-passtika.pptx");
    let package = typeslides_pptx::read_unlocked(
        &bytes,
        &Default::default(),
        &typecore_package::Unlocking::password("tika"),
    )
    .expect("the password opens the package");
    assert!(
        package
            .parts
            .iter()
            .any(|p| p.name == "ppt/presentation.xml")
    );
    typeslides_pptx::disassemble(&package).expect("the decrypted package is a deck");
}

#[test]
fn a_standard_encrypted_package_opens_without_asking_and_says_it_cannot_be_verified() {
    let bytes = refused("tika-protected-passtika.pptx");
    let unlocked = typeslides_pptx::unlock(&bytes, &typecore_package::Unlocking::password("tika"))
        .expect("standard encryption opens without open_unverified, as PowerPoint opens it");
    assert_eq!(
        unlocked.integrity,
        Some(typecore_package::Integrity::Unverifiable)
    );
    let package = typeslides_pptx::read_unlocked(
        &bytes,
        &Default::default(),
        &typecore_package::Unlocking::password("tika"),
    )
    .unwrap();
    assert!(
        package
            .findings
            .iter()
            .any(|f| f.part == "EncryptedPackage" && f.message.contains("cannot be verified")),
        "{:?}",
        package.findings
    );
}

#[test]
fn a_wrong_password_is_refused_as_wrong() {
    for deck in [
        "tika-protected-passtika.pptx",
        "shapecrawler-encrypted.pptx",
    ] {
        let error = typeslides_pptx::read_unlocked(
            &refused(deck),
            &Default::default(),
            &typecore_package::Unlocking::password("nope"),
        )
        .expect_err("a wrong password");
        assert!(
            matches!(
                error,
                PptxError::Encryption(typecore_package::CryptoError::WrongPassword)
            ),
            "{deck}: {error:?}"
        );
    }
}

#[test]
fn a_package_written_encrypted_reads_back_with_its_password() {
    let bytes = refused("tika-protected-passtika.pptx");
    let zip = typeslides_pptx::unlock(&bytes, &typecore_package::Unlocking::password("tika"))
        .unwrap()
        .zip
        .into_owned();
    let mut n = 1u8;
    let encrypted = typeslides_pptx::encrypt(&zip, "새 암호", &mut |b: &mut [u8]| {
        for x in b {
            n = n.wrapping_mul(13).wrapping_add(5);
            *x = n;
        }
    })
    .unwrap();
    assert!(is_encrypted(&encrypted));
    assert_eq!(
        typeslides_pptx::unlock(
            &encrypted,
            &typecore_package::Unlocking::password("새 암호")
        )
        .unwrap()
        .zip
        .as_ref(),
        zip.as_slice()
    );
}

/// `file` with the `dataIntegrity` element taken out of its agile descriptor.
fn without_integrity(file: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut compound = cfb::CompoundFile::open(Cursor::new(file.to_vec())).unwrap();
    let mut info = Vec::new();
    compound
        .open_stream("/EncryptionInfo")
        .unwrap()
        .read_to_end(&mut info)
        .unwrap();
    let xml = String::from_utf8(info[8..].to_vec()).unwrap();
    let at = xml.find("<dataIntegrity").unwrap();
    let end = at + xml[at..].find("/>").unwrap() + 2;
    let mut out = info[..8].to_vec();
    out.extend_from_slice(format!("{}{}", &xml[..at], &xml[end..]).as_bytes());
    compound
        .create_stream("/EncryptionInfo")
        .unwrap()
        .write_all(&out)
        .unwrap();
    compound.flush().unwrap();
    compound.into_inner().into_inner()
}

#[test]
fn a_package_without_its_integrity_check_opens_only_when_asked_and_says_so() {
    let zip = typeslides_pptx::unlock(
        &refused("tika-protected-passtika.pptx"),
        &typecore_package::Unlocking::password("tika"),
    )
    .unwrap()
    .zip
    .into_owned();
    let mut n = 3u8;
    let encrypted = typeslides_pptx::encrypt(&zip, "pw", &mut |b: &mut [u8]| {
        for x in b {
            n = n.wrapping_mul(17).wrapping_add(11);
            *x = n;
        }
    })
    .unwrap();
    let bare = without_integrity(&encrypted);
    let asked = typecore_package::Unlocking::password("pw");
    let error = typeslides_pptx::read_unlocked(&bare, &Default::default(), &asked)
        .expect_err("an unverified package is not opened unasked");
    assert!(
        matches!(
            error,
            PptxError::Encryption(typecore_package::CryptoError::Integrity)
        ),
        "{error:?}"
    );
    let opened = typeslides_pptx::read_unlocked(
        &bare,
        &Default::default(),
        &typecore_package::Unlocking {
            open_unverified: true,
            ..asked.clone()
        },
    )
    .expect("opened when asked");
    assert!(
        opened
            .findings
            .iter()
            .any(|f| f.part == "EncryptedPackage" && f.message.contains("integrity")),
        "{:?}",
        opened.findings
    );
    let verified = typeslides_pptx::read_unlocked(&encrypted, &Default::default(), &asked)
        .expect("a verified package opens");
    assert!(
        verified
            .findings
            .iter()
            .all(|f| f.part != "EncryptedPackage")
    );
    assert_eq!(
        typeslides_pptx::unlock(&encrypted, &asked)
            .unwrap()
            .integrity,
        Some(typecore_package::Integrity::Verified)
    );
}
