use super::{MAX_PARTS, Manifest, Part, QueueError, UploadPlan};

const VERSION: u8 = 1;
const RECORD_BYTES: usize = 40; // u64 big-endian length + SHA-256

impl UploadPlan {
    pub(crate) fn encode(&self) -> Vec<u8> {
        let parts = self.manifest().parts();
        let mut encoded = Vec::with_capacity(1 + parts.len() * RECORD_BYTES);
        encoded.push(VERSION);
        for part in parts {
            encoded.extend_from_slice(&part.bytes.to_be_bytes());
            encoded.extend_from_slice(&part.sha256);
        }
        encoded
    }

    pub(crate) fn decode(encoded: &[u8]) -> Result<Self, QueueError> {
        let Some((&VERSION, records)) = encoded.split_first() else {
            return Err(QueueError::CorruptState);
        };
        let (chunks, remainder) = records.as_chunks::<RECORD_BYTES>();
        if !remainder.is_empty() || chunks.len() > MAX_PARTS {
            return Err(QueueError::CorruptState);
        }
        let mut parts = Vec::with_capacity(chunks.len());
        let mut total = 0_u64;
        for chunk in chunks {
            let bytes = u64::from_be_bytes(
                chunk[..8]
                    .try_into()
                    .map_err(|_| QueueError::CorruptState)?,
            );
            let sha256 = chunk[8..]
                .try_into()
                .map_err(|_| QueueError::CorruptState)?;
            total = total.checked_add(bytes).ok_or(QueueError::CorruptState)?;
            parts.push(Part { bytes, sha256 });
        }
        if let Some((last, prefix)) = parts.split_last()
            && let Some(first) = prefix.first()
            && (last.bytes > first.bytes || prefix.iter().any(|part| part.bytes != first.bytes))
        {
            return Err(QueueError::CorruptState);
        }
        let manifest = Manifest::v1(parts, total).map_err(|_| QueueError::CorruptState)?;
        Ok(Self::from_manifest(manifest))
    }
}
