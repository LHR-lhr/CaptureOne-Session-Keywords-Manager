use crate::models::{keyword_entries, AppError, ErrorCode, KeywordEntry};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};

fn invalid_xml() -> AppError {
    AppError::new(ErrorCode::InvalidFormat)
}

pub fn parse_keywords(content: &str) -> Result<Vec<KeywordEntry>, AppError> {
    let mut reader = Reader::from_str(content);
    let mut depth = 0;
    let mut lists = 0;
    let mut seen_root = false;
    let mut names = Vec::new();
    loop {
        match reader.read_event().map_err(|_| invalid_xml())? {
            Event::Start(_) | Event::Empty(_) if depth == 0 && seen_root => {
                return Err(invalid_xml())
            }
            Event::Start(tag) => {
                seen_root = true;
                depth += 1;
                if tag.local_name().as_ref() == b"AL" {
                    lists += 1;
                }
                collect_keywords(&tag, lists, &mut names)?;
            }
            Event::Empty(tag) => {
                seen_root = true;
                collect_keywords(&tag, lists, &mut names)?;
            }
            Event::End(tag) => {
                if tag.local_name().as_ref() == b"AL" {
                    lists -= 1;
                }
                depth -= 1;
            }
            Event::Text(text) if depth == 0 && !text.iter().all(u8::is_ascii_whitespace) => {
                return Err(invalid_xml())
            }
            Event::Eof if depth == 0 && seen_root => return Ok(keyword_entries(names)),
            Event::Eof => return Err(invalid_xml()),
            _ => {}
        }
    }
}

fn collect_keywords(
    tag: &BytesStart<'_>,
    lists: usize,
    names: &mut Vec<(String, usize)>,
) -> Result<(), AppError> {
    if lists == 0 || tag.local_name().as_ref() != b"E" {
        return Ok(());
    }
    let mut is_keywords = false;
    let mut value = None;
    for attr in tag.attributes() {
        let attr = attr.map_err(|_| invalid_xml())?;
        match attr.key.local_name().as_ref() {
            b"K" => is_keywords = attr.value.as_ref() == b"Content_Keywords",
            b"V" => value = Some(attr),
            _ => {}
        }
    }
    if let Some(attr) = value.filter(|_| is_keywords) {
        let value = attr.unescape_value().map_err(|_| invalid_xml())?;
        for part in value.split(',') {
            let (name, order) = match part.trim().rsplit_once("||") {
                Some((name, order)) => (name, order.parse().unwrap_or(0)),
                None => (part, 0),
            };
            names.push((name.to_owned(), order));
        }
    }
    Ok(())
}
