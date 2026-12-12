//! The text files (XML) inside the game's Unity `resources.assets`.
//!
//! Port of RealmShark's `resextractor` (MIT), itself from UnityPy: the file header, the serialized file's type and
//! object tables, and TextAsset objects. Only the metadata at the start of the file and the text assets are read,
//! not the textures, so it reads a small part of a large file.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Unity's class number for a TextAsset.
const TEXT_ASSET: i32 = 49;
/// Unity's class number for a Texture2D (a picture).
const TEXTURE_2D: i32 = 28;
/// The game's sprite sheets (as `Texture2D.SPRITESHEET_NAMES` in the Java).
pub const SHEET_NAMES: [&str; 4] = [
    "characters",
    "characters_masks",
    "groundTiles",
    "mapObjects",
];
/// Unity's class number for a MonoBehaviour (its types carry a script id).
const MONO_BEHAVIOUR: i32 = 114;

/// Text assets that aren't game XML (as `TextAsset.NON_XML_FILES` in the Java).
pub const NOT_XML: [&str; 17] = [
    "manifest_xml",
    "COPYING",
    "Errors",
    "ExplainUnzip",
    "cloth_bazaar",
    "Cursors",
    "Dialogs",
    "Keyboard",
    "LICENSE",
    "LineBreaking Following Characters",
    "LineBreaking Leading Characters",
    "manifest_json",
    "spritesheetf",
    "iso_4217",
    "data",
    "manifest",
    "BillingMode",
];

/// One text file from the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAsset {
    pub name: String,
    pub data: Vec<u8>,
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// The serialized file's header.
#[derive(Debug, Clone, Copy)]
struct Header {
    version: u32,
    data_offset: u64,
    big_endian: bool,
    /// where the metadata starts
    metadata_at: u64,
}

fn header(start: &[u8], size: u64) -> io::Result<Header> {
    let be32 = |at: usize| -> io::Result<u32> {
        Ok(u32::from_be_bytes(
            start
                .get(at..at + 4)
                .ok_or_else(|| bad("the file is too short"))?
                .try_into()
                .unwrap(),
        ))
    };
    let be64 = |at: usize| -> io::Result<i64> {
        Ok(i64::from_be_bytes(
            start
                .get(at..at + 8)
                .ok_or_else(|| bad("the file is too short"))?
                .try_into()
                .unwrap(),
        ))
    };
    let mut metadata_size = be32(0)? as i64;
    let mut file_size = be32(4)? as i64;
    let version = be32(8)?;
    let mut data_offset = be32(12)? as i64;
    // then the byte order (0: little-endian) and 3 spare bytes; version 22 moved the sizes after them, as 64 bits
    let big_endian = *start.get(16).ok_or_else(|| bad("the file is too short"))? != 0;
    let metadata_at = if version >= 22 {
        metadata_size = be32(20)? as i64;
        file_size = be64(24)?;
        data_offset = be64(32)?;
        48
    } else {
        20
    };
    let size = size as i64;
    // the same test as the Java's FileHeader: otherwise it's a resource file, not serialized assets
    if version > 100
        || file_size < 0
        || data_offset < 0
        || file_size > size
        || metadata_size > size
        || version as i64 > size
        || data_offset > size
        || file_size < metadata_size
        || file_size < data_offset
    {
        return Err(bad("not a Unity assets file"));
    }
    if version < 9 {
        return Err(bad(format!("Unity assets version {version} is too old")));
    }
    Ok(Header {
        version,
        data_offset: data_offset as u64,
        big_endian,
        metadata_at,
    })
}

/// Reads the metadata, which lives at the start of the file: positions are from the start of the file.
struct Meta<'a> {
    b: &'a [u8],
    pos: usize,
    big: bool,
}

impl Meta<'_> {
    fn take(&mut self, n: usize) -> io::Result<&[u8]> {
        let s = self
            .b
            .get(self.pos..self.pos + n)
            .ok_or_else(|| bad("the asset list runs past the end of its data"))?;
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn i16(&mut self) -> io::Result<i16> {
        let b: [u8; 2] = self.take(2)?.try_into().unwrap();
        Ok(if self.big {
            i16::from_be_bytes(b)
        } else {
            i16::from_le_bytes(b)
        })
    }
    fn i32(&mut self) -> io::Result<i32> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(if self.big {
            i32::from_be_bytes(b)
        } else {
            i32::from_le_bytes(b)
        })
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(self.i32()? as u32)
    }
    fn i64(&mut self) -> io::Result<i64> {
        let b: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(if self.big {
            i64::from_be_bytes(b)
        } else {
            i64::from_le_bytes(b)
        })
    }
    fn cstring(&mut self) -> io::Result<()> {
        let rest = self.b.get(self.pos..).unwrap_or_default();
        let n = rest
            .iter()
            .position(|&c| c == 0)
            .ok_or_else(|| bad("a name in the asset list never ends"))?;
        self.pos += n + 1;
        Ok(())
    }
    fn align(&mut self) {
        self.pos = self.pos.div_ceil(4) * 4;
    }
}

