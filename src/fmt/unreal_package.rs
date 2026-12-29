//! The packages of the first two Unreal engines, which their games also use as saves: a name
//! table, imports, and exports whose data is a list of tagged properties (compact name index, an
//! info byte with the type, size code and "array index follows" bit, then the value), ending at
//! the name `None`. Only values that differ from the class defaults are written.
//!
//! The layout follows UELib (EliotVU; facts only).

pub const MAGIC: u32 = 0x9E2A_83C1;
/// Object flag: a state frame comes before the properties.
const HAS_STACK: u32 = 0x0200_0000;
/// Star Wars Republic Commando has a layout of its own.
pub const COMMANDO: u16 = 159;
/// Pariah's own number next to the engine's version: other name and object tables, and another
/// flag for the state frame.
const PARIAH: u16 = 0x9127;
const PARIAH_HAS_STACK: u32 = 0x100;

pub use super::bytes::u32_at;

/// UE1 compact index: sign bit, "more" bit and 6 bits, then 7 bits per byte.
pub fn cidx(d: &[u8], at: usize) -> Option<(i32, usize)> {
    let b0 = *d.get(at)?;
    let mut v = i64::from(b0 & 0x3F);
    let mut p = at + 1;
    if b0 & 0x40 != 0 {
        let mut shift = 6;
        loop {
            let b = *d.get(p)?;
            p += 1;
            v |= i64::from(b & 0x7F) << shift;
            shift += 7;
            if b & 0x80 == 0 || shift > 34 {
                break;
            }
        }
    }
    let v = if b0 & 0x80 != 0 { -v } else { v };
    Some((i32::try_from(v).ok()?, p))
}

pub struct Export {
    class: i32,
    pub name: String,
    flags: u32,
    off: usize,
    pub size: usize,
}

pub struct Pkg<'a> {
    pub d: &'a [u8],
    pub version: u16,
    pub pariah: bool,
    names: Vec<String>,
    /// Object name of each import.
    imports: Vec<String>,
    pub exports: Vec<Export>,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub name: String,
    pub index: u32,
    pub ty: u8,
    /// Where the value starts (for a bool: the info byte, which holds it).
    pub at: usize,
    pub size: usize,
    pub flag: bool,
}

/// Where the names of a package come from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Written,
    Numbered,
}

impl<'a> Pkg<'a> {
    pub fn open(d: &'a [u8]) -> Option<Self> {
        Self::open_with(d, Names::Written)
    }

    /// A package of Deus Ex on the PlayStation 2: a name the game has built in is only its
    /// number, read as `#7731`. Names from the map come with their text.
    pub fn open_numbered(d: &'a [u8]) -> Option<Self> {
        Self::open_with(d, Names::Numbered)
    }

