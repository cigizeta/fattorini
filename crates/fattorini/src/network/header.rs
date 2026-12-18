//! The `.nnue` header of the simplified engine: the file names its own architecture, every key of
//! `Architecture`, so no tag and no table of shapes is needed to read it. The weights follow, in the
//! order the keys imply (the engine's step).
//!
//! After the magic, every field is a little-endian `u32`:
//!
//! | Field | Values |
//! |---|---|
//! | format version | `VERSION` |
//! | core | 0 psq, 1 halfk |
//! | king buckets | 0 for psq; 8, 10 or 32 for halfk |
//! | threats | 0 none, 1 typed |
//! | embedding_dim | positive |
//! | transform output | 0 screlu, 1 pairwise |
//! | hidden layers | their count, then each width |
//! | piece counts | 0 one head, 1 a head a piece-count set |
//!
//! Older files, versions 1 to 3, are the kinds and tags the simplification removed: refused, with the
//! version named.

use super::spec::{Architecture, Core, Head, TransformOutput};

/// Identifies the file at all, before anything is trusted about its contents.
pub const MAGIC: &[u8; 4] = b"FATT";

/// The format of every file this header begins.
pub const VERSION: u32 = 4;

/// The most hidden layers a header may name: a guard against reading garbage as a vast count, far
/// above any head this project trains.
const MAX_HIDDEN_LAYERS: u32 = 8;

