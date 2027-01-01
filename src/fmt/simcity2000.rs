//! SimCity 2000 cities (`.SC2`): an IFF file whose parts are packed by runs of equal bytes. The
//! money, taxes and ordinances are in the `MISC` part, 1200 big-endian numbers. Places as
//! described by the OpenSC2K and SC2k-docs projects.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "SimCity 2000 city";
const MISC: usize = 4800;

const MONEY_MOST: i64 = OPEN;
/// Where each budget line starts: how many there are, then the rate now in force.
const TAXES: [(&str, usize); 3] = [("Residential", 0x77C), ("Commercial", 0x7E8), ("Industrial", 0x854)];
const FUNDING: [(&str, usize); 11] = [
    ("Police", 0x998), ("Fire", 0xA04), ("Health", 0xA70), ("Schools", 0xADC), ("Colleges", 0xB48), ("Roads", 0xBB4), ("Highways", 0xC20),
    ("Bridges", 0xC8C), ("Rail", 0xCF8), ("Subway", 0xD64), ("Tunnels", 0xDD0),
];
const LEVELS: [&str; 4] = ["None", "Easy", "Medium", "Hard"];
const ORDINANCES: [&str; 20] = [
    "1% Sales Tax", "1% Income Tax", "Legalized Gambling", "Parking Fines", "Volunteer Fire Dept.", "Public Smoking Ban", "Free Clinics",
    "Junior Sports", "Pro-Reading Campaign", "Anti-Drug Campaign", "CPR Training", "Neighborhood Watch", "Tourist Advertising",
    "Business Advertising", "City Beautification", "Annual Carnival", "Energy Conservation", "Nuclear Free Zone", "Homeless Shelter", "Pollution Controls",
];

/// Where the data of the part called `name` starts, and its length.
fn part(d: &[u8], name: &[u8; 4]) -> Option<(usize, usize)> {
    let mut at = 12;
    while let Some(head) = d.get(at..at + 8) {
        let len = u32::from_be_bytes(head[4..].try_into().ok()?) as usize;
        if d.len() - (at + 8) < len {
            return None;
        }
        if head[..4] == *name {
            return Some((at + 8, len));
        }
        at += 8 + len;
    }
    None
}

/// A byte up to 127 is that many bytes as they are; from 129 on, the next byte 2 to 128 times.
fn unpack(mut d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(MISC);
    while let Some((&n, rest)) = d.split_first() {
        let n = usize::from(n);
        if n < 128 {
            out.extend(rest.get(..n)?);
            d = &rest[n..];
        } else {
            out.resize(out.len() + n - 127, *rest.first()?);
            d = &rest[1..];
        }
        if out.len() > MISC {
            return None;
        }
    }
    Some(out)
}

fn pack(d: &[u8]) -> Vec<u8> {
    let (mut out, mut plain) = (Vec::new(), 0);
    let mut at = 0;
    while at <= d.len() {
        let run = d[at..].iter().take(128).take_while(|&&b| b == d[at]).count();
        if run >= 2 || at == d.len() || at - plain == 127 {
            if at > plain {
                out.push((at - plain) as u8);
                out.extend(&d[plain..at]);
            }
            plain = at;
        }
        if run >= 2 {
            out.extend([(run + 127) as u8, d[at]]);
            at += run;
            plain = at;
        } else {
            at += 1;
        }
    }
    out
}

