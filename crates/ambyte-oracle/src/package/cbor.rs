//! This module owns a decoder for the canonical CBOR subset the retained package uses: unsigned integers,
//! byte strings, text strings, arrays and maps with text keys in canonical order (shorter keys first, then
//! bytewise), all of definite length and in shortest form.
//!
//! Anything else is an error. The input is untrusted bytes: no length is trusted before the bytes it counts
//! are known to exist, nothing is preallocated from a declared length, and nesting is limited.

#![deny(clippy::arithmetic_side_effects)]

/// The deepest nesting the decoder follows.
const MAX_DEPTH: u8 = 32;

/// A decoded item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cbor {
    /// An unsigned integer.
    Uint(u64),
    /// A byte string.
    Bytes(Vec<u8>),
    /// A text string.
    Text(String),
    /// An array.
    Array(Vec<Cbor>),
    /// A map with text keys, in encoded order.
    Map(Vec<(String, Cbor)>),
}

/// Why bytes are not in the supported canonical CBOR subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CborError {
    /// The input ends inside an item.
    Truncated,
    /// Bytes follow the one top-level item.
    TrailingBytes,
    /// An integer or length is not in its shortest form.
    NotShortest,
    /// A major type, simple value or indefinite length outside the subset, with its initial byte.
    Unsupported(u8),
    /// A text string is not UTF-8.
    InvalidText,
    /// A map key is not a text string.
    KeyNotText,
    /// A map has the same key twice.
    DuplicateKey,
    /// Nesting is deeper than the decoder follows.
    TooDeep,
    /// A map's keys are not in canonical order: shorter keys first, then bytewise.
    KeyOrder,
}

/// Decode exactly one item that spans the whole input.
pub(crate) fn decode(input: &[u8]) -> Result<Cbor, CborError> {
    let mut reader = Reader { rest: input };
    let item = reader.item(0)?;
    if reader.rest.is_empty() {
        Ok(item)
    } else {
        Err(CborError::TrailingBytes)
    }
}

/// TEST ONLY: encode an item in canonical form (shortest arguments, map keys in length-first byte order),
/// so a test can build a package variant whose enclosing lengths and digest are recomputed.
#[cfg(test)]
pub(crate) fn encode(item: &Cbor) -> Vec<u8> {
    encode_with(item, true)
}

/// TEST ONLY: encode an item with every map's keys in the order given, so a test can build a
/// noncanonical map.
#[cfg(test)]
pub(crate) fn encode_in_order(item: &Cbor) -> Vec<u8> {
    encode_with(item, false)
}

