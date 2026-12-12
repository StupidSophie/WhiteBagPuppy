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

/// Every text asset in an assets file, in the file's order.
pub fn text_assets_in<R: Read + Seek>(f: &mut R) -> io::Result<Vec<TextAsset>> {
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
    let mut out = Vec::new();
    for o in objs.iter().filter(|o| o.class_id == TEXT_ASSET) {
        out.push(text_asset(f, o, h.big_endian, len)?);
    }
    Ok(out)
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
    let le32 = |v: &mut Vec<u8>, x: i32| v.extend_from_slice(&x.to_le_bytes());
    let le64 = |v: &mut Vec<u8>, x: i64| v.extend_from_slice(&x.to_le_bytes());
    // types: a Texture2D (28), a TextAsset, a MonoBehaviour (with its script id)
    let mut meta = Vec::new();
    meta.extend_from_slice(b"2021.3.16f1\0");
    le32(&mut meta, 19); // platform
    meta.push(0); // no type trees
    le32(&mut meta, 3);
    for class in [28, TEXT_ASSET, MONO_BEHAVIOUR] {
        le32(&mut meta, class);
        meta.push(0);
        meta.extend_from_slice(&0i16.to_le_bytes());
        if class == MONO_BEHAVIOUR {
            meta.extend_from_slice(&[7; 16]);
        }
        meta.extend_from_slice(&[9; 16]);
    }
    // object data: a filler object of each other type between the text assets
    let mut data = Vec::new();
    let mut objs: Vec<(i64, u32, i32)> = Vec::new();
    let mut add = |data: &mut Vec<u8>, body: Vec<u8>, type_id: i32| {
        while !data.len().is_multiple_of(8) {
            data.push(0);
        }
        objs.push((data.len() as i64, body.len() as u32, type_id));
        data.extend_from_slice(&body);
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
    le32(&mut meta, objs.len() as i32);
    // the object list starts after the header (48) + what's written so far; ids are aligned to 4 from the file's start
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
    let data_offset = (48 + meta.len()).div_ceil(16) * 16;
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
