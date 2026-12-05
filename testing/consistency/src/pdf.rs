//! The `render-pdf` stage hashes the document without the bytes that do not follow from what it
//! draws: the value of the `/Producer` string, which names the workspace version, and the
//! cross-reference table with the `startxref` offset, which are byte positions of the objects and
//! so are given by the rest of the file. A release that moves only the version leaves the hash
//! where it was; a change to any object (a page's content, a font, an image, the outline, the
//! catalog, the info dictionary's other entries) moves it. The PDF the product writes keeps its
//! producer; only this hash leaves it out.

const PRODUCER: &[u8] = b"/Producer (";
const XREF: &[u8] = b"\nxref\n";
const TRAILER: &[u8] = b"trailer";
const STARTXREF: &[u8] = b"startxref";

/// The bytes of `pdf` the `render-pdf` hash is taken over: the file with the `/Producer` value
/// emptied, the cross-reference table removed and the file cut after `startxref`. A file without
/// one of these parts keeps the bytes that part would have changed.
pub fn drawing_bytes(pdf: &[u8]) -> Vec<u8> {
    let mut out = without_producer_value(pdf);
    if let Some(xref) = rfind(&out, XREF)
        && let Some(trailer) = find_from(&out, TRAILER, xref)
    {
        // Keep the newline before `xref`, drop the table up to `trailer`.
        out.drain(xref + 1..trailer);
    }
    if let Some(start) = rfind(&out, STARTXREF) {
        out.truncate(start + STARTXREF.len());
    }
    out
}

/// `pdf` with the literal string after the first `/Producer` emptied, its escapes and balanced
/// parentheses read as PDF literal strings are.
fn without_producer_value(pdf: &[u8]) -> Vec<u8> {
    let Some(at) = find_from(pdf, PRODUCER, 0) else {
        return pdf.to_vec();
    };
    let start = at + PRODUCER.len();
    let mut depth = 1usize;
    let mut i = start;
    while i < pdf.len() {
        match pdf[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let mut out = Vec::with_capacity(pdf.len());
                    out.extend_from_slice(&pdf[..start]);
                    out.extend_from_slice(&pdf[i..]);
                    return out;
                }
            }
            _ => {}
        }
        i += 1;
    }
    // An unterminated string is not a producer this hash can leave out.
    pdf.to_vec()
}

fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::drawing_bytes;

    #[test]
    fn an_escaped_parenthesis_stays_inside_the_producer() {
        let a = drawing_bytes(b"<< /Producer (a\\) b (c)) /X 1 >>");
        assert_eq!(a, b"<< /Producer () /X 1 >>");
    }

    #[test]
    fn a_file_without_the_parts_keeps_its_bytes() {
        assert_eq!(
            drawing_bytes(b"%PDF-1.7\n1 0 obj\n<< >>\nendobj\n"),
            b"%PDF-1.7\n1 0 obj\n<< >>\nendobj\n"
        );
    }
}
