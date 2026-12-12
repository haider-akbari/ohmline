//! Early E³ record-writing groundwork.
//!
//! This module deliberately stops at the record-stream boundary. It can encode records using
//! the framing observed by `e3s::Db`, and it can create E³ UTF-16 string records, but it does not
//! encode the outer `.e3s` container or any project-object schema. Do not present its output as a
//! complete E³ project; a verified E³-generated template and open/save/reopen validation are still
//! required before enabling an export command.

use std::collections::{BTreeSet, HashMap};

const TYPE_STRING: u32 = 36;

#[derive(Clone, Debug)]
struct Record {
    id: u32,
    /// Record payload begins with the E³ type word; the next record field is schema-specific.
    payload: Vec<u8>,
}

/// Builds deterministic, uniquely identified E³ records and encodes the known record framing.
///
/// `type_word` is kept as a full `u32`: its low 16 bits are the record type, and some observed
/// records use the upper 16 bits for a subtype. `body` excludes that type word.
#[derive(Default)]
pub(crate) struct RecordBuilder {
    records: Vec<Record>,
    ids: BTreeSet<u32>,
    next_id: u32,
    strings: HashMap<String, u32>,
}

impl RecordBuilder {
    pub(crate) fn new() -> Self {
        Self { next_id: 1, ..Self::default() }
    }

    /// Add a record and return its allocated ID.
    pub(crate) fn add(&mut self, type_word: u32, body: &[u8]) -> Result<u32, String> {
        let id = self.allocate_id()?;
        self.add_with_id(id, type_word, body)?;
        Ok(id)
    }

    /// Add a record at a caller-supplied ID. IDs are nonzero and unique within this stream.
    pub(crate) fn add_with_id(&mut self, id: u32, type_word: u32, body: &[u8]) -> Result<(), String> {
        if id == 0 {
            return Err("E³ record ID zero is reserved".into());
        }
        if self.ids.contains(&id) {
            return Err(format!("duplicate E³ record ID {id}"));
        }
        let payload_len = 4usize.checked_add(body.len()).ok_or("E³ record is too large")?;
        if payload_len.checked_add(4).filter(|&n| n <= u32::MAX as usize).is_none() {
            return Err("E³ record is too large for its 32-bit length field".into());
        }

        let mut payload = Vec::with_capacity(payload_len);
        payload.extend_from_slice(&type_word.to_le_bytes());
        payload.extend_from_slice(body);
        self.ids.insert(id);
        self.records.push(Record { id, payload });
        if id >= self.next_id {
            self.next_id = id.checked_add(1).unwrap_or(1);
        }
        Ok(())
    }

    /// Intern a NUL-free string as an E³ type-36 UTF-16LE string record.
    pub(crate) fn string(&mut self, value: &str) -> Result<u32, String> {
        if value.contains('\0') {
            return Err("E³ string records cannot contain an embedded NUL".into());
        }
        if let Some(&id) = self.strings.get(value) {
            return Ok(id);
        }

        let mut body = Vec::with_capacity(value.len() + 2);
        for unit in value.encode_utf16() {
            body.extend_from_slice(&unit.to_le_bytes());
        }
        body.extend_from_slice(&0u16.to_le_bytes());
        let id = self.add(TYPE_STRING, &body)?;
        self.strings.insert(value.to_owned(), id);
        Ok(id)
    }

    /// Encode records as `[u32 length][u32 id][payload][zero padding]` entries.
    ///
    /// The length includes the ID and payload but excludes the length word and alignment padding,
    /// matching the reader's observed stream framing. This returns a record stream only—not a
    /// standalone `.e3s` file.
    pub(crate) fn encode_record_stream(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for record in &self.records {
            let record_len = 4usize.checked_add(record.payload.len()).ok_or("E³ record is too large")?;
            let record_len_u32 = u32::try_from(record_len).map_err(|_| "E³ record is too large for its 32-bit length field")?;
            out.extend_from_slice(&record_len_u32.to_le_bytes());
            out.extend_from_slice(&record.id.to_le_bytes());
            out.extend_from_slice(&record.payload);
            while out.len() % 4 != 0 {
                out.push(0);
            }
        }
        Ok(out)
    }

    fn allocate_id(&mut self) -> Result<u32, String> {
        let start = self.next_id.max(1);
        let mut id = start;
        loop {
            if !self.ids.contains(&id) {
                self.next_id = id.checked_add(1).unwrap_or(1);
                return Ok(id);
            }
            id = id.checked_add(1).unwrap_or(1);
            if id == start {
                return Err("no unused E³ record IDs remain".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RecordBuilder;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn record_framing_includes_id_and_payload_then_aligns_to_four_bytes() {
        let mut writer = RecordBuilder::new();
        writer.add_with_id(0x1122_3344, 0x0001_0006, &[0xAA]).unwrap();
        let bytes = writer.encode_record_stream().unwrap();
        assert_eq!(bytes.len(), 16);
        assert_eq!(u32_at(&bytes, 0), 9); // ID (4) + type word (4) + one body byte
        assert_eq!(u32_at(&bytes, 4), 0x1122_3344);
        assert_eq!(u32_at(&bytes, 8), 0x0001_0006);
        assert_eq!(&bytes[12..], &[0xAA, 0, 0, 0]);
    }

    #[test]
    fn strings_are_utf16_nul_terminated_and_interned() {
        let mut writer = RecordBuilder::new();
        let first = writer.string("E³ Ω 😀").unwrap();
        let again = writer.string("E³ Ω 😀").unwrap();
        assert_eq!(first, again);
        let empty = writer.string("").unwrap();
        assert_ne!(first, empty);

        let bytes = writer.encode_record_stream().unwrap();
        assert_eq!(u32_at(&bytes, 0), 4 + 4 + "E³ Ω 😀".encode_utf16().count() as u32 * 2 + 2);
        assert_eq!(u32_at(&bytes, 8), 36);
        assert_eq!(bytes[12], b'E');
        assert_eq!(bytes[13], 0);
        assert!(bytes.windows(2).any(|w| w == &[0, 0]));
    }

    #[test]
    fn rejects_zero_duplicate_ids_and_embedded_nuls() {
        let mut writer = RecordBuilder::new();
        assert!(writer.add_with_id(0, 6, &[]).is_err());
        writer.add_with_id(7, 6, &[]).unwrap();
        assert!(writer.add_with_id(7, 6, &[]).unwrap_err().contains("duplicate"));
        assert!(writer.string("bad\0text").unwrap_err().contains("NUL"));
    }

    #[test]
    fn generated_ids_are_stable_and_skip_explicit_ids() {
        let mut writer = RecordBuilder::new();
        writer.add_with_id(1, 6, &[]).unwrap();
        assert_eq!(writer.add(7, &[]).unwrap(), 2);
        assert_eq!(writer.add(8, &[]).unwrap(), 3);
    }

    #[test]
    fn record_stream_is_accepted_by_the_existing_reader() {
        let mut writer = RecordBuilder::new();
        writer.string("round-trip").unwrap();
        writer.add(0x0002_0024, &[]).unwrap();
        let stream = writer.encode_record_stream().unwrap();

        // This synthetic 16-byte stream header is only a reader test wrapper; it is not the E³
        // file header and must not be used to create a user-facing .e3s export.
        let mut file = vec![0u8; 0x1010 + stream.len()];
        file[0x1004..0x1008].copy_from_slice(&(stream.len() as u32).to_le_bytes());
        file[0x1010..].copy_from_slice(&stream);
        assert_eq!(crate::e3s::Db::parse(&file).unwrap().len(), 2);
    }
}