/// `architecture` as a header, the bytes a `.nnue` file begins with.
pub fn write(architecture: &Architecture) -> Vec<u8> {
    let (core, buckets) = match architecture.core {
        Core::Psq => (0, 0),
        Core::Halfk(layout) => (1, layout.buckets() as u32),
    };
    let transform_output = match architecture.transform_output {
        TransformOutput::Screlu => 0,
        TransformOutput::Pairwise => 1,
    };
    let mut fields = vec![
        VERSION,
        core,
        buckets,
        u32::from(architecture.threats),
        architecture.embedding_dim as u32,
        transform_output,
        architecture.head.hidden.len() as u32,
    ];
    fields.extend(architecture.head.hidden.iter().map(|&width| width as u32));
    fields.push(u32::from(architecture.head.piece_counts));
    let mut bytes = MAGIC.to_vec();
    for field in fields {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    bytes
}

/// The architecture a file's `bytes` begin with, validated, and the header's length, where the
/// weights begin. An error naming what is wrong, never a panic: a file is whatever the caller named.
pub fn read(bytes: &[u8]) -> Result<(Architecture, usize), String> {
    if bytes.get(..MAGIC.len()) != Some(&MAGIC[..]) {
        return Err("not a Fattorini network file (bad magic)".to_string());
    }
    let mut at = MAGIC.len();
    let mut field = |name: &str| -> Result<u32, String> {
        let value = bytes.get(at..at + 4).ok_or_else(|| format!("the header ends before its {name}"))?;
        at += 4;
        Ok(u32::from_le_bytes(value.try_into().expect("four bytes")))
    };
    let version = field("format version")?;
    if version != VERSION {
        let who = if version < VERSION { "an older" } else { "a newer" };
        return Err(format!("format version {version}, written by {who} Fattorini; this build reads version {VERSION}"));
    }
    let core = match (field("core")?, field("king buckets")?) {
        (0, 0) => Core::Psq,
        (0, buckets) => return Err(format!("psq has no king buckets, not {buckets}")),
        (1, buckets) => Core::halfk(buckets as usize)?,
        (core, _) => return Err(format!("unknown core {core}: 0 psq, 1 halfk")),
    };
    let threats = match field("threats")? {
        0 => false,
        1 => true,
        other => return Err(format!("threats is 0 or 1, not {other}")),
    };
    let embedding_dim = field("embedding_dim")? as usize;
    let transform_output = match field("transform output")? {
        0 => TransformOutput::Screlu,
        1 => TransformOutput::Pairwise,
        other => return Err(format!("unknown transform output {other}: 0 screlu, 1 pairwise")),
    };
    let count = field("hidden layer count")?;
    if count > MAX_HIDDEN_LAYERS {
        return Err(format!("{count} hidden layers, more than the {MAX_HIDDEN_LAYERS} a header may name"));
    }
    let hidden = (0..count).map(|index| field(&format!("hidden layer {}", index + 1)).map(|width| width as usize)).collect::<Result<Vec<_>, _>>()?;
    let piece_counts = match field("piece counts")? {
        0 => false,
        1 => true,
        other => return Err(format!("piece counts is 0 or 1, not {other}")),
    };
    let architecture = Architecture { core, threats, embedding_dim, transform_output, head: Head { hidden, piece_counts } };
    architecture.validate()?;
    Ok((architecture, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn architecture(core: Core, threats: bool, embedding_dim: usize, transform_output: TransformOutput, hidden: Vec<usize>, piece_counts: bool) -> Architecture {
        Architecture { core, threats, embedding_dim, transform_output, head: Head { hidden, piece_counts } }
    }

    fn variants() -> Vec<Architecture> {
        let halfk = |buckets| Core::halfk(buckets).unwrap();
        vec![
            // lc0-psq-v1 and lc0-halfk-v1.
            architecture(Core::Psq, true, 256, TransformOutput::Screlu, Vec::new(), false),
            architecture(halfk(8), true, 512, TransformOutput::Screlu, vec![16, 32], false),
            architecture(halfk(10), false, 768, TransformOutput::Pairwise, vec![16, 32], true),
            architecture(halfk(32), true, 1024, TransformOutput::Screlu, vec![32], false),
            architecture(Core::Psq, false, 128, TransformOutput::Pairwise, Vec::new(), true),
        ]
    }

    #[test]
    fn every_architecture_reads_back_as_written_and_the_weights_begin_after_the_header() {
        for architecture in variants() {
            let mut bytes = write(&architecture);
            let length = bytes.len();
            bytes.extend_from_slice(&[0xAB; 16]);
            assert_eq!(read(&bytes), Ok((architecture.clone(), length)), "{}", architecture.notation());
        }
    }

    #[test]
    fn a_header_cut_anywhere_is_an_error_naming_the_missing_field() {
        let bytes = write(&variants()[1]);
        for length in 0..bytes.len() {
            let error = read(&bytes[..length]).unwrap_err();
            assert!(error.contains("magic") || error.contains("ends before"), "cut at {length}: {error}");
        }
    }

    #[test]
    fn older_and_newer_versions_are_refused_by_name() {
        for version in [1u32, 2, 3, 5] {
            let mut bytes = write(&variants()[0]);
            bytes[4..8].copy_from_slice(&version.to_le_bytes());
            let error = read(&bytes).unwrap_err();
            assert!(error.contains(&format!("format version {version}")) && error.contains("reads version 4"), "{error}");
            assert!(error.contains(if version < 4 { "older" } else { "newer" }), "{error}");
        }
        assert!(read(b"NOPE").unwrap_err().contains("magic"));
    }

    #[test]
    fn a_field_out_of_its_values_is_refused() {
        // Field indices after the magic: 0 version, 1 core, 2 buckets, 3 threats, 4 width, 5 output,
        // 6 hidden count.
        let refused = |field: usize, value: u32, expected: &str| {
            let mut bytes = write(&variants()[1]);
            let at = 4 + 4 * field;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            let error = read(&bytes).unwrap_err();
            assert!(error.contains(expected), "field {field} = {value}: {error}");
        };
        refused(1, 2, "unknown core");
        refused(2, 1, "8, 10 or 32");
        refused(3, 2, "threats is 0 or 1");
        refused(4, 0, "positive");
        refused(5, 7, "unknown transform output");
        refused(6, 1_000_000, "more than");
        let mut psq_with_buckets = write(&variants()[0]);
        psq_with_buckets[12..16].copy_from_slice(&8u32.to_le_bytes());
        assert!(read(&psq_with_buckets).unwrap_err().contains("psq has no king buckets"));
    }
}
