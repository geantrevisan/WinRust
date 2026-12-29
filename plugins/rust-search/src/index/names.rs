//! Builds the name arena anew with one copy of each name: a third to a half of a drive's names are repeated (`index.js`, `mod.rs`…).

/// An open addressed table of offsets into the arena it fills. It lives for one pass only, so it costs memory for a moment.
pub(super) struct Names {
    arena: Vec<u8>,
    table: Vec<(u32, u32)>, // half of the hash with the length, and the offset + 1; 0 = free
    mask: usize,
}

/// FNV-1a over the length and the bytes, its halves folded.
fn hash(name: &[u8]) -> u32 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ name.len() as u64;
    for &b in name { h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3); }
    (h ^ (h >> 32)) as u32
}

impl Names {
    /// `count` names of `bytes` in all, repeated ones included.
    pub(super) fn new(count: usize, bytes: usize) -> Self {
        let slots = (count + count / 3).max(16).next_power_of_two();
        Self { arena: Vec::with_capacity(bytes / 2), table: vec![(0, 0); slots], mask: slots - 1 }
    }

    /// Where the name is, put there if it is new. Only whole names are shared, so that a damaged file on the disk still shows.
    pub(super) fn put(&mut self, name: &[u8]) -> u32 {
        let h = hash(name);
        let key = h & 0xFFFF_0000 | name.len() as u32; // a name has at most 65535 bytes
        let mut at = h as usize & self.mask;
        loop {
            match self.table[at] {
                (_, 0) => break,
                (has, off) if has == key && self.arena[off as usize - 1..].starts_with(name) => return off - 1,
                _ => at = (at + 1) & self.mask,
            }
        }
        let off = u32::try_from(self.arena.len()).expect("live arena fits in u32");
        self.arena.extend_from_slice(name);
        self.table[at] = (key, off + 1);
        off
    }

    pub(super) fn into_arena(mut self) -> Vec<u8> {
        drop(std::mem::take(&mut self.table));
        self.arena.shrink_to_fit();
        self.arena
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn a_name_is_kept_once() {
        let mut n = Names::new(4, 40);
        let at: Vec<u32> = ["index.js", "index", "index.js", "INDEX.js", "é", "index"].iter().map(|s| n.put(s.as_bytes())).collect();
        assert_eq!((at[0], at[2], at[1]), (0, 0, at[5]));
        assert_eq!(n.into_arena(), "index.jsindexINDEX.jsé".as_bytes());
    }

    #[test]
    fn files_that_share_a_name_change_apart_and_survive_the_disk() {
        let mut idx = Index::new();
        for i in 0..5000u64 { idx.insert(100 + i, 5, if i % 2 == 0 { "index.js" } else { "package.json" }); }
        idx.shrink();
        assert_eq!(idx.arena.len(), "index.jspackage.json".len());
        idx.insert(100, 5, "main.rs");
        idx.remove(102);
        assert_eq!((idx.get(100), idx.get(102), idx.get(104), idx.len()), (Some((5, "main.rs")), None, Some((5, "index.js")), 4999));
        let mut b = Vec::new();
        idx.write_to(&mut b, 42, 1000).unwrap();
        let mut back = Index::read_from(&b).unwrap().0;
        assert_eq!((back.get(100), back.get(4000), back.len()), (idx.get(100), idx.get(4000), idx.len()));
        back.compact();
        assert_eq!((back.get(100), back.get(101), back.get(4000)), (idx.get(100), idx.get(101), idx.get(4000)));
    }

    #[test]
    fn a_file_of_the_version_before_is_read_and_made_smaller() {
        let mut idx = Index::new();
        for i in 0..100u64 { idx.insert(10 + i, 5, "same.txt"); }
        let mut b = Vec::new();
        idx.write_to(&mut b, 1, 2).unwrap();
        b[..8].copy_from_slice(b"RSIDX002");
        let back = Index::read_from(&b).unwrap().0;
        assert_eq!((back.arena.len(), back.len(), back.get(50)), (8, 100, Some((5, "same.txt"))));
    }
}
