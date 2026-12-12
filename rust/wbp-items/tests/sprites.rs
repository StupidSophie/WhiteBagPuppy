//! Sprites from a game file: an object's texture, its place in spritesheetf, and the pixels from the right atlas
//! (only its rows, flipped from Unity's bottom-up order). A made-up file: no game art.

use wbp_items::sprites::{read_spritesheetf, Rect};
use wbp_items::unity::{build_with, TextAsset};
use wbp_items::GameFiles;

/// A tiny FlatBuffers writer: tables, vectors of tables, strings, scalars and structs. Everything a table points to
/// is written after it (FlatBuffers offsets point forward).
#[derive(Default)]
struct Fb {
    buf: Vec<u8>,
}

enum Field {
    Bytes(Vec<u8>),
    /// an offset to something written later; patched by `point`
    Later,
}

impl Fb {
    fn align(&mut self) {
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
    }
    /// A table; gives where each `Later` field's offset is, to point at what's written for it.
    fn table(&mut self, fields: Vec<Option<Field>>) -> (usize, Vec<usize>) {
        self.align();
        let vt = self.buf.len();
        let n = fields.len();
        let mut offs = Vec::new();
        let mut size = 4;
        for f in &fields {
            match f {
                Some(Field::Bytes(b)) => {
                    offs.push(size as u16);
                    size += b.len().div_ceil(4) * 4;
                }
                Some(Field::Later) => {
                    offs.push(size as u16);
                    size += 4;
                }
                None => offs.push(0),
            }
        }
        self.buf
            .extend_from_slice(&((4 + 2 * n) as u16).to_le_bytes());
        self.buf.extend_from_slice(&(size as u16).to_le_bytes());
        for o in offs {
            self.buf.extend_from_slice(&o.to_le_bytes());
        }
        self.align();
        let t = self.buf.len();
        self.buf.extend_from_slice(&((t - vt) as i32).to_le_bytes());
        let mut later = Vec::new();
        for f in fields.into_iter().flatten() {
            match f {
                Field::Bytes(b) => {
                    let len = b.len();
                    self.buf.extend_from_slice(&b);
                    self.buf
                        .resize(self.buf.len() + (len.div_ceil(4) * 4 - len), 0);
                }
                Field::Later => {
                    later.push(self.buf.len());
                    self.buf.extend_from_slice(&[0; 4]);
                }
            }
        }
        (t, later)
    }
    fn point(&mut self, from: usize, to: usize) {
        self.buf[from..from + 4].copy_from_slice(&((to - from) as u32).to_le_bytes());
    }
    /// A vector of offsets; gives where each one is.
    fn offsets(&mut self, n: usize) -> (usize, Vec<usize>) {
        self.align();
        let v = self.buf.len();
        self.buf.extend_from_slice(&(n as u32).to_le_bytes());
        let at = (0..n).map(|k| v + 4 + 4 * k).collect();
        self.buf.resize(self.buf.len() + 4 * n, 0);
        (v, at)
    }
    fn string(&mut self, s: &str) -> usize {
        self.align();
        let v = self.buf.len();
        self.buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0);
        v
    }
    /// A Sprite table: position {x, y, h, w}, index, atlas id.
    fn sprite(&mut self, x: f32, y: f32, w: f32, h: f32, index: i32, atlas: i64) -> usize {
        let pos: Vec<u8> = [x, y, h, w].iter().flat_map(|v| v.to_le_bytes()).collect();
        self.table(vec![
            Some(Field::Bytes(pos)),
            None,
            None,
            Some(Field::Bytes(index.to_le_bytes().to_vec())),
            None,
            None,
            None,
            Some(Field::Bytes(atlas.to_le_bytes().to_vec())),
        ])
        .0
    }
}

/// spritesheetf: sheet "lofiObj3" with sprites 5 and 6 on mapObjects (atlas 4), and an animated "chars" 7 on
/// characters (atlas 2).
fn spritesheetf() -> Vec<u8> {
    let mut f = Fb::default();
    f.buf.extend_from_slice(&[0; 4]); // the root's offset
    let (root, root_later) = f.table(vec![Some(Field::Later), Some(Field::Later)]);
    f.point(0, root);
    // sprites: one sheet
    let (sheets, sheet_at) = f.offsets(1);
    f.point(root_later[0], sheets);
    let (sheet, sheet_later) = f.table(vec![
        Some(Field::Later),
        Some(Field::Bytes(4i64.to_le_bytes().to_vec())),
        Some(Field::Later),
    ]);
    f.point(sheet_at[0], sheet);
    let name = f.string("lofiObj3");
    f.point(sheet_later[0], name);
    let (list, list_at) = f.offsets(2);
    f.point(sheet_later[1], list);
    let s5 = f.sprite(2.0, 1.0, 3.0, 2.0, 5, 4);
    f.point(list_at[0], s5);
    let s6 = f.sprite(6.9, 4.0, 4.0, 3.0, 6, 4); // hangs off the sheet's right and bottom edges
    f.point(list_at[1], s6);
    // animatedSprites: one
    let (anims, anim_at) = f.offsets(1);
    f.point(root_later[1], anims);
    let (anim, anim_later) = f.table(vec![
        Some(Field::Later),
        Some(Field::Bytes(7u32.to_le_bytes().to_vec())),
        None,
        None,
        None,
        Some(Field::Later),
    ]);
    f.point(anim_at[0], anim);
    let name = f.string("chars");
    f.point(anim_later[0], name);
    let s7 = f.sprite(0.0, 2.0, 2.0, 2.0, 0, 2);
    f.point(anim_later[1], s7);
    f.buf
}

