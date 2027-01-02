//! What a file really is, by what it holds: its name only says what it should be. Nothing
//! that could run is accepted, and neither is what could hide something that runs: a page, a
//! drawing in SVG, a document with macros.

use std::fs::File as Handle;
use std::io::{BufReader, BufWriter, Cursor, Read};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zip::ZipArchive;

use crate::environments::tools::file_error;
use crate::{Error, Reason, Result};

/// The longest side of the small image.
const SMALL: u32 = 320;
/// The longest one of an image that is made smaller. Of a larger one, there is no small one.
const LARGEST: u32 = 16_000;
/// What reading one can take.
const MEMORY: u64 = 320 * 1024 * 1024;
/// Of what is read in an archive to tell what it is.
const DECLARED: u64 = 1024 * 1024;

/// What a field accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "AcceptedFiles")]
pub enum Accepts {
    Images,
    Documents,
    Any,
}

impl Accepts {
    pub fn check(self, image: bool) -> Result<()> {
        match (self, image) {
            (Self::Images, false) => Err(Error::invalid(Reason::ImagesOnly)),
            (Self::Documents, true) => Err(Error::invalid(Reason::DocumentsOnly)),
            _ => Ok(()),
        }
    }
}

/// How what a file holds is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Image(ImageFormat),
    Pdf,
    /// Of Microsoft: the type that its main part declares.
    Office(&'static str),
    /// Of LibreOffice: the type that it says it is.
    Open,
    /// Of Microsoft before 2007: the name of its main part.
    Old(&'static [&'static str]),
    Rtf,
    Text,
}

/// A kind of file that is accepted.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kind {
    extension: &'static str,
    pub media_type: &'static str,
    shape: Shape,
}

const fn kind(extension: &'static str, media_type: &'static str, shape: Shape) -> Kind {
    Kind {
        extension,
        media_type,
        shape,
    }
}

const KINDS: [Kind; 18] = [
    kind("png", "image/png", Shape::Image(ImageFormat::Png)),
    kind("jpg", "image/jpeg", Shape::Image(ImageFormat::Jpeg)),
    kind("jpeg", "image/jpeg", Shape::Image(ImageFormat::Jpeg)),
    kind("gif", "image/gif", Shape::Image(ImageFormat::Gif)),
    kind("webp", "image/webp", Shape::Image(ImageFormat::WebP)),
    kind("pdf", "application/pdf", Shape::Pdf),
    kind(
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        Shape::Office("wordprocessingml.document.main+xml"),
    ),
    kind(
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Shape::Office("spreadsheetml.sheet.main+xml"),
    ),
    kind(
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        Shape::Office("presentationml.presentation.main+xml"),
    ),
    kind(
        "odt",
        "application/vnd.oasis.opendocument.text",
        Shape::Open,
    ),
    kind(
        "ods",
        "application/vnd.oasis.opendocument.spreadsheet",
        Shape::Open,
    ),
    kind(
        "odp",
        "application/vnd.oasis.opendocument.presentation",
        Shape::Open,
    ),
    kind("doc", "application/msword", Shape::Old(&["WordDocument"])),
    kind(
        "xls",
        "application/vnd.ms-excel",
        Shape::Old(&["Workbook", "Book"]),
    ),
    kind(
        "ppt",
        "application/vnd.ms-powerpoint",
        Shape::Old(&["PowerPoint Document"]),
    ),
    kind("rtf", "application/rtf", Shape::Rtf),
    kind("txt", "text/plain", Shape::Text),
    kind("csv", "text/csv", Shape::Text),
];

impl Kind {
    /// The one that a name announces.
    pub fn named(name: &str) -> Result<Self> {
        let extension = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
        let mut kinds = KINDS.iter();
        kinds
            .find(|kind| Some(kind.extension) == extension.as_deref())
            .copied()
            .ok_or_else(|| Error::invalid(Reason::FileKindRefused))
    }

    pub fn is_image(&self) -> bool {
        matches!(self.shape, Shape::Image(_))
    }

    fn lies(&self) -> Error {
        Error::invalid(Reason::NotThatKind {
            extension: self.extension.to_uppercase(),
        })
    }
}

/// What an image looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Picture {
    /// As it is seen.
    pub size: Option<(u32, u32)>,
    /// It was made smaller too.
    pub small: bool,
}

/// Checks that a file is what its name announces. Of an image, makes a small one.
pub(super) fn check(kind: &Kind, path: &Path, small: &Path) -> Result<Picture> {
    if let Shape::Image(format) = kind.shape {
        return picture(kind, format, path, small);
    }
    let holds = match kind.shape {
        Shape::Image(_) => true,
        Shape::Pdf => starts_with(path, b"%PDF-")?,
        Shape::Rtf => starts_with(path, b"{\\rtf")?,
        Shape::Office(main) => office(path, main)?,
        Shape::Open => open(path, kind.media_type)?,
        Shape::Old(parts) => old(path, parts)?,
        Shape::Text => text(path)?,
    };
    if !holds {
        return Err(kind.lies());
    }
    Ok(Picture::default())
}

