use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MetadataSelection {
    pub icc: bool,
    pub exif: bool,
    pub xmp: bool,
    pub parameters: bool,
    pub prompt: bool,
    pub workflow: bool,
}

impl MetadataSelection {
    pub fn text_keywords(self) -> [(&'static str, bool); 3] {
        [
            ("parameters", self.parameters),
            ("prompt", self.prompt),
            ("workflow", self.workflow),
        ]
    }

    pub fn magick_removal_arguments(self) -> Vec<OsString> {
        let mut arguments = Vec::new();
        for (profile, enabled) in [("icc", self.icc), ("exif", self.exif), ("xmp", self.xmp)] {
            if !enabled {
                arguments.extend([OsString::from("+profile"), OsString::from(profile)]);
            }
        }
        for (property, enabled) in self.text_keywords() {
            if !enabled {
                arguments.extend([OsString::from("+set"), OsString::from(property)]);
            }
        }
        arguments
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngTextPreservation {
    pub keyword: String,
    pub found: bool,
}

pub fn extract_jpeg_xmp(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let data = fs::read(path)?;
    if data.len() < 2 || data[..2] != [0xff, 0xd8] {
        return Ok(None);
    }

    const XMP_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
    let mut offset = 2;
    while offset + 4 <= data.len() {
        if data[offset] != 0xff {
            offset += 1;
            continue;
        }
        while offset < data.len() && data[offset] == 0xff {
            offset += 1;
        }
        if offset >= data.len() {
            break;
        }
        let marker = data[offset];
        offset += 1;
        if marker == 0xda || marker == 0xd9 {
            break;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if offset + 2 > data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "truncated JPEG segment",
            ));
        }
        let length = u16::from_be_bytes(data[offset..offset + 2].try_into().unwrap()) as usize;
        if length < 2 || offset + length > data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid JPEG segment length",
            ));
        }
        let payload = &data[offset + 2..offset + length];
        if marker == 0xe1 && payload.starts_with(XMP_HEADER) {
            return Ok(Some(payload[XMP_HEADER.len()..].to_vec()));
        }
        offset += length;
    }
    Ok(None)
}

pub fn preserve_selected_png_text(
    source_path: &Path,
    output_path: &Path,
    selection: MetadataSelection,
) -> io::Result<Vec<PngTextPreservation>> {
    preserve_selected_png_metadata(source_path, output_path, selection, None, None)
}

pub fn preserve_selected_png_metadata(
    source_path: &Path,
    output_path: &Path,
    selection: MetadataSelection,
    icc_profile: Option<&[u8]>,
    xmp_packet: Option<&[u8]>,
) -> io::Result<Vec<PngTextPreservation>> {
    let source = fs::read(source_path)?;
    let output = fs::read(output_path)?;
    let selected = selection
        .text_keywords()
        .into_iter()
        .filter_map(|(keyword, enabled)| enabled.then_some(keyword))
        .chain(selection.xmp.then_some("XML:com.adobe.xmp"))
        .collect::<Vec<_>>();
    let mut source_chunks = if source.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        png_text_chunks(&source, &selected)?
    } else {
        HashMap::new()
    };
    if selection.xmp
        && let Some(xmp_packet) = xmp_packet.filter(|packet| !packet.is_empty())
    {
        source_chunks.insert("XML:com.adobe.xmp".into(), standard_xmp_chunk(xmp_packet));
    }
    let icc_chunk = selection
        .icc
        .then(|| icc_profile.filter(|profile| !profile.is_empty()))
        .flatten()
        .map(standard_icc_chunk);
    let restore_standard_xmp = source_chunks.contains_key("XML:com.adobe.xmp");
    let mut result = Vec::new();
    for keyword in &selected {
        result.push(PngTextPreservation {
            keyword: (*keyword).to_owned(),
            found: source_chunks.contains_key(*keyword),
        });
    }
    if source_chunks.is_empty() && icc_chunk.is_none() {
        return Ok(result);
    }

    validate_png(&output)?;
    let mut rewritten = output[..8].to_vec();
    let mut offset = 8;
    let mut inserted = false;
    while offset < output.len() {
        let (chunk_end, chunk_type, keyword) = chunk_at(&output, offset)?;
        if !inserted && matches!(chunk_type, b"PLTE" | b"IDAT") {
            if let Some(chunk) = &icc_chunk {
                rewritten.extend_from_slice(chunk);
            }
            for selected_keyword in &selected {
                if let Some(chunk) = source_chunks.get(*selected_keyword) {
                    rewritten.extend_from_slice(chunk);
                }
            }
            inserted = true;
        }
        let remove = keyword.as_deref().is_some_and(|keyword| {
            selected.contains(&keyword)
                || restore_standard_xmp
                    && (keyword.eq_ignore_ascii_case("Raw profile type xmp")
                        || keyword
                            .get(..4)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("xmp:"))
                        || keyword
                            .get(..3)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("dc:")))
        });
        if !remove && !(icc_chunk.is_some() && chunk_type == b"iCCP") {
            rewritten.extend_from_slice(&output[offset..chunk_end]);
        }
        offset = chunk_end;
    }
    fs::write(output_path, rewritten)?;
    Ok(result)
}

