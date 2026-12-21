use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use converter_core::{MetadataSelection, inspect_png_text, preserve_selected_png_text};

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[test]
fn selected_comfy_png_metadata_survives_in_finished_output() {
    let directory = test_directory();
    let source = directory.join("source.png");
    let output = directory.join("output.png");
    let prompt = br#"{"3":{"class_type":"KSampler"}}"#;
    let workflow = br#"{"nodes":[{"id":3,"type":"KSampler"}]}"#;
    fs::write(&source, png(&[("prompt", prompt), ("workflow", workflow)])).unwrap();
    fs::write(&output, png(&[])).unwrap();

    preserve_selected_png_text(
        &source,
        &output,
        MetadataSelection {
            prompt: true,
            workflow: true,
            ..MetadataSelection::default()
        },
    )
    .unwrap();

    let finished = inspect_png_text(&output, &["prompt", "workflow"]).unwrap();
    assert_eq!(text_payload(&finished["prompt"]), prompt);
    assert_eq!(text_payload(&finished["workflow"]), workflow);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn unselected_png_metadata_is_not_copied_to_finished_output() {
    let directory = test_directory();
    let source = directory.join("source.png");
    let output = directory.join("output.png");
    fs::write(&source, png(&[("parameters", b"steps: 20")])).unwrap();
    fs::write(&output, png(&[])).unwrap();

    preserve_selected_png_text(&source, &output, MetadataSelection::default()).unwrap();

    assert!(
        inspect_png_text(&output, &["parameters"])
            .unwrap()
            .is_empty()
    );
    fs::remove_dir_all(directory).unwrap();
}

fn test_directory() -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "converter-core-metadata-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn png(text: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend(1_u32.to_be_bytes());
    ihdr.extend(1_u32.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    append_chunk(&mut bytes, b"IHDR", &ihdr);
    for (keyword, value) in text {
        let mut payload = keyword.as_bytes().to_vec();
        payload.push(0);
        payload.extend_from_slice(value);
        append_chunk(&mut bytes, b"tEXt", &payload);
    }
    append_chunk(&mut bytes, b"IDAT", &[]);
    append_chunk(&mut bytes, b"IEND", &[]);
    bytes
}

fn append_chunk(output: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    output.extend((payload.len() as u32).to_be_bytes());
    output.extend(kind);
    output.extend(payload);
    let mut crc_data = kind.to_vec();
    crc_data.extend(payload);
    output.extend(crc32(&crc_data).to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn text_payload(chunk: &[u8]) -> &[u8] {
    let length = u32::from_be_bytes(chunk[..4].try_into().unwrap()) as usize;
    let payload = &chunk[8..8 + length];
    let separator = payload.iter().position(|byte| *byte == 0).unwrap();
    &payload[separator + 1..]
}