/// Where an object's data is, and what it is.
#[derive(Debug, Clone, Copy)]
struct Object {
    start: u64,
    size: u64,
    class_id: i32,
}

fn objects(meta: &[u8], h: &Header) -> io::Result<Vec<Object>> {
    let v = h.version;
    let mut r = Meta {
        b: meta,
        pos: h.metadata_at as usize,
        big: h.big_endian,
    };
    if v >= 7 {
        r.cstring()?; // Unity version
    }
    if v >= 8 {
        r.i32()?; // target platform
    }
    let type_tree = v >= 13 && r.u8()? != 0;
    if type_tree {
        // the game's files don't carry type trees (the Java stops here too)
        return Err(bad("assets with type trees aren't supported"));
    }
    let type_count = r.i32()?;
    if !(0..=100_000).contains(&type_count) {
        return Err(bad("the type list is broken"));
    }
    let mut types = Vec::with_capacity(type_count as usize);
    for _ in 0..type_count {
        let class_id = r.i32()?;
        if v >= 16 {
            r.u8()?; // stripped
        }
        if v >= 17 {
            r.i16()?; // script type
        }
        if v >= 13 {
            if (v < 16 && class_id < 0) || (v >= 16 && class_id == MONO_BEHAVIOUR) {
                r.take(16)?; // script id
            }
            r.take(16)?; // type hash
        }
        types.push(class_id);
    }
    let big_ids = (7..14).contains(&v) && r.i32()? != 0;
    let count = r.i32()?;
    if !(0..=10_000_000).contains(&count) {
        return Err(bad("the object list is broken"));
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        if big_ids {
            r.i64()?;
        } else if v < 14 {
            r.i32()?;
        } else {
            r.align();
            r.i64()?;
        }
        let start = if v >= 22 {
            r.i64()? as u64
        } else {
            r.u32()? as u64
        } + h.data_offset;
        let size = r.u32()? as u64;
        let type_id = r.i32()?;
        let class_id = if v < 16 {
            r.i16()? as i32
        } else {
            *types
                .get(type_id as usize)
                .ok_or_else(|| bad("an object has a type that isn't in the list"))?
        };
        if v < 17 {
            r.i16()?; // destroyed flag, or script type
        }
        if v == 15 || v == 16 {
            r.u8()?;
        }
        out.push(Object {
            start,
            size,
            class_id,
        });
    }
    Ok(out)
}

/// Reads a TextAsset at its object's place: its name (aligned to 4 bytes), then its bytes.
fn text_asset<R: Read + Seek>(f: &mut R, o: &Object, big: bool, len: u64) -> io::Result<TextAsset> {
    f.seek(SeekFrom::Start(o.start))?;
    let mut n = [0u8; 4];
    let int = |b: [u8; 4]| {
        if big {
            i32::from_be_bytes(b)
        } else {
            i32::from_le_bytes(b)
        }
    };
    f.read_exact(&mut n)?;
    let name_len = int(n);
    let mut pos = o.start + 4;
    let mut name = String::new();
    // as the Java's readAlignedString: a length that doesn't fit gives no name and reads nothing more
    if name_len > 0 && (name_len as u64) < len - pos {
        let mut b = vec![0u8; name_len as usize];
        f.read_exact(&mut b)?;
        pos += name_len as u64;
        let pad = (4 - pos % 4) % 4;
        f.seek(SeekFrom::Current(pad as i64))?;
        pos += pad;
        name = String::from_utf8_lossy(&b).into_owned();
    }
    f.read_exact(&mut n)?;
    pos += 4;
    let size = int(n);
    let end = o.start + o.size;
    if size < 0 || pos + size as u64 > end.min(len) {
        return Err(bad(format!("text asset {name:?} runs past its object")));
    }
    let mut data = vec![0u8; size as usize];
    f.read_exact(&mut data)?;
    Ok(TextAsset { name, data })
}

