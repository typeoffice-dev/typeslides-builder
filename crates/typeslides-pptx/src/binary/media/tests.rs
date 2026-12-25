use super::Media;
use crate::binary::record::{Record, kind};
use crate::binary::sounds::Sounds;
use crate::binary::test_records::{atom, container, record, string, words};
use crate::binary::unread::Left;
use crate::binary::xml::Rels;

/// The media atom that gives what holds it the number `id`.
fn numbered(id: u32) -> Vec<u8> {
    atom(kind::EX_MEDIA_ATOM, &words(&[id, 0]))
}

#[test]
fn a_film_or_a_sound_plays_from_where_the_presentation_says_it_stands() {
    let film = |id, file| container(kind::EX_VIDEO, &[numbered(id), string(0, file)]);
    let held = |id: u32, sound: u32| {
        container(
            kind::EX_WAV_EMBEDDED,
            &[
                numbered(id),
                record(0, 1, kind::EX_WAV_EMBEDDED_ATOM, &words(&[sound, 0])),
            ],
        )
    };
    let bytes = container(
        kind::DOCUMENT,
        &[
            container(
                kind::SOUND_COLLECTION,
                &[container(
                    kind::SOUND,
                    &[
                        string(0, "bell.wav"),
                        string(2, "7"),
                        atom(kind::SOUND_DATA, b"RIFF"),
                    ],
                )],
            ),
            container(
                kind::EX_OBJ_LIST,
                &[
                    container(kind::EX_AVI_MOVIE, &[film(1, "C:\\my films\\trip.avi")]),
                    container(
                        kind::EX_MIDI_AUDIO,
                        &[numbered(2), string(0, "\\\\music\\tune.mid")],
                    ),
                    held(3, 7),
                    container(
                        kind::EX_CD_AUDIO,
                        &[
                            numbered(4),
                            atom(kind::EX_CD_AUDIO_ATOM, &[2, 0, 5, 9, 3, 1, 5, 0]),
                        ],
                    ),
                    // A sound the presentation does not hold, a film without a file, one whose
                    // number another has, and one cut off.
                    held(5, 8),
                    container(kind::EX_MCI_MOVIE, &[film(6, "")]),
                    film(6, "C:\\other.avi"),
                    container(kind::EX_CD_AUDIO, &[numbered(8)]),
                    container(kind::EX_VIDEO, &[]),
                ],
            ),
        ],
    );
    let (doc, _) = Record::read(&bytes).unwrap();
    let (media, sounds) = (Media::read(&doc), Sounds::read(&doc));
    let mut rels = Rels::default();
    let mut element = |id| media.element(id, &sounds, &mut rels);
    let written = |xml: &str| Some(Ok(xml.to_string()));
    assert_eq!(element(1), written("<a:videoFile r:link=\"rId1\"/>"));
    assert_eq!(element(2), written("<a:audioFile r:link=\"rId2\"/>"));
    assert_eq!(
        element(3),
        written("<a:wavAudioFile r:embed=\"rId3\" name=\"bell.wav\"/>")
    );
    assert_eq!(
        element(4),
        written(
            "<a:audioCd><a:st track=\"2\" time=\"5\"/><a:end track=\"3\" time=\"65\"/></a:audioCd>"
        )
    );
    assert_eq!(element(5), Some(Err(Left::Sound)));
    assert_eq!(element(6), Some(Err(Left::Movie)));
    assert_eq!(element(8), Some(Err(Left::Sound)));
    assert_eq!(element(9), None);
    let xml = rels.xml();
    assert!(xml.contains("Target=\"file:///C:/my%20films/trip.avi\" TargetMode=\"External\""));
    assert!(xml.contains("Target=\"file://music/tune.mid\" TargetMode=\"External\""));
}
