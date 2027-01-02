//! Parts of made-up Unreal saves, for the tests of the readers.

/// A text after its length.
pub fn words(s: &str) -> Vec<u8> {
    [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
}

/// A property: its name, its type, what its type is about and its value.
pub fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
    [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
}

/// Properties up to the name that ends them.
pub fn list(parts: &[Vec<u8>]) -> Vec<u8> {
    [parts.concat(), words("None")].concat()
}

pub fn number(name: &str, n: i32) -> Vec<u8> {
    prop(name, "IntProperty", &[], &n.to_le_bytes())
}

/// Reads `d` cut short at every place and with every byte changed, to see that nothing panics.
pub fn cut_and_broken(d: &[u8], read: impl Fn(&[u8])) {
    for n in 0..d.len() {
        read(&d[..n]);
        let mut x = d.to_vec();
        x[n] ^= 0xFF;
        read(&x);
    }
}