fn starts_with(path: &Path, start: &[u8]) -> Result<bool> {
    let mut head = Vec::new();
    let file = Handle::open(path).map_err(file_error)?;
    file.take(start.len() as u64)
        .read_to_end(&mut head)
        .map_err(file_error)?;
    Ok(head == start)
}

fn archive(path: &Path) -> Result<Option<ZipArchive<BufReader<Handle>>>> {
    let file = Handle::open(path).map_err(file_error)?;
    Ok(ZipArchive::new(BufReader::new(file)).ok())
}

/// A short text that an archive holds.
fn declared(archive: &mut ZipArchive<BufReader<Handle>>, name: &str) -> Option<String> {
    let mut read = String::new();
    let part = archive.by_name(name).ok()?;
    part.take(DECLARED).read_to_string(&mut read).ok()?;
    Some(read)
}

/// Those of its parts. `None` if one cannot be read.
fn names(archive: &ZipArchive<BufReader<Handle>>) -> Option<Vec<String>> {
    let names = archive.file_names();
    names.map(|name| Some(name.ok()?.into_owned())).collect()
}

fn macros() -> Error {
    Error::invalid(Reason::FileWithMacros)
}

fn office(path: &Path, main: &str) -> Result<bool> {
    let Some(mut archive) = archive(path)? else {
        return Ok(false);
    };
    let Some(types) = declared(&mut archive, "[Content_Types].xml") else {
        return Ok(false);
    };
    let Some(names) = names(&archive) else {
        return Ok(false);
    };
    let runs = |name: &String| {
        let name = name.to_lowercase();
        name.ends_with("vbaproject.bin") || name.contains("activex") || name.contains("macrosheets")
    };
    if types.contains("macroEnabled") || names.iter().any(runs) {
        return Err(macros());
    }
    Ok(types.contains(main))
}

fn open(path: &Path, media_type: &str) -> Result<bool> {
    let Some(mut archive) = archive(path)? else {
        return Ok(false);
    };
    if declared(&mut archive, "mimetype").as_deref().map(str::trim) != Some(media_type) {
        return Ok(false);
    }
    let Some(names) = names(&archive) else {
        return Ok(false);
    };
    let runs = |name: &String| name.starts_with("Basic/") || name.starts_with("Scripts/");
    if names.iter().any(runs) {
        return Err(macros());
    }
    Ok(true)
}

/// An installer has the same form: only the names of its parts tell.
fn old(path: &Path, parts: &[&str]) -> Result<bool> {
    if !starts_with(path, &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])? {
        return Ok(false);
    }
    let content = std::fs::read(path).map_err(file_error)?;
    let has = |name: &str| {
        // The name of a part, then the end of a text.
        let wide: Vec<u8> = (name.encode_utf16().chain([0]))
            .flat_map(u16::to_le_bytes)
            .collect();
        content.windows(wide.len()).any(|window| window == wide)
    };
    if !parts.iter().any(|part| has(part)) {
        return Ok(false);
    }
    if has("_VBA_PROJECT") || has("_VBA_PROJECT_CUR") {
        return Err(macros());
    }
    Ok(true)
}

/// Anything that people can read, but a page or a script.
fn text(path: &Path) -> Result<bool> {
    let content = std::fs::read(path).map_err(file_error)?;
    let wide = content.starts_with(&[0xFF, 0xFE]) || content.starts_with(&[0xFE, 0xFF]);
    if !wide && content.contains(&0) {
        return Ok(false);
    }
    let start = &content[..content.len().min(1024)];
    let start = String::from_utf8_lossy(start);
    let start = start.trim_start_matches('\u{feff}').trim_start();
    let start = start.to_lowercase();
    let page = ["#!", "<!doctype", "<html", "<script", "<svg", "<?"];
    Ok(!page.iter().any(|mark| start.starts_with(mark)))
}