#[cfg(test)]
fn encode_with(item: &Cbor, sort: bool) -> Vec<u8> {
    fn head(out: &mut Vec<u8>, major: u8, value: u64) {
        let major = major << 5;
        match value {
            0..=23 => out.push(major | u8::try_from(value).expect("small")),
            24..=0xFF => out.extend([major | 0x18, u8::try_from(value).expect("byte")]),
            0x100..=0xFFFF => {
                out.push(major | 0x19);
                out.extend(u16::try_from(value).expect("half").to_be_bytes());
            }
            0x1_0000..=0xFFFF_FFFF => {
                out.push(major | 0x1A);
                out.extend(u32::try_from(value).expect("word").to_be_bytes());
            }
            _ => {
                out.push(major | 0x1B);
                out.extend(value.to_be_bytes());
            }
        }
    }
    fn length(items: usize) -> u64 {
        u64::try_from(items).expect("length")
    }
    fn item_into(out: &mut Vec<u8>, item: &Cbor, sort: bool) {
        match item {
            Cbor::Uint(value) => head(out, 0, *value),
            Cbor::Bytes(bytes) => {
                head(out, 2, length(bytes.len()));
                out.extend(bytes);
            }
            Cbor::Text(text) => {
                head(out, 3, length(text.len()));
                out.extend(text.as_bytes());
            }
            Cbor::Array(items) => {
                head(out, 4, length(items.len()));
                for inner in items {
                    item_into(out, inner, sort);
                }
            }
            Cbor::Map(entries) => {
                let mut sorted: Vec<&(String, Cbor)> = entries.iter().collect();
                if sort {
                    sorted.sort_by(|(a, _), (b, _)| {
                        (a.len(), a.as_bytes()).cmp(&(b.len(), b.as_bytes()))
                    });
                }
                head(out, 5, length(sorted.len()));
                for (key, value) in sorted {
                    item_into(out, &Cbor::Text(key.clone()), sort);
                    item_into(out, value, sort);
                }
            }
        }
    }
    let mut out = Vec::new();
    item_into(&mut out, item, sort);
    out
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], CborError> {
        let (head, tail) = self
            .rest
            .split_at_checked(count)
            .ok_or(CborError::Truncated)?;
        self.rest = tail;
        Ok(head)
    }

    /// The argument of an item head: its value and the shortest-form check.
    fn argument(&mut self, info: u8, initial: u8) -> Result<u64, CborError> {
        let (width, least): (usize, u64) = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => (1, 24),
            25 => (2, 0x100),
            26 => (4, 0x1_0000),
            27 => (8, 0x1_0000_0000),
            _ => return Err(CborError::Unsupported(initial)),
        };
        let value = self
            .take(width)?
            .iter()
            .fold(0_u64, |acc, byte| (acc << 8) | u64::from(*byte));
        if value < least {
            return Err(CborError::NotShortest);
        }
        Ok(value)
    }

    /// A declared byte length, as a count the remaining input can hold.
    fn length(&self, declared: u64) -> Result<usize, CborError> {
        usize::try_from(declared)
            .ok()
            .filter(|n| *n <= self.rest.len())
            .ok_or(CborError::Truncated)
    }

    fn text(&mut self, declared: u64) -> Result<String, CborError> {
        let bytes = self.take(self.length(declared)?)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| CborError::InvalidText)
    }

    fn item(&mut self, depth: u8) -> Result<Cbor, CborError> {
        if depth > MAX_DEPTH {
            return Err(CborError::TooDeep);
        }
        let initial = *self.take(1)?.first().ok_or(CborError::Truncated)?;
        let argument = self.argument(initial & 0x1F, initial)?;
        let deeper = depth.saturating_add(1);
        match initial >> 5 {
            0 => Ok(Cbor::Uint(argument)),
            2 => Ok(Cbor::Bytes(self.take(self.length(argument)?)?.to_vec())),
            3 => self.text(argument).map(Cbor::Text),
            4 => {
                // Every item is at least one byte, so a count above the remaining input is truncated.
                let count = self.length(argument)?;
                let mut items = Vec::new();
                for _ in 0..count {
                    items.push(self.item(deeper)?);
                }
                Ok(Cbor::Array(items))
            }
            5 => {
                let count = self.length(argument)?;
                let mut entries: Vec<(String, Cbor)> = Vec::new();
                for _ in 0..count {
                    let Cbor::Text(key) = self.item(deeper)? else {
                        return Err(CborError::KeyNotText);
                    };
                    if entries.iter().any(|(seen, _)| *seen == key) {
                        return Err(CborError::DuplicateKey);
                    }
                    // Canonical order: shorter keys first, then bytewise; this is the encoded keys' bytewise
                    // order, which the compiler's canonical decoder also requires.
                    if let Some((previous, _)) = entries.last() {
                        if (previous.len(), previous.as_bytes()) > (key.len(), key.as_bytes()) {
                            return Err(CborError::KeyOrder);
                        }
                    }
                    entries.push((key, self.item(deeper)?));
                }
                Ok(Cbor::Map(entries))
            }
            _ => Err(CborError::Unsupported(initial)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, Cbor, CborError};

    #[test]
    fn decodes_the_five_supported_kinds() {
        // {"a": [1, h'02', "t"]}
        let bytes = [0xA1, 0x61, b'a', 0x83, 0x01, 0x41, 0x02, 0x61, b't'];
        let items = vec![
            Cbor::Uint(1),
            Cbor::Bytes(vec![2]),
            Cbor::Text("t".to_owned()),
        ];
        assert_eq!(
            decode(&bytes),
            Ok(Cbor::Map(vec![("a".to_owned(), Cbor::Array(items))]))
        );
    }

    #[test]
    fn rejects_what_is_outside_the_subset() {
        let cases: [(&[u8], CborError); 11] = [
            (&[], CborError::Truncated),
            (&[0x01, 0x01], CborError::TrailingBytes),
            (&[0x18, 0x17], CborError::NotShortest),
            (&[0x19, 0x00, 0xFF], CborError::NotShortest),
            (&[0x20], CborError::Unsupported(0x20)),
            (&[0xF5], CborError::Unsupported(0xF5)),
            (&[0x9F, 0xFF], CborError::Unsupported(0x9F)),
            (&[0xA1, 0x01, 0x01], CborError::KeyNotText),
            (
                &[0xA2, 0x61, b'a', 0x01, 0x61, b'a', 0x02],
                CborError::DuplicateKey,
            ),
            // {"b": 0, "a": 0}: same length, bytewise out of order.
            (
                &[0xA2, 0x61, b'b', 0x00, 0x61, b'a', 0x00],
                CborError::KeyOrder,
            ),
            // {"aa": 0, "b": 0}: a longer key before a shorter one.
            (
                &[0xA2, 0x62, b'a', b'a', 0x00, 0x61, b'b', 0x00],
                CborError::KeyOrder,
            ),
        ];
        for (bytes, error) in cases {
            assert_eq!(decode(bytes), Err(error), "input {bytes:02x?}");
        }
    }

    #[test]
    fn rejects_lengths_beyond_the_input_without_allocating_them() {
        // A byte string, a text string and an array that each declare 2^64 - 1 items.
        for major in [0x5B_u8, 0x7B, 0x9B] {
            let mut bytes = vec![major];
            bytes.extend_from_slice(&[0xFF; 8]);
            assert_eq!(
                decode(&bytes),
                Err(CborError::Truncated),
                "major {major:02x}"
            );
        }
        assert_eq!(decode(&[0x62, 0xFF, 0xFE]), Err(CborError::InvalidText));
        assert_eq!(decode(&[0x81; 64]), Err(CborError::TooDeep));
    }
}