/// A sheet whose every pixel says where it is: R = x, G = y, B = which sheet, A = 255.
fn sheet(w: u32, h: u32, which: u8) -> Vec<u8> {
    let mut px = Vec::new();
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&[x as u8, y as u8, which, 255]);
        }
    }
    px
}

const XML: &str = r#"<Objects>
  <Object type="0x100" id="Thing"><SlotType>1</SlotType><Texture><File>lofiObj3</File><Index>5</Index></Texture></Object>
  <Object type="0x101" id="Edge"><SlotType>1</SlotType><Texture><File>lofiObj3</File><Index>0x6</Index></Texture></Object>
  <Object type="1292" id="Loot Bag"><AnimatedTexture><File>chars</File><Index>7</Index></AnimatedTexture></Object>
  <Object type="0x102" id="No Picture"><SlotType>1</SlotType><Texture><File>lofiObj3</File><Index>99</Index></Texture></Object>
</Objects>"#;

#[test]
fn spritesheetf_places() {
    let places = read_spritesheetf(&spritesheetf());
    assert_eq!(
        places["lofiObj3"][&5],
        Rect {
            x: 2,
            y: 1,
            w: 3,
            h: 2,
            atlas: 4
        }
    );
    assert_eq!(
        places["lofiObj3"][&6],
        Rect {
            x: 6,
            y: 4,
            w: 4,
            h: 3,
            atlas: 4
        },
        "floats cut towards zero"
    );
    assert_eq!(
        places["chars"][&7],
        Rect {
            x: 0,
            y: 2,
            w: 2,
            h: 2,
            atlas: 2
        }
    );
    assert!(read_spritesheetf(&[]).is_empty());
    assert!(read_spritesheetf(&[1, 2, 3, 4, 5]).is_empty());
}

#[test]
fn sprites_from_a_game_file() {
    let map = sheet(8, 6, 4);
    let chars = sheet(4, 4, 2);
    let other = sheet(2, 2, 9);
    let file = build_with(
        &[
            TextAsset {
                name: "objects".into(),
                data: XML.as_bytes().to_vec(),
            },
            TextAsset {
                name: "spritesheetf".into(),
                data: spritesheetf(),
            },
        ],
        &[
            ("mapObjects", 8, 6, &map),
            ("characters", 4, 4, &chars),
            ("someOtherPicture", 2, 2, &other),
        ],
    );
    // kept in the build's temporary folder (for trying `wbp-sniff --sprites` on)
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sprites");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("resources.assets");
    std::fs::write(&path, &file).unwrap();
    std::fs::write(dir.join("spritesheetf"), spritesheetf()).unwrap();

    let game = GameFiles::open(&path).unwrap();
    assert_eq!(game.sprites.atlases(), ["characters", "mapObjects"]);
    assert_eq!(game.items.item_ids(), [0x100, 0x101, 0x102]);

    // an item: 3x2 from (2, 1) of mapObjects, top row first
    let s = game.sprite(0x100).unwrap();
    assert_eq!((s.w, s.h), (3, 2));
    let at = |x: i32, y: i32| s.argb(x, y);
    assert_eq!(at(0, 0), 0xFF02_0104);
    assert_eq!(at(2, 1), 0xFF04_0204);

    // the bag: its animated texture on the characters atlas
    let b = game.sprite(1292).unwrap();
    assert_eq!((b.argb(0, 0), b.argb(1, 1)), (0xFF00_0202, 0xFF01_0302));

    // hanging off the edges: what's outside is see-through
    let e = game.sprite(0x101).unwrap();
    assert_eq!((e.w, e.h), (4, 3));
    assert_eq!(e.argb(0, 0), 0xFF06_0404);
    assert_eq!(e.argb(1, 1), 0xFF07_0504);
    assert_eq!(e.argb(2, 0), 0, "past the right edge");
    assert_eq!(e.argb(0, 2), 0, "past the bottom");

    assert!(
        game.sprite(0x102).is_none(),
        "a texture spritesheetf doesn't have"
    );
    assert!(
        game.sprite(0x999).is_none(),
        "an object the game doesn't have"
    );
}
