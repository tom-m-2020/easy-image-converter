use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use converter_core::{
    MetadataSelection, extract_jpeg_xmp, inspect_png_text, png_has_icc_profile,
    preserve_selected_png_metadata, preserve_selected_png_text,
};

#[test]
fn standard_jpeg_app1_xmp_is_extracted_without_imagemagick() {
    let directory = test_directory();
    let source = directory.join("source.jpg");
    let packet = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/">test</x:xmpmeta>"#;
    let mut jpeg = vec![0xff, 0xd8];
    let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    payload.extend_from_slice(packet);
    jpeg.extend([0xff, 0xe1]);
    jpeg.extend(((payload.len() + 2) as u16).to_be_bytes());
    jpeg.extend(payload);
    jpeg.extend([0xff, 0xd9]);
    fs::write(&source, jpeg).unwrap();

    assert_eq!(
        extract_jpeg_xmp(&source).unwrap().as_deref(),
        Some(packet.as_slice())
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn jpeg_xmp_is_written_to_png_output() {
    let directory = test_directory();
    let source = directory.join("source.jpg");
    let output = directory.join("output.png");
    let packet = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/">test</x:xmpmeta>"#;
    fs::write(&source, [0xff, 0xd8, 0xff, 0xd9]).unwrap();
    fs::write(&output, png(&[])).unwrap();

    preserve_selected_png_metadata(
        &source,
        &output,
        MetadataSelection {
            xmp: true,
            ..MetadataSelection::default()
        },
        None,
        Some(packet),
    )
    .unwrap();

    let finished = inspect_png_text(&output, &["XML:com.adobe.xmp"]).unwrap();
    let mut expected = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    expected.extend_from_slice(packet);
    assert_eq!(finished["XML:com.adobe.xmp"], png_chunk(b"iTXt", &expected));
    fs::remove_dir_all(directory).unwrap();
}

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

#[test]
fn standard_png_xmp_chunk_replaces_magick_raw_profile_representation() {
    let directory = test_directory();
    let source = directory.join("source.png");
    let output = directory.join("output.png");
    let xmp = br#"<x:xmpmeta><dc:title>Example</dc:title></x:xmpmeta>"#;
    let mut standard_xmp = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    standard_xmp.extend_from_slice(xmp);
    fs::write(&source, png_with_chunks(&[(b"iTXt", &standard_xmp)])).unwrap();
    fs::write(
        &output,
        png_with_chunks(&[
            (b"zTXt", b"Raw profile type xmp\0\0rewritten"),
            (b"tEXt", b"dc:title\0Example"),
            (b"tEXt", b"xmp:CreateDate\x002026-12-21"),
        ]),
    )
    .unwrap();

    preserve_selected_png_text(
        &source,
        &output,
        MetadataSelection {
            xmp: true,
            ..MetadataSelection::default()
        },
    )
    .unwrap();

    let finished = inspect_png_text(
        &output,
        &[
            "XML:com.adobe.xmp",
            "Raw profile type xmp",
            "dc:title",
            "xmp:CreateDate",
        ],
    )
    .unwrap();
    assert_eq!(
        finished["XML:com.adobe.xmp"],
        png_chunk(b"iTXt", &standard_xmp)
    );
    assert!(!finished.contains_key("Raw profile type xmp"));
    assert!(!finished.contains_key("dc:title"));
    assert!(!finished.contains_key("xmp:CreateDate"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn extracted_xmp_is_written_as_xnview_compatible_itxt() {
    let directory = test_directory();
    let source = directory.join("source.png");
    let output = directory.join("output.png");
    let xmp = br#"<x:xmpmeta><dc:title>Extracted</dc:title></x:xmpmeta>"#;
    fs::write(&source, png(&[])).unwrap();
    fs::write(
        &output,
        png_with_chunks(&[(b"zTXt", b"Raw profile type xmp\0\0rewritten")]),
    )
    .unwrap();

    preserve_selected_png_metadata(
        &source,
        &output,
        MetadataSelection {
            xmp: true,
            ..MetadataSelection::default()
        },
        None,
        Some(xmp),
    )
    .unwrap();

    let finished =
        inspect_png_text(&output, &["XML:com.adobe.xmp", "Raw profile type xmp"]).unwrap();
    let mut expected = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    expected.extend_from_slice(xmp);
    assert_eq!(finished["XML:com.adobe.xmp"], png_chunk(b"iTXt", &expected));
    assert!(!finished.contains_key("Raw profile type xmp"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn extracted_icc_is_written_as_png_iccp() {
    let directory = test_directory();
    let source = directory.join("source.jpg");
    let output = directory.join("output.png");
    let profile = b"test ICC profile";
    fs::write(&source, [0xff, 0xd8, 0xff, 0xd9]).unwrap();
    fs::write(&output, png_with_chunks(&[(b"PLTE", &[0, 0, 0])])).unwrap();

    preserve_selected_png_metadata(
        &source,
        &output,
        MetadataSelection {
            icc: true,
            ..MetadataSelection::default()
        },
        Some(profile),
        None,
    )
    .unwrap();

    let bytes = fs::read(&output).unwrap();
    let chunk = find_chunk(&bytes, b"iCCP").expect("missing iCCP chunk");
    assert!(chunk.starts_with(b"ICC Profile\0\0\x78\x01"));
    assert!(chunk.windows(profile.len()).any(|value| value == profile));
    assert!(png_has_icc_profile(&output).unwrap());
    assert!(
        bytes.windows(4).position(|value| value == b"iCCP")
            < bytes.windows(4).position(|value| value == b"PLTE")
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
    let chunks = text
        .iter()
        .map(|(keyword, value)| {
            let mut payload = keyword.as_bytes().to_vec();
            payload.push(0);
            payload.extend_from_slice(value);
            (b"tEXt" as &[u8; 4], payload)
        })
        .collect::<Vec<_>>();
    let borrowed = chunks
        .iter()
        .map(|(kind, payload)| (*kind, payload.as_slice()))
        .collect::<Vec<_>>();
    png_with_chunks(&borrowed)
}

fn png_with_chunks(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend(1_u32.to_be_bytes());
    ihdr.extend(1_u32.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    append_chunk(&mut bytes, b"IHDR", &ihdr);
    for (kind, payload) in chunks {
        append_chunk(&mut bytes, kind, payload);
    }
    append_chunk(&mut bytes, b"IDAT", &[]);
    append_chunk(&mut bytes, b"IEND", &[]);
    bytes
}

fn find_chunk<'a>(png: &'a [u8], expected: &[u8; 4]) -> Option<&'a [u8]> {
    let mut offset = 8;
    while offset + 12 <= png.len() {
        let length = u32::from_be_bytes(png[offset..offset + 4].try_into().unwrap()) as usize;
        let end = offset + 12 + length;
        if end > png.len() {
            return None;
        }
        if &png[offset + 4..offset + 8] == expected {
            return Some(&png[offset + 8..offset + 8 + length]);
        }
        offset = end;
    }
    None
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    append_chunk(&mut chunk, kind, payload);
    chunk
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