/// The file with its numbers replaced.
fn put_back(d: &[u8], misc: &[u8]) -> Vec<u8> {
    let Some((at, len)) = part(d, b"MISC") else { return d.to_vec() };
    if unpack(&d[at..at + len]).as_deref() == Some(misc) {
        return d.to_vec();
    }
    let packed = pack(misc);
    let mut out = d[..at - 4].to_vec();
    out.extend((packed.len() as u32).to_be_bytes());
    out.extend(packed);
    out.extend(&d[at + len..]);
    let whole = out.len() as u32 - 8;
    out[4..8].copy_from_slice(&whole.to_be_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"FORM") && d.get(8..12) == Some(b"SCDH")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let misc = part(d, b"MISC").filter(|_| looks(d)).and_then(|(at, len)| unpack(&d[at..at + len])).filter(|m| m.len() == MISC);
    let misc = misc.ok_or(problem!(OtherFile, "This is not a SimCity 2000 city"))?;
    let int = |at: usize| i64::from(i32::from_be_bytes(misc[at..at + 4].try_into().expect("four bytes")));
    let mut b = Builder::new(&misc);
    b.inside(d, put_back);
    b.big_endian = true;
    if let Some((at, len)) = part(d, b"CNAM") {
        // The first byte is a length the game does not always fill in.
        let name: String = d[at..at + len].iter().skip(1).take_while(|&&c| c != 0).map(|&c| c as char).collect();
        b.info(&["City", "Name"], name);
    }
    b.info(&["City", "Year"], int(0xC) + int(0x10) / 300);
    b.info(&["City", "Population"], int(0x1020) + int(0x102C));
    b.ranged(&["City", "Money"], 0x14, Kind::I32, int(0x14).min(0), MONEY_MOST.max(int(0x14)));
    b.named(&["City", "Difficulty"], 0x1C, Kind::I32, &LEVELS);
    b.tick(&["City", "No disasters"], 0x1000, Kind::I32, 0);
    for (i, zone) in TAXES.iter().enumerate() {
        b.ranged(&["Demand", zone.0], 0x718 + 4 * i, Kind::I32, -2000, 2000);
        b.ranged(&["Taxes", zone.0], zone.1 + 4, Kind::I32, 0, 20);
    }
    for (name, at) in FUNDING {
        b.ranged(&["Funding", name], at + 4, Kind::I32, 0, 100);
    }
    for (i, name) in ORDINANCES.iter().enumerate() {
        b.tick(&["Ordinances", name, "In force"], 0xFA0, Kind::I32, i as u32);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut misc = vec![0u8; MISC];
        for (at, v) in [(0xC, 1900i32), (0x10, 3000), (0x14, 20_000), (0x1C, 2), (0x718, -500), (0x780, 7), (0x99C, 100), (0xFA0, 1 << 4), (0x102C, 1410)] {
            misc[at..at + 4].copy_from_slice(&v.to_be_bytes());
        }
        for (i, b) in misc[0x1F0..0x3F0].iter_mut().enumerate() {
            *b = i as u8;
        }
        let packed = pack(&misc);
        assert_eq!(unpack(&packed).unwrap(), misc);
        let mut d = b"FORM\0\0\0\0SCDHCNAM\0\0\0\x20\x1FNew City".to_vec();
        d.resize(52, 0);
        d.extend(b"MISC");
        d.extend((packed.len() as u32).to_be_bytes());
        d.extend(packed);
        d.extend(b"ALTM\0\0\0\x02ab");
        let whole = d.len() as u32 - 8;
        d[4..8].copy_from_slice(&whole.to_be_bytes());
        d
    }

    #[test]
    fn money_taxes_and_ordinances_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/City/Name").unwrap(), "New City");
        assert_eq!(doc.view.pointer("/City/Year").unwrap(), 1910);
        assert_eq!(doc.view.pointer("/Ordinances/Volunteer Fire Dept./In force").unwrap(), true);
        assert!(doc.set("/Taxes/Residential", 21.into()).is_err());
        doc.set("/City/Money", 1_000_000.into()).unwrap();
        doc.set("/Ordinances/Junior Sports/In force", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32::from_be_bytes(out[4..8].try_into().unwrap()) as usize, out.len() - 8);
        assert!(out.ends_with(b"ALTM\0\0\0\x02ab"));
        let (at, len) = part(&out, b"MISC").unwrap();
        let misc = unpack(&out[at..at + len]).unwrap();
        assert_eq!(misc[0x14..0x18], 1_000_000i32.to_be_bytes());
        assert_eq!(misc[0xFA0..0xFA4], (1i32 << 4 | 1 << 7).to_be_bytes());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