/// A sprite sheet in the game file: its size, and where its pixels are (4 bytes each, R G B A, rows from the bottom
/// up as Unity keeps them). The pixels are read only where a sprite needs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Unity's texture format number (4 for RGBA32)
    pub format: i32,
    /// where the first pixel is, from the start of the file
    pub data_at: u64,
}

/// What the pup reads from the game file: its text assets and its sprite sheets.
#[derive(Debug, Clone, Default)]
pub struct GameData {
    pub texts: Vec<TextAsset>,
    pub sheets: Vec<SheetImage>,
}

/// Reads fields from an object's data, keeping the place in the file (alignment is from the file's start).
struct At<'a, R> {
    f: &'a mut R,
    pos: u64,
    big: bool,
    end: u64,
}

impl<R: Read + Seek> At<'_, R> {
    fn bytes(&mut self, n: u64) -> io::Result<Vec<u8>> {
        if self.pos + n > self.end {
            return Err(bad("a picture's data runs past its object"));
        }
        let mut b = vec![0u8; n as usize];
        self.f.read_exact(&mut b)?;
        self.pos += n;
        Ok(b)
    }
    fn skip(&mut self, n: u64) -> io::Result<()> {
        self.f.seek(SeekFrom::Current(n as i64))?;
        self.pos += n;
        Ok(())
    }
    fn i32(&mut self) -> io::Result<i32> {
        let b: [u8; 4] = self.bytes(4)?.try_into().unwrap();
        Ok(if self.big {
            i32::from_be_bytes(b)
        } else {
            i32::from_le_bytes(b)
        })
    }
    fn align(&mut self) -> io::Result<()> {
        let pad = (4 - self.pos % 4) % 4;
        self.skip(pad)
    }
    fn aligned_string(&mut self) -> io::Result<String> {
        let n = self.i32()?;
        if n <= 0 || n as u64 >= self.end - self.pos {
            return Ok(String::new());
        }
        let b = self.bytes(n as u64)?;
        self.align()?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
}

/// A Texture2D's fields up to its pixels, in the layout the Java's `Texture2D` reads (the game's Unity version).
fn sheet_image<R: Read + Seek>(
    f: &mut R,
    o: &Object,
    big: bool,
    len: u64,
) -> io::Result<SheetImage> {
    f.seek(SeekFrom::Start(o.start))?;
    let mut r = At {
        f,
        pos: o.start,
        big,
        end: (o.start + o.size).min(len),
    };
    let name = r.aligned_string()?;
    r.skip(1)?; // is the alpha channel optional
    r.align()?;
    let width = r.i32()?;
    let height = r.i32()?;
    r.i32()?; // complete image size
    r.i32()?; // mips stripped
    let format = r.i32()?;
    r.i32()?; // mip count
    r.skip(4)?; // readable, pre-processed, ignore master texture limit, streaming mipmaps
    r.align()?;
    r.i32()?; // streaming mipmaps priority
    r.i32()?; // image count
    r.i32()?; // texture dimension
    r.skip(6 * 4)?; // filter mode, aniso, mip bias, wrap modes
    r.i32()?; // lightmap format
    r.i32()?; // colour space
    let blob = r.i32()?; // platform blob
    if blob < 0 {
        return Err(bad("a picture's data is broken"));
    }
    r.skip(blob as u64)?;
    r.align()?;
    let size = r.i32()?;
    let (w, h) = (width.max(0) as u64, height.max(0) as u64);
    if size <= 0 || size as u64 != w * h * 4 || r.pos + size as u64 > r.end {
        return Err(bad(format!(
            "sprite sheet {name:?} isn't kept in the file as 4-byte pixels ({width}x{height}, {size} bytes, format {format})"
        )));
    }
    Ok(SheetImage {
        name,
        width: width as u32,
        height: height as u32,
        format,
        data_at: r.pos,
    })
}

