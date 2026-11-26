use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};

use roxmltree::Document;

pub const SAMPLE: &[u8] = include_bytes!("../books/die-verwandlung.epub");
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub struct Resource {
    pub media_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub path: String,
    pub fragment: Option<String>,
}

#[derive(Debug)]
pub struct Chapter {
    pub title: String,
    pub location: Location,
}

#[derive(Debug)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub resources: BTreeMap<String, Resource>,
    pub spine: Vec<String>,
    pub contents: Vec<Chapter>,
}

pub fn resolve(base: &str, reference: &str) -> Result<Location, String> {
    if reference.starts_with('/') || reference.contains([':', '\\', '?', '%']) {
        return Err(format!("Unsupported resource reference: {reference}"));
    }
    let (path, fragment) = reference.split_once('#').unwrap_or((reference, ""));
    let mut segments: Vec<&str> = base.split('/').collect();
    if !path.is_empty() {
        segments.pop();
        for segment in path.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop().ok_or("Resource escapes the EPUB root")?;
                }
                _ => segments.push(segment),
            }
        }
    }
    Ok(Location {
        path: segments.join("/"),
        fragment: (!fragment.is_empty()).then(|| fragment.to_owned()),
    })
}

fn text<'a>(document: &'a Document<'a>, name: &str) -> Result<&'a str, String> {
    document
        .descendants()
        .find(|node| node.has_tag_name(name))
        .and_then(|node| node.text())
        .ok_or_else(|| format!("EPUB is missing {name}"))
}