    fn open_with(d: &'a [u8], kind: Names) -> Option<Self> {
        if u32_at(d, 0)? != MAGIC {
            return None;
        }
        let ver = u16::from_le_bytes(d.get(4..6)?.try_into().ok()?);
        if !(61..=129).contains(&ver) && ver != COMMANDO {
            return None;
        }
        let pariah = d.get(6..8) == Some(&PARIAH.to_le_bytes());
        let f = |i: usize| u32_at(d, 12 + 4 * i).map(|v| v as usize);
        let (nn, no, ne, eo, ni, io) = (f(0)?, f(1)?, f(2)?, f(3)?, f(4)?, f(5)?);
        if nn > 200_000 || ne > 200_000 || ni > 200_000 {
            return None;
        }
        let mut names = Vec::with_capacity(nn);
        let mut p = no;
        for _ in 0..nn {
            if kind == Names::Numbered {
                let (number, q) = cidx(d, p)?;
                let text = usize::from(*d.get(q)?);
                let text = d.get(q + 1..q + 1 + text)?.strip_suffix(&[0]).filter(|t| !t.is_empty() && t.iter().all(|c| (0x20..0x7F).contains(c)));
                names.push(match text {
                    Some(t) => String::from_utf8_lossy(t).into_owned(),
                    None if number == 0 => "None".into(),
                    None => format!("#{number}"),
                });
                p = q + text.map_or(0, |t| t.len() + 2) + 4;
                continue;
            }
            let (len, q) = if pariah { (i32::from(u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?)) + 1, p + 2) } else { cidx(d, p)? };
            // Newer engines count a UTF-16 name with a minus.
            let wide = len < 0;
            let len = usize::try_from(len.unsigned_abs()).ok()?.checked_mul(if wide { 2 } else { 1 })?;
            if len > 512 {
                return None;
            }
            let s = d.get(q..q.checked_add(len)?)?;
            names.push(if wide {
                let units: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                String::from_utf16_lossy(&units)
            } else {
                s.iter().take_while(|&&c| c != 0).map(|&c| super::bethesda_cp1252(c)).collect()
            });
            p = q + len + 4;
        }
        let name = |i: i32| names.get(usize::try_from(i).ok()?).cloned();
        let mut imports = Vec::with_capacity(ni);
        let mut p = io;
        for _ in 0..ni {
            let (on, q) = if pariah {
                let (on, q) = cidx(d, p + 4)?;
                (on, cidx(d, cidx(d, q)?.1)?.1)
            } else {
                let (_, q) = cidx(d, p)?;
                let (_, q) = cidx(d, q)?;
                cidx(d, q + 4)?
            };
            imports.push(name(on)?);
            p = q;
        }
        let mut exports = Vec::with_capacity(ne);
        // Objects never share bytes, so together they are no larger than the file.
        let mut room = d.len();
        let mut p = eo;
        for _ in 0..ne {
            let (class, on, flags, q) = if pariah {
                let (on, q) = cidx(d, p)?;
                let flags = u32_at(d, q)?;
                let (_, q) = cidx(d, q + 4)?;
                let (class, q) = cidx(d, q + 4)?;
                (class, on, flags, q)
            } else {
                let (class, q) = cidx(d, p)?;
                let (_, q) = cidx(d, q)?;
                let mut q = q + 4;
                if ver == COMMANDO {
                    q = cidx(d, q)?.1;
                }
                let (on, q) = cidx(d, q)?;
                (class, on, u32_at(d, q)?, q + 4)
            };
            let (size, off, q) = if ver == COMMANDO {
                (u32_at(d, q)? as usize, u32_at(d, q + 4)? as usize, q + 8)
            } else {
                let (size, q) = cidx(d, q)?;
                let size = usize::try_from(size).ok()?;
                if size > 0 {
                    let (off, q) = cidx(d, q)?;
                    (size, usize::try_from(off).ok()?, q)
                } else {
                    (0, 0, q)
                }
            };
            if off.saturating_add(size) > d.len() {
                return None;
            }
            room = room.checked_sub(size)?;
            exports.push(Export { class, name: name(on)?, flags, off, size });
            p = q;
        }
        Some(Pkg { d, version: ver, pariah, names, imports, exports })
    }

    pub fn class(&self, e: &Export) -> &str {
        match e.class {
            0 => "Class",
            c => self.object_name(c),
        }
    }

    /// The name of the object a reference stands for: an import below 0, an export above.
    pub fn object_name(&self, r: i32) -> &str {
        match r {
            r if r < 0 => self.imports.get(r.unsigned_abs() as usize - 1).map_or("", String::as_str),
            r if r > 0 => self.exports.get((r - 1) as usize).map_or("", |x| x.name.as_str()),
            _ => "",
        }
    }

    pub fn has_name(&self, n: &str) -> bool {
        self.names.iter().any(|x| x == n)
    }

    /// The tagged properties of export `i` (0-based).
    pub fn props(&self, i: usize) -> Option<Vec<Prop>> {
        let e = self.exports.get(i)?;
        let d = self.d;
        let end = e.off + e.size;
        let mut p = e.off;
        if e.flags & if self.pariah { PARIAH_HAS_STACK } else { HAS_STACK } != 0 {
            let (node, q) = cidx(d, p)?;
            let (_, q) = cidx(d, q)?;
            p = q + if self.version == COMMANDO { 10 } else { 12 };
            if node != 0 {
                p = cidx(d, p)?.1;
            }
        }
        self.list(p, end).map(|(props, _)| props)
    }

    /// The properties from `p` on, up to and including `None`, and where they end.
    pub fn list(&self, mut p: usize, end: usize) -> Option<(Vec<Prop>, usize)> {
        let d = self.d;
        let mut out = vec![];
        while p < end {
            let (ni, q) = cidx(d, p)?;
            let name = self.names.get(usize::try_from(ni).ok()?)?.clone();
            if name == "None" {
                return Some((out, q));
            }
            let info_at = q;
            let info = *d.get(q)?;
            let mut q = q + 1;
            let ty = info & 0x0F;
            if ty == 10 {
                q = cidx(d, q)?.1; // struct name
            }
            let size = match (info >> 4) & 7 {
                0 => 1,
                1 => 2,
                2 => 4,
                3 => 12,
                4 => 16,
                5 => {
                    q += 1;
                    usize::from(*d.get(q - 1)?)
                }
                6 => {
                    q += 2;
                    usize::from(u16::from_le_bytes(d.get(q - 2..q)?.try_into().ok()?))
                }
                _ => {
                    q += 4;
                    u32_at(d, q - 4)? as usize
                }
            };
            let mut index = 0;
            if info & 0x80 != 0 && ty != 3 {
                let b = *d.get(q)?;
                if b < 0x80 {
                    index = u32::from(b);
                    q += 1;
                } else if b < 0xC0 {
                    index = u32::from(u16::from_be_bytes(d.get(q..q + 2)?.try_into().ok()?)) & 0x3FFF;
                    q += 2;
                } else {
                    index = u32::from_be_bytes(d.get(q..q + 4)?.try_into().ok()?) & 0x3FFF_FFFF;
                    q += 4;
                }
            }
            if ty == 3 {
                out.push(Prop { name, index: 0, ty, at: info_at, size: 0, flag: info & 0x80 != 0 });
                p = q;
                continue;
            }
            if q.saturating_add(size) > end {
                return None;
            }
            out.push(Prop { name, index, ty, at: q, size, flag: false });
            p = q + size;
        }
        None
    }

    /// Export index (0-based) an object property points at.
    pub fn target(&self, p: &Prop) -> Option<usize> {
        if p.ty != 5 {
            return None;
        }
        let (r, _) = cidx(self.d, p.at)?;
        (r > 0).then(|| r as usize - 1).filter(|&i| i < self.exports.len())
    }

    pub fn string(&self, p: &Prop) -> Option<String> {
        match p.ty {
            13 | 7 => {
                let (len, q) = cidx(self.d, p.at)?;
                let s = self.d.get(q..q + usize::try_from(len).ok()?)?;
                Some(super::bethesda::legacy_text(s.split(|&c| c == 0).next().unwrap_or_default()))
            }
            6 => self.names.get(usize::try_from(cidx(self.d, p.at)?.0).ok()?).cloned(),
            _ => None,
        }
    }
}

pub fn get<'p>(props: &'p [Prop], name: &str) -> Option<&'p Prop> {
    props.iter().find(|p| p.index == 0 && p.name.eq_ignore_ascii_case(name))
}

pub fn int(p: Option<&Prop>) -> Option<&Prop> {
    p.filter(|p| p.ty == 2 && p.size == 4)
}

pub fn float(p: Option<&Prop>) -> Option<&Prop> {
    p.filter(|p| p.ty == 4 && p.size == 4)
}
