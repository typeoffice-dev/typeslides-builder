//! The question a refused read of a package asks before it is opened again: a password, another
//! password, whether to open a package that cannot be verified, or whether to repair it. Every
//! other refusal asks nothing.

use typecore_doc::DocError;
use typecore_package::{CryptoError, Question};
use typeslides_doc::DeckError;
use typeslides_pptx::PptxError;

fn read(error: PptxError) -> Option<Question> {
    DocError::from(DeckError::Read(error)).question()
}

#[test]
fn a_refused_read_asks_the_question_of_its_reason() {
    assert_eq!(read(PptxError::Encrypted), Some(Question::Password));
    assert_eq!(
        read(PptxError::Encryption(CryptoError::WrongPassword)),
        Some(Question::WrongPassword)
    );
    assert_eq!(
        read(PptxError::Encryption(CryptoError::Integrity)),
        Some(Question::Unverified)
    );
    assert_eq!(
        read(PptxError::NeedsRepair(Vec::new())),
        Some(Question::Repair)
    );
    assert_eq!(read(PptxError::OldFormat), None);
    assert_eq!(
        DocError::from(DeckError::Write(PptxError::Encrypted)).question(),
        None
    );
    assert_eq!(DocError::Model(Vec::new()).question(), None);
}