fn standard_icc_chunk(icc_profile: &[u8]) -> Vec<u8> {
    let mut payload = b"ICC Profile\0\0".to_vec();
    payload.extend(zlib_stored(icc_profile));
    png_chunk(b"iCCP", &payload)
}

fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut output = vec![0x78, 0x01];
    for (index, block) in data.chunks(u16::MAX as usize).enumerate() {
        let final_block = index + 1 == data.len().div_ceil(u16::MAX as usize);
        output.push(u8::from(final_block));
        let length = block.len() as u16;
        output.extend(length.to_le_bytes());
        output.extend((!length).to_le_bytes());
        output.extend(block);
    }
    let mut first = 1_u32;
    let mut second = 0_u32;
    for byte in data {
        first = (first + u32::from(*byte)) % 65_521;
        second = (second + first) % 65_521;
    }
    output.extend(((second << 16) | first).to_be_bytes());
    output
}

fn standard_xmp_chunk(xmp_packet: &[u8]) -> Vec<u8> {
    let mut payload = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    payload.extend_from_slice(xmp_packet);
    png_chunk(b"iTXt", &payload)
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(payload.len() + 12);
    chunk.extend((payload.len() as u32).to_be_bytes());
    chunk.extend(kind);
    chunk.extend(payload);
    let mut crc_data = kind.to_vec();
    crc_data.extend(payload);
    chunk.extend(crc32(&crc_data).to_be_bytes());
    chunk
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

pub fn inspect_png_text(path: &Path, keywords: &[&str]) -> io::Result<HashMap<String, Vec<u8>>> {
    png_text_chunks(&fs::read(path)?, keywords)
}

pub fn png_has_icc_profile(path: &Path) -> io::Result<bool> {
    let data = fs::read(path)?;
    validate_png(&data)?;
    let mut offset = 8;
    while offset < data.len() {
        let (chunk_end, chunk_type, _) = chunk_at(&data, offset)?;
        if chunk_type == b"iCCP" {
            return Ok(true);
        }
        offset = chunk_end;
    }
    Ok(false)
}

fn png_text_chunks(data: &[u8], selected: &[&str]) -> io::Result<HashMap<String, Vec<u8>>> {
    validate_png(data)?;
    let mut chunks = HashMap::new();
    let mut offset = 8;
    while offset < data.len() {
        let (chunk_end, chunk_type, keyword) = chunk_at(data, offset)?;
        if matches!(chunk_type, b"tEXt" | b"zTXt" | b"iTXt")
            && let Some(keyword) = keyword
            && selected.contains(&keyword.as_str())
        {
            chunks.insert(keyword, data[offset..chunk_end].to_vec());
        }
        offset = chunk_end;
    }
    Ok(chunks)
}

fn validate_png(data: &[u8]) -> io::Result<()> {
    if data.len() < 8 || data[..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a PNG file"));
    }
    Ok(())
}

fn chunk_at(data: &[u8], offset: usize) -> io::Result<(usize, &[u8], Option<String>)> {
    if offset + 12 > data.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated PNG chunk",
        ));
    }
    let length = u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
    let end = offset
        .checked_add(12)
        .and_then(|value| value.checked_add(length))
        .filter(|end| *end <= data.len())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid PNG chunk length"))?;
    let chunk_type = &data[offset + 4..offset + 8];
    let keyword = if matches!(chunk_type, b"tEXt" | b"zTXt" | b"iTXt") {
        let payload = &data[offset + 8..offset + 8 + length];
        payload
            .iter()
            .position(|byte| *byte == 0)
            .map(|end| String::from_utf8_lossy(&payload[..end]).into_owned())
    } else {
        None
    };
    Ok((end, chunk_type, keyword))
}