impl Book {
    pub fn from_epub(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("EPUB exceeds the prototype size limit".into());
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let mut files = BTreeMap::new();
        let mut total = 0;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_owned();
            if entry.enclosed_name().is_none()
                || name.contains(['\\', ':'])
                || name.split('/').any(|s| s == "..")
            {
                return Err("Unsafe EPUB archive path".into());
            }
            total += entry.size();
            if total > MAX_EXPANDED {
                return Err("Expanded EPUB exceeds the prototype size limit".into());
            }
            let mut data = Vec::new();
            entry
                .by_ref()
                .take(MAX_EXPANDED + 1)
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            if data.len() as u64 != entry.size() {
                return Err("Invalid EPUB resource size".into());
            }
            if files.insert(name, data).is_some() {
                return Err("Duplicate EPUB archive path".into());
            }
        }
        if files.get("mimetype").map(Vec::as_slice) != Some(b"application/epub+zip") {
            return Err("Expected a reflowable EPUB publication".into());
        }
        if files.contains_key("META-INF/encryption.xml") {
            return Err("Encrypted resources are not supported by this prototype".into());
        }
        let file_text = |name: &str| -> Result<&str, String> {
            std::str::from_utf8(
                files
                    .get(name)
                    .ok_or_else(|| format!("Missing EPUB resource: {name}"))?,
            )
            .map_err(|e| e.to_string())
        };
        let container =
            Document::parse(file_text("META-INF/container.xml")?).map_err(|e| e.to_string())?;
        let package_path = container
            .descendants()
            .find(|node| node.has_tag_name("rootfile"))
            .and_then(|node| node.attribute("full-path"))
            .ok_or("Missing EPUB package")?;
        let package = Document::parse(file_text(package_path)?).map_err(|e| e.to_string())?;
        if package.descendants().any(|node| {
            (node.attribute("property") == Some("rendition:layout")
                && node.text() == Some("pre-paginated"))
                || node.attribute("properties").is_some_and(|p| {
                    p.split_whitespace()
                        .any(|p| p == "rendition:layout-pre-paginated")
                })
                || (node.attribute("name") == Some("fixed-layout")
                    && node.attribute("content") == Some("true"))
        }) {
            return Err("Fixed-layout EPUB is not supported".into());
        }
        let title = text(&package, "title")?.to_owned();
        let author = text(&package, "creator")?.to_owned();
        let mut resources = BTreeMap::new();
        let mut manifest = BTreeMap::new();
        let mut nav = None;
        for item in package
            .descendants()
            .filter(|node| node.has_tag_name("item"))
        {
            let id = item.attribute("id").ok_or("Manifest item has no ID")?;
            let path = resolve(
                package_path,
                item.attribute("href").ok_or("Manifest item has no href")?,
            )?
            .path;
            let media_type = item
                .attribute("media-type")
                .ok_or("Manifest item has no media type")?
                .to_owned();
            if item
                .attribute("properties")
                .is_some_and(|p| p.split_whitespace().any(|p| p == "nav"))
            {
                nav = Some(path.clone());
            }
            resources.insert(
                path.clone(),
                Resource {
                    media_type,
                    bytes: files
                        .get(&path)
                        .ok_or_else(|| format!("Missing manifest resource: {path}"))?
                        .clone(),
                },
            );
            if manifest.insert(id, path).is_some() {
                return Err("Duplicate manifest ID".into());
            }
        }
        let spine: Vec<String> = package
            .descendants()
            .filter(|node| node.has_tag_name("itemref"))
            .map(|node| {
                manifest
                    .get(node.attribute("idref").unwrap_or_default())
                    .cloned()
                    .ok_or("Invalid spine reference".into())
            })
            .collect::<Result<_, String>>()?;
        if spine.is_empty() {
            return Err("Empty EPUB spine".into());
        }
        let nav_path = nav.ok_or("This prototype requires EPUB 3 navigation")?;
        let navigation = Document::parse(file_text(&nav_path)?).map_err(|e| e.to_string())?;
        let toc = navigation
            .descendants()
            .find(|node| {
                node.has_tag_name("nav")
                    && node.attributes().any(|attr| {
                        attr.name() == "type" && attr.value().split_whitespace().any(|v| v == "toc")
                    })
            })
            .ok_or("Missing EPUB table of contents")?;
        let mut contents = Vec::new();
        for anchor in toc.descendants().filter(|node| node.has_tag_name("a")) {
            let location = resolve(
                &nav_path,
                anchor
                    .attribute("href")
                    .ok_or("Missing navigation target")?,
            )?;
            if !spine.contains(&location.path) {
                return Err("Navigation target is outside the spine".into());
            }
            let title: String = anchor
                .descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect();
            contents.push(Chapter { title, location });
        }
        Ok(Self {
            title,
            author,
            resources,
            spine,
            contents,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_the_real_publication_without_flattening_it() {
        let book = Book::from_epub(SAMPLE).unwrap();
        assert_eq!(book.title, "Die Verwandlung");
        assert_eq!(book.author, "Franz Kafka");
        assert_eq!(book.spine.len(), 3);
        assert_eq!(
            book.contents
                .iter()
                .map(|c| c.title.as_str())
                .collect::<Vec<_>>(),
            [
                "DIE VERWANDLUNG",
                "I.",
                "II.",
                "III.",
                "THE FULL PROJECT GUTENBERG™ LICENSE"
            ]
        );
        assert!(
            book.resources
                .values()
                .any(|r| r.media_type == "image/jpeg")
        );
        let chapter = &book.resources[&book.contents[1].location.path];
        let source = std::str::from_utf8(&chapter.bytes).unwrap();
        assert!(source.contains("class=\"dropcap\""));
        assert!(source.contains("class=\"center gesperrt\""));
        assert!(source.contains("1.css"));
    }

    #[test]
    fn confines_resource_resolution_to_the_publication() {
        assert_eq!(
            resolve("OEBPS/text/ch1.xhtml", "../style.css#x").unwrap(),
            Location {
                path: "OEBPS/style.css".into(),
                fragment: Some("x".into())
            }
        );
        for reference in [
            "../../secret",
            "/etc/passwd",
            "https://example.org",
            "javascript:alert(1)",
            "%2e%2e/secret",
            "..\\secret",
        ] {
            assert!(
                resolve("OEBPS/ch1.xhtml", reference).is_err(),
                "{reference}"
            );
        }
    }

    #[test]
    fn rejects_fixed_layout_and_missing_resources() {
        let source = zip::ZipArchive::new(Cursor::new(SAMPLE)).unwrap();
        for fixed in [true, false] {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..source.len() {
                let mut original = source.clone();
                let mut file = original.by_index(i).unwrap();
                if !fixed && file.name().ends_with("1.css") {
                    continue;
                }
                let name = file.name().to_owned();
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                if fixed && name.ends_with("content.opf") {
                    bytes = String::from_utf8(bytes)
                        .unwrap()
                        .replace(
                            "</metadata>",
                            "<meta property=\"rendition:layout\">pre-paginated</meta></metadata>",
                        )
                        .into_bytes();
                }
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(&bytes).unwrap();
            }
            let error = Book::from_epub(&zip.finish().unwrap().into_inner()).unwrap_err();
            assert!(
                error.contains(if fixed {
                    "Fixed-layout"
                } else {
                    "Missing manifest resource"
                }),
                "{error}"
            );
        }
    }
}