fn picture(kind: &Kind, format: ImageFormat, path: &Path, small: &Path) -> Result<Picture> {
    let read = || -> Result<_> {
        let file = Handle::open(path).map_err(file_error)?;
        Ok(BufReader::new(file))
    };
    if image::guess_format(&head(path)?).ok() != Some(format) {
        return Err(kind.lies());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    limits.max_alloc = Some(MEMORY);
    let mut reader = ImageReader::with_format(read()?, format);
    reader.limits(limits);
    let decoded = reader.into_decoder().and_then(|mut decoder| {
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        Ok(image)
    });
    let image = match decoded {
        Ok(image) => image,
        // It is an image, too large to be made smaller here.
        Err(image::ImageError::Limits(_)) => {
            let size = ImageReader::with_format(read()?, format).into_dimensions();
            let size = Some(size.map_err(|_| kind.lies())?);
            return Ok(Picture { size, small: false });
        }
        Err(_) => return Err(kind.lies()),
    };
    let size = (image.width(), image.height());
    write_small(&image, small)?;
    Ok(Picture {
        size: Some(size),
        small: true,
    })
}

fn head(path: &Path) -> Result<Vec<u8>> {
    let mut head = Vec::new();
    let file = Handle::open(path).map_err(file_error)?;
    file.take(64).read_to_end(&mut head).map_err(file_error)?;
    Ok(head)
}

fn write_small(image: &DynamicImage, to: &Path) -> Result<()> {
    let small = if image.width().max(image.height()) > SMALL {
        &image.thumbnail(SMALL, SMALL)
    } else {
        image
    };
    let mut made = Cursor::new(Vec::new());
    let written = if small.color().has_alpha() {
        small
            .to_rgba8()
            .write_with_encoder(PngEncoder::new(&mut made))
    } else {
        let encoder = JpegEncoder::new_with_quality(&mut made, 82);
        small.to_rgb8().write_with_encoder(encoder)
    };
    written.map_err(|error| Error::Internal(format!("small image: {error}")))?;
    let mut file = BufWriter::new(Handle::create(to).map_err(file_error)?);
    std::io::copy(&mut Cursor::new(made.into_inner()), &mut file).map_err(file_error)?;
    std::io::Write::flush(&mut file).map_err(file_error)
}

/// What a small image is: one or the other, see [`write_small`].
pub(super) fn small_type(content: &[u8]) -> &'static str {
    match content.starts_with(b"\x89PNG") {
        true => "image/png",
        false => "image/jpeg",
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use image::RgbImage;
    use uuid::Uuid;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("crm-content-{}", Uuid::now_v7()));
            std::fs::create_dir(&folder).unwrap();
            Self(folder)
        }

        fn check(&self, name: &str, content: &[u8]) -> std::result::Result<Picture, String> {
            let path = self.0.join("file");
            std::fs::write(&path, content).unwrap();
            let kind = Kind::named(name).map_err(|error| error.to_string())?;
            check(&kind, &path, &self.0.join("small")).map_err(|error| error.to_string())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn archive(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in parts {
            archive
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            archive.write_all(content.as_bytes()).unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut made = Cursor::new(Vec::new());
        RgbImage::new(width, height)
            .write_to(&mut made, ImageFormat::Png)
            .unwrap();
        made.into_inner()
    }

    #[test]
    fn an_image_is_made_smaller() {
        let folder = Folder::new();
        let picture = folder.check("Photo.PNG", &png(1000, 500)).unwrap();
        assert_eq!(picture.size, Some((1000, 500)));
        assert!(picture.small);
        let small = image::load_from_memory(&std::fs::read(folder.0.join("small")).unwrap());
        let small = small.unwrap();
        assert_eq!((small.width(), small.height()), (320, 160));
    }

    #[test]
    fn a_name_that_lies_is_refused() {
        let folder = Folder::new();
        for (name, content) in [
            ("photo.jpg", png(2, 2).as_slice()),
            ("photo.png", b"MZ\x90\x00"),
            ("contract.pdf", b"<html></html>"),
            ("contract.docx", b"PK\x03\x04"),
            ("notes.txt", b"#!/bin/sh\nrm -rf /"),
            ("notes.csv", b"  <script>alert(1)</script>"),
            ("notes.txt", b"\x7fELF\x00\x00"),
            ("old.doc", b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1 an installer"),
        ] {
            let refused = folder.check(name, content).unwrap_err();
            assert!(refused.contains("not_that_kind"), "{name}: {refused}");
        }
    }

    #[test]
    fn what_could_run_is_refused() {
        let folder = Folder::new();
        for name in [
            "setup.exe",
            "page.html",
            "drawing.svg",
            "run.sh",
            "sheet.xlsm",
            "none",
        ] {
            let refused = folder.check(name, b"").unwrap_err();
            assert!(refused.contains("file_kind_refused"), "{name}: {refused}");
        }
        let types = "wordprocessingml.document.main+xml";
        let word = [("[Content_Types].xml", types)];
        assert!(folder.check("a.docx", &archive(&word)).is_ok());
        // Another kind of the same family.
        assert!(folder.check("a.xlsx", &archive(&word)).is_err());
        let with_macros = [word[0], ("word/vbaProject.bin", "")];
        let refused = folder.check("a.docx", &archive(&with_macros)).unwrap_err();
        assert!(refused.contains("file_with_macros"), "{refused}");
    }

    #[test]
    fn documents_are_accepted() {
        let folder = Folder::new();
        let open = archive(&[("mimetype", "application/vnd.oasis.opendocument.text")]);
        let wide: Vec<u8> = "WordDocument\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let old = [b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1".as_slice(), &wide].concat();
        for (name, content) in [
            ("a.pdf", b"%PDF-1.7\n".as_slice()),
            ("a.odt", &open),
            ("a.doc", &old),
            ("a.rtf", b"{\\rtf1}"),
            ("a.csv", "nom;ville\nÉlan;Orléans".as_bytes()),
        ] {
            assert_eq!(
                folder.check(name, content),
                Ok(Picture::default()),
                "{name}"
            );
        }
    }
}
