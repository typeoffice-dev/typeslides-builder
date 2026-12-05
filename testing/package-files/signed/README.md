# Signed packages

`hello-world-signed.pptx` is Apache POI's `test-data/xmldsign/hello-world-signed.pptx` (commit
`062f4c8acbe1fc631efeff226eebe5eb5fed95de`, Apache-2.0): a presentation with one package signature
(`_xmlsignatures/sig1.xml`) that signs every part but the document properties, the thumbnail, the
presentation and view properties. `crates/typeslides-pptx/tests/signature.rs` writes edits over it.
It stays out of `testing/corpus`, whose round trip writes every deck again and would drop the
signature by design.