/// The text assets and sprite sheets in an assets file, in the file's order.
pub fn game_data_in<R: Read + Seek>(f: &mut R) -> io::Result<GameData> {
    let len = f.seek(SeekFrom::End(0))?;
    f.seek(SeekFrom::Start(0))?;
    let mut start = vec![0u8; 48.min(len as usize)];
    f.read_exact(&mut start)?;
    let h = header(&start, len)?;
    // the metadata is everything up to where the objects' data starts
    let meta_len = h.data_offset.min(len);
    if meta_len > 512 * 1024 * 1024 {
        return Err(bad("the asset list is too big"));
    }
    f.seek(SeekFrom::Start(0))?;
    let mut meta = vec![0u8; meta_len as usize];
    f.read_exact(&mut meta)?;
    let objs = objects(&meta, &h)?;
    let mut out = GameData::default();
    for o in &objs {
        match o.class_id {
            TEXT_ASSET => out.texts.push(text_asset(f, o, h.big_endian, len)?),
            TEXTURE_2D => {
                // only the sprite sheets; a picture that can't be read isn't one of them
                if let Ok(img) = sheet_image(f, o, h.big_endian, len) {
                    if SHEET_NAMES.contains(&img.name.as_str()) {
                        out.sheets.push(img);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Every text asset in an assets file, in the file's order.
pub fn text_assets_in<R: Read + Seek>(f: &mut R) -> io::Result<Vec<TextAsset>> {
    Ok(game_data_in(f)?.texts)
}

/// Every text asset in the game's `resources.assets`.
pub fn text_assets(path: &Path) -> io::Result<Vec<TextAsset>> {
    let mut f = BufReader::with_capacity(1 << 16, File::open(path)?);
    text_assets_in(&mut f)
}

/// The text assets that are game XML (not licences, manifests and so on).
pub fn is_xml(asset: &TextAsset) -> bool {
    !NOT_XML.contains(&asset.name.as_str())
}

/// Writes an assets file holding these text assets and some objects of other kinds (for tests): Unity's layout for
/// serialized-file version 22.
pub fn build(assets: &[TextAsset]) -> Vec<u8> {
    build_with(assets, &[])
}

/// A picture for [`build_with`]: name, width, height, and its pixels (R G B A, rows from the top).
pub type TestSheet<'a> = (&'a str, u32, u32, &'a [u8]);

/// The body of a Texture2D as the game's Unity version writes it (the layout `sheet_image` reads), at `start` in
/// the file (alignment counts from the file's start). Pixels are stored bottom row first.
fn texture_body(start: usize, name: &str, w: u32, h: u32, top_down: &[u8]) -> Vec<u8> {
    let mut b: Vec<u8> = Vec::new();
    let align = |b: &mut Vec<u8>| {
        while !(start + b.len()).is_multiple_of(4) {
            b.push(0);
        }
    };
    b.extend_from_slice(&(name.len() as i32).to_le_bytes());
    b.extend_from_slice(name.as_bytes());
    align(&mut b);
    b.push(0);
    align(&mut b);
    for v in [w as i32, h as i32, (w * h * 4) as i32, 0, 4, 1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&[0, 0, 0, 0]);
    align(&mut b);
    // streaming priority, image count, dimension, 6 texture settings, lightmap format, colour space
    for v in [0i32, 1, 2, 1, 1, 0, 1, 1, 1, 0, 1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&3i32.to_le_bytes()); // platform blob
    b.extend_from_slice(&[9, 9, 9]);
    align(&mut b);
    b.extend_from_slice(&((w * h * 4) as i32).to_le_bytes());
    let row = (w * 4) as usize;
    for y in (0..h as usize).rev() {
        b.extend_from_slice(&top_down[y * row..(y + 1) * row]);
    }
    b.extend_from_slice(&0i64.to_le_bytes()); // streaming info: offset, size, path
    b.extend_from_slice(&0i32.to_le_bytes());
    b.extend_from_slice(&0i32.to_le_bytes());
    b
}

/// As [`build`], with Texture2D pictures too.
pub fn build_with(assets: &[TextAsset], sheets: &[TestSheet]) -> Vec<u8> {
    let le32 = |v: &mut Vec<u8>, x: i32| v.extend_from_slice(&x.to_le_bytes());
    let le64 = |v: &mut Vec<u8>, x: i64| v.extend_from_slice(&x.to_le_bytes());
    // types: a Texture2D, a TextAsset, a MonoBehaviour (with its script id)
    let mut meta = Vec::new();
    meta.extend_from_slice(b"2021.3.16f1\0");
    le32(&mut meta, 19); // platform
    meta.push(0); // no type trees
    le32(&mut meta, 3);
    for class in [TEXTURE_2D, TEXT_ASSET, MONO_BEHAVIOUR] {
        le32(&mut meta, class);
        meta.push(0);
        meta.extend_from_slice(&0i16.to_le_bytes());
        if class == MONO_BEHAVIOUR {
            meta.extend_from_slice(&[7; 16]);
        }
        meta.extend_from_slice(&[9; 16]);
    }
    // the object list's size doesn't depend on the data, so the data's start is known first
    let count = assets.len() * 2 + sheets.len();
    let mut list_len = 4;
    for _ in 0..count {
        while !(48 + meta.len() + list_len).is_multiple_of(4) {
            list_len += 1;
        }
        list_len += 24;
    }
    let tail = 4 + 4 + 4 + 1;
    let data_offset = (48 + meta.len() + list_len + tail).div_ceil(16) * 16;
    // object data: a filler object between the text assets, then the pictures
    let mut data = Vec::new();
    let mut objs: Vec<(i64, u32, i32)> = Vec::new();
    let mut add = |data: &mut Vec<u8>, body: Vec<u8>, type_id: i32| {
        objs.push((data.len() as i64, body.len() as u32, type_id));
        data.extend_from_slice(&body);
        while !data.len().is_multiple_of(8) {
            data.push(0);
        }
    };
    for (k, a) in assets.iter().enumerate() {
        add(&mut data, vec![0xee; 37 + k], (k % 2) as i32 * 2);
        let mut body = Vec::new();
        le32(&mut body, a.name.len() as i32);
        body.extend_from_slice(a.name.as_bytes());
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
        le32(&mut body, a.data.len() as i32);
        body.extend_from_slice(&a.data);
        add(&mut data, body, 1);
    }
    for (name, w, h, px) in sheets {
        let start = data_offset + data.len();
        let body = texture_body(start, name, *w, *h, px);
        add(&mut data, body, 0);
    }
    le32(&mut meta, objs.len() as i32);
    let mut list = Vec::new();
    for (k, (start, size, type_id)) in objs.iter().enumerate() {
        while !(48 + meta.len() + list.len()).is_multiple_of(4) {
            list.push(0);
        }
        le64(&mut list, k as i64 + 1);
        le64(&mut list, *start);
        le32(&mut list, *size as i32);
        le32(&mut list, *type_id);
    }
    meta.extend_from_slice(&list);
    le32(&mut meta, 0); // scripts
    le32(&mut meta, 0); // externals
    le32(&mut meta, 0); // ref types
    meta.push(0); // user information
    assert!(48 + meta.len() <= data_offset);
    let file_size = data_offset + data.len();
    let mut f = Vec::with_capacity(file_size);
    f.extend_from_slice(&0u32.to_be_bytes());
    f.extend_from_slice(&0u32.to_be_bytes());
    f.extend_from_slice(&22u32.to_be_bytes());
    f.extend_from_slice(&0u32.to_be_bytes());
    f.extend_from_slice(&[0, 0, 0, 0]); // little-endian
    f.extend_from_slice(&(meta.len() as u32).to_be_bytes());
    f.extend_from_slice(&(file_size as i64).to_be_bytes());
    f.extend_from_slice(&(data_offset as i64).to_be_bytes());
    f.extend_from_slice(&0i64.to_be_bytes());
    f.extend_from_slice(&meta);
    f.resize(data_offset, 0);
    f.extend_from_slice(&data);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_what_it_builds() {
        let assets = vec![
            TextAsset {
                name: "equip".into(),
                data: b"<Objects><Object type=\"0x1\" id=\"A\"/></Objects>".to_vec(),
            },
            TextAsset {
                name: "LICENSE".into(),
                data: b"not xml".to_vec(),
            },
            TextAsset {
                name: "a name of odd length".into(),
                data: vec![],
            },
        ];
        let file = build(&assets);
        let got = text_assets_in(&mut Cursor::new(&file)).unwrap();
        assert_eq!(got, assets);
        let xml: Vec<_> = got.iter().filter(|a| is_xml(a)).map(|a| &a.name).collect();
        assert_eq!(xml, ["equip", "a name of odd length"]);
    }

    #[test]
    fn refuses_other_files() {
        assert!(
            text_assets_in(&mut Cursor::new(b"PK\x03\x04 a zip, not assets".to_vec())).is_err()
        );
        assert!(text_assets_in(&mut Cursor::new(Vec::new())).is_err());
        let mut cut = build(&[TextAsset {
            name: "x".into(),
            data: vec![1; 100],
        }]);
        cut.truncate(cut.len() - 10);
        assert!(text_assets_in(&mut Cursor::new(cut)).is_err());
    }
}
