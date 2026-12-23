//! Detection, decoding and re-encoding of save-file containers.
//!
//! A save is modelled as a stack of `Layer`s (compression / encoding / encryption
//! wrappers) around a final `Content` (JSON, a structured tree, text or raw bytes).
//! Decoding peels layers off one at a time; encoding re-applies them in reverse so
//! the saved file has the same shape the game expects.

pub use crate::json_text::Layout;
use crate::fmt;
use crate::pickle;
use crate::tree::TreeDoc;
use crate::i18n::tx;
use base64::{engine::general_purpose::STANDARD, Engine};
// bufread decoders hand back the unread remainder, so we can detect trailing data.
use flate2::{bufread::GzDecoder, bufread::ZlibDecoder, write::GzEncoder, write::ZlibEncoder, Compression};
use serde_json::Value;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

const HERO_ENTRY: &str = r"entity_data\ent.xml";
const MAX_LAYERS: usize = 10;
const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Extra information for decoding: a password for encrypted saves, which entry of a
/// zip archive to open, and the file extension (some formats are only trusted by it).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub password: Option<String>,
    pub zip_entry: Option<String>,
    pub ext: String,
    /// Where the file is: RE Engine saves are keyed to the Steam account in their path.
    pub path: Option<std::path::PathBuf>,
    /// A checksum the player chose to keep fixed (Tools › Find checksum).
    pub sum: Option<fmt::sumfind::Sum>,
    /// How the player chose to open the file (File › Open as), when not as detected.
    pub read_as: ReadAs,
    /// The game screen the player picked, for a save that fits more than one.
    pub screen: Option<crate::game_ui::Game>,
    /// How many values a tree may hold, from the memory that was free when the file was first
    /// opened. Reading it again (to check a save) must not give up on it, or read it another
    /// way, because less is free now.
    pub most_values: Option<u64>,
}

/// File › Open as: another way to read a file than the one the editor picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadAs {
    /// As the editor reads it on its own.
    #[default]
    Detected,
    /// As detected, but without a game screen (for a screen meant for another game).
    NoScreen,
    /// Unpacked as usual, then the data inside shown as bytes.
    Unpacked,
    /// The whole file as text (as bytes when it isn't text).
    Text,
    /// The file's own bytes, nothing unpacked.
    Bytes,
}

impl Options {
    pub fn for_path(path: &std::path::Path) -> Self {
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        // A Game Pass blob is named by a GUID: take the extension from the name the game gave it.
        #[cfg(not(target_arch = "wasm32"))]
        if ext.is_empty() {
            if let Some(n) = crate::xgp::logical_name(path) {
                ext = n.rsplit_once('.').map(|(_, e)| e.to_lowercase()).filter(|e| !e.contains('/')).unwrap_or_default();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let sum = fmt::sumfind::remembered(path);
        #[cfg(target_arch = "wasm32")]
        let sum = None;
        Self { ext, path: Some(path.to_path_buf()), sum, most_values: Some(crate::memory::most_values()), ..Default::default() }
    }

    /// These options with the zip entry that was opened named, so the file reads back from
    /// the same entry. Without it the entry is picked again by size, and an edit that makes
    /// the opened entry smaller than another one would read back as that other one.
    pub fn pinned(&self, layers: &[Layer]) -> Self {
        let mut o = self.clone();
        if o.zip_entry.is_none() {
            o.zip_entry = layers.iter().find_map(|l| match l {
                Layer::ZipEntry { name, .. } => Some(name.clone()),
                Layer::Packed(p) => p.entry().map(str::to_string),
                _ => None,
            });
        }
        o
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Ren'Py `.save` zip. Holds the original archive so every other entry
    /// (screenshot, metadata, signatures) is copied back untouched.
    RenpyZip { archive: Arc<Vec<u8>>, signed: bool },
    /// Ren'Py `persistent` file: zlib data followed by signature lines over the
    /// uncompressed data. Ren'Py silently discards it if the signature is wrong.
    RenpyPersistent { signed: bool },
    /// One file inside a zip archive; every other entry is copied back untouched.
    ZipEntry { archive: Arc<Vec<u8>>, name: String },
    /// UTF-8 byte-order mark in front of the text.
    Utf8Bom,
    /// JSON text behind a .NET 7-bit length prefix (Sea of Stars).
    LenJson,
    /// Heroes of Might and Magic: Olden Era: the game's state among other length-prefixed parts.
    OldenEra { around: fmt::olden_era::Around },
    /// 9 Kings: JSON whose values are JSON again, kept in strings.
    NineKings,
    /// Content Warning: named JSON parts joined by `|` under a version line.
    ContentWarning,
    /// Plain names and values in a small layout of their own (see `fmt::forms`).
    Form(&'static fmt::forms::Form),
    /// JSON with every character XORed with 0x81 (The Messenger).
    CharXor { key: u32, tail: Vec<u8> },
    /// JSON text followed by NUL bytes (SnowRunner's `CompleteSave.cfg` ends in one).
    NulPadded(usize),
    /// UTF-16 text (converted to UTF-8 for editing), with or without a byte-order mark.
    Utf16 { big_endian: bool, bom: bool },
    /// Text in an older code page (its name, such as `Shift_JIS`).
    CodePage(&'static str),
    /// gzip stream (magic 1F 8B).
    Gzip,
    /// Raw zlib stream.
    Zlib,
    /// Headerless deflate (Balatro `.jkr`, LÖVE `love.data.compress("deflate")`).
    Deflate,
    Zstd,
    Lz4,
    Snappy,
    /// gzip in a file kept at one size, filled up with zeros (Windbound); the number is that size.
    PaddedGzip(usize),
    /// Bloons TD 5: `DGDATA`, a checksum and JSON text with a small number added to each byte.
    Bloons,
    /// A 12-byte header (12, unpacked size, packed size) and one zlib stream (Wandering Sword).
    SizedZlib,
    /// Bravely Default II: `SAVE`, 1, the unpacked size, then a zlib stream around a GVAS save.
    SaveZlib,
    /// Stellar Blade's EVAS v1: an 8-byte prefix, the GVAS save, then a CRC-32 of the save.
    Evas,
    /// Dragon's Dogma: Dark Arisen: a 32-byte header and one zlib stream of XML in a 512 KB file.
    Ddda,
    /// Prey (2017): RC4 over zlib chunks and an MD5'd XMLCPB header.
    Prey(fmt::prey::Packed),
    /// Lords of the Fallen (2023): zlib chunks behind an Unreal header, CRC-32 at the end.
    Lotf(fmt::lotf::Packed),
    /// Crime Boss: Rockay City: JSON in a zlib stream inside an Unreal save.
    CrimeBoss(fmt::crime_boss::Packed),
    Wuchang(fmt::wuchang::Packed),
    /// Lost Eidolons: JSON whose CRC-32 is in the file's name, so it stays the same.
    KeptCrc(fmt::kept_crc::Packed),
    /// Ace Combat 8: the packed property lists inside the save, with their checksum.
    Ac8(fmt::ac8::Packed),
    /// RollerCoaster Tycoon 2 saved game: the park chunk, scrambled cash, file sum.
    Sv6(fmt::sv6::Packed),
    /// RollerCoaster Tycoon (1) saved game: the whole file is run-length packed, with 4 bytes after it.
    Sv4(fmt::sv4::Packed),
    /// Legend of Grimrock `savegameNN.sav`: `GRIM`, a version, the size and a zlib stream of chunks.
    Grimrock(fmt::grimrock::Packed),
    /// Legend of Grimrock II: the same without the size.
    Grimrock2(fmt::grimrock2::Packed),
    /// OpenTTD `.sav`: a compression tag (zlib, xz or zstd) and a version, shown as an unpacked `OTTN` file.
    Ottd(fmt::ottd::Packed),
    /// Underrail `global.dat`: a 24-byte header kept as it is, then gzip around a .NET message.
    Underrail(fmt::underrail::Packed),
    /// Homeworld: Deserts of Kharak: a row of LZ4 chunks around JSON text.
    Lz4Net(fmt::lz4net::Packed),
    /// Final Fantasy VIII on PC: a length, then LZSS around the 8 KiB PlayStation-style block.
    Ff8Pc(fmt::ff8pc::Packed),
    /// GreedFall `.fsav`: a 168-byte header and a trailing preview kept, gzip around a PSSG world.
    GreedFall(fmt::greedfall::Packed),
    /// Star Wars Jedi: Fallen Order: the zlib-packed actor records behind the GVAS header.
    JediFo(fmt::jedi::Packed),
    Xz,
    Bzip2,
    /// Euro / American Truck Simulator "ScsC" file: zlib data under AES-256-CBC. Written back
    /// as the plain text the game also reads.
    Scsc,
    /// Metal Gear Solid V save: XOR stream keyed by the MD5 of the file's name.
    Mgsv { key: &'static str },
    /// Plain standard base64 text.
    Base64,
    /// Base64 wrapped into fixed-width lines.
    Base64Lines { width: usize, crlf: bool },
    /// LZString `compressToBase64` (RPG Maker MV `.rpgsave`, Twine/SugarCube).
    LzString,
    /// zlib bytes stored as one UTF-8 char per byte (RPG Maker MZ `.rmmzsave`).
    RpgMzZlib,
    /// JavaScript `escape()` encoding (TyranoScript / TyranoBuilder `.sav`).
    JsEscape,
    /// JavaScript `encodeURIComponent()` encoding (newer TyranoScript `.sav`).
    UriEscape,
    /// Every byte XORed with a single key (simple obfuscation).
    Xor(u8),
    /// XOR with a repeating text key some games are known to use (Slay the Spire: "key").
    XorKey(String),
    /// A JSON save encrypted with a key built into the game (Megabonk, Eiyuden Chronicle,
    /// Suikoden I & II HD).
    Keyed(fmt::keyed::Wrap),
    /// A PNG with the data in a private zlib chunk (mGBA save states: `gbAs`).
    PngChunk { png: Arc<Vec<u8>>, chunk: [u8; 4] },
    /// A plain header in front of a JSON save (Last Epoch's `EPOCH`; Enter the Gungeon's
    /// `version: 0` line, after which the JSON is XORed with the game's key). The header is kept.
    Header { head: Arc<Vec<u8>>, key: &'static str, label: &'static str },
    /// Dark Souls: Prepare to Die Edition character slot, shown in the Remastered layout.
    Ptde,
    /// Clicker Heroes (Steam): a fixed text key, then the JSON raw-deflated and written as base64.
    /// The save's text is zlib when true (current versions), bare deflate when false.
    ClickerHeroes(bool),
    /// Final Fantasy XVI: a PNG whose `faTh` chunk is an archive of XORed zlib streams that use
    /// a dictionary from the game; `entry` is the save being edited.
    Ff16 { png: Arc<Vec<u8>>, entry: usize, name: String },
    /// Kingdom Hearts HD 1.5+2.5 ReMIX (PC): a PNG whose `sqEX` chunk holds the save slots;
    /// `entry` is the slot being edited.
    KhPng { png: Arc<Vec<u8>>, entry: usize, name: String },
    /// A bundle of named files (Barotrauma `.save`: UTF-16 name, length, bytes, …).
    FileBundle { files: Arc<Vec<(String, Vec<u8>)>>, name: String },
    /// Palworld `.sav`: header + zlib (once or twice) around an Unreal GVAS save.
    Palworld { double: bool },
    /// Palworld 0.6+ `.sav`: the same header ("PlM1") around Oodle-compressed GVAS data.
    PalworldOodle,
    /// Subnautica 2 `.sav`: a GSWU wrapper around an Unreal save with Oodle blocks; the current
    /// save's data is the plain part.
    Sn2(Arc<fmt::sn2::Layout>),
    /// Atomic Heart `.sav`: SaveExtension slot whose data is Oodle blocks plus a SHA-1.
    AtomicHeart(Arc<fmt::atomic_heart::Layout>),
    /// Deathloop `save.dloop`: a checksummed header and the JSON state as one Oodle stream.
    Deathloop(Arc<fmt::deathloop::Layout>),
    /// Oblivion Remastered `.sav`: Unreal saves and Oodle blocks around a classic `.ess`.
    OblivionRemastered(Arc<fmt::oblivion_remastered::Layout>),
    /// Phantom Blade Zero `PBZSaveGame.sav`: AES-GCM sealed slots of JSON (zlib or Oodle).
    Pbz(Arc<fmt::pbz::Layout>),
    /// Red Dead Redemption (PC, PS4, Switch): AES records with a CRC-32.
    Rdr1,
    /// Red Dead Redemption 2 (PC): AES `RSAV` data with a checksum per frame.
    Rdr2,
    /// Grand Theft Auto V story save (AES, checksum).
    Gta5,
    /// Final Fantasy IX (Steam): every section of SavedData_ww.dat encrypted on its own.
    Ff9,
    /// Persona 5 Royal (PC): encrypted, zlib-packed game data; `head` is the file up to the data, decrypted.
    P5r { head: Arc<Vec<u8>> },
    /// Persona 5 Royal data from the PS4 version, laid out like a PC save; the data as it was.
    P5rConsole(Arc<Vec<u8>>),
    /// The log of a Minecraft Bedrock world's database, with the local player taken from it.
    BedrockLog(fmt::bedrock_db::Log),
    /// Final Fantasy XII (PC): RC4 over zlib; `turn` picks the key.
    Ff12 { turn: u32 },
    /// Final Fantasy XIII (PC): the plain header, then 8-byte blocks encrypted one by one.
    Ff13 { head: Arc<Vec<u8>> },
    /// Final Fantasy Resonance: an SVHD header, then AES-256-ECB encrypted Unreal data.
    Ffr { head: Arc<Vec<u8>> },
    /// Metro `.player`: "artm" + build string, one LZ4 block, CRC-32.
    MetroPlayer { head: Arc<Vec<u8>> },
    /// Dishonored (2012): sections of Unreal Engine 3 zlib chunks, unpacked one after another.
    Ue3Pkg(Arc<fmt::ue3pkg::Layout>),
    /// BioShock Infinite: MD5 header, Unreal Engine 3 zlib chunks unpacked in place.
    Bioshock { chunks: Arc<fmt::bioshock::Chunks> },
    /// Final Fantasy XV `.save`: AES-192, shuffled blocks and a tweak; `foot` is the plain footer.
    Ffxv { foot: Arc<Vec<u8>> },
    /// Forspoken `.save`: the same layer with its own key, and an MD5 of the payload.
    Forspoken { foot: Arc<Vec<u8>> },
    /// Trails to Azure / Ao no Kiseki KAI: a zstd frame, or (KAI) AES over the converted payload.
    Ao { kai: Option<Arc<Vec<u8>>> },
    /// Dragon Quest XI S: an 8-byte header kept as it is, AES-256-ECB data with a CRC-32.
    Dq11 { header: Arc<Vec<u8>> },
    /// Koei Tecmo PC saves (Dynasty Warriors 8 XL, Pirate Warriors 3 and 4, Persona 5 Strikers).
    Koei(fmt::koei::Wrap),
    /// Torchlight III: an Unreal save whose one `JsonString` property holds the whole save as JSON text.
    Torchlight(Arc<fmt::torchlight::Wrap>),
    /// Chronicon character: hex text; section `c` is opened as bytes.
    Chronicon(Arc<fmt::chronicon::Wrap>),
    /// Sword Art Online: Fatal Bullet: AES-256-ECB blocks, optional HMAC-SHA1 tail.
    Saofb { tail: Arc<Vec<u8>> },
    /// Cult of the Lamb: `E`, a key and IV of its own, then AES-128-CBC data.
    CotlSeal(fmt::cotl::Sealed),
    /// Cult of the Lamb 1.5 and later: MessagePack in LZ4 blocks.
    CotlBlocks(Arc<fmt::cotl::Blocks>),
    /// Cult of the Lamb on Apple devices: `ZB` in front of a gzip stream.
    CotlZb,
    /// Dragon Quest Builders 2 common data: an `aerC` header and one zlib stream. The whole file is kept.
    Dqb2 { header: Arc<Vec<u8>> },
    /// Death Stranding 2: XORed chunks, the game data in LZ4 pieces with an MD5.
    Ds2(Arc<fmt::ds2::Wrap>),
    /// Death Stranding: sizes header, XOR, Oodle Kraken image with an MD5.
    Ds1(Arc<fmt::ds1::Wrap>),
    /// Control (Remedy): two u32 versions, then a CRC-32 of the rest.
    RemedyCrc { head: [u8; 8] },
    /// Prince of Persia: The Lost Crown: a head, then a name and a JSON text in gzip.
    LostCrown(fmt::lost_crown::Wrap),
    /// Yakuza (Dragon Engine): XORed JSON and a check of it at the end.
    Rgg(fmt::rgg::Wrap),
    /// BioShock Remastered: zlib blocks unpacked in place, packed back into the same space.
    Rgmh { original: Arc<Vec<u8>>, blocks: Arc<fmt::rgmh::Blocks> },
    /// Cairn (The Game Bakers) "COPECK" slot: a fixed-size pack of named files; one of them
    /// is edited in place (`at`, `size`).
    Copeck { pack: Arc<Vec<u8>>, name: String, entry: usize },
    /// Metro auto save: "DEZP", three sections of LZ4 blocks, CRC-32.
    MetroDezp { layout: Arc<fmt::metro::Dezp> },
    /// Hogwarts Legacy: the game's SQLite database, kept Oodle-compressed in the save's
    /// `RawDatabaseImage` byte array (uncompressed in early saves: `block` 0). `head` is the save up to the array's data (its size
    /// fields at `size_at` and `count_at`), `tail` everything after it.
    HogwartsDb { head: Arc<Vec<u8>>, size_at: usize, count_at: usize, tail: Arc<Vec<u8>>, block: u64 },
    /// Easy Save 3 (Unity) AES-128-CBC encryption.
    Es3 { password: String, iv: Vec<u8> },
    /// KiriKiri's scrambled or packed text, and a picture in front of it.
    KiriKiri { wrap: fmt::kirikiri::Wrap, original: Arc<Vec<u8>> },
    /// Godot `FileAccess.open_compressed`, and packed resources.
    GodotPack { info: fmt::godot_pack::Info, original: Arc<Vec<u8>> },
    /// Godot `FileAccess.open_encrypted_with_pass`.
    GodotEnc(fmt::crypto::GodotEnc),
    /// Terraria player (`.plr`) encryption.
    Terraria,
    /// Supergiant (Hades, Hades II) `.sav`: checksummed header + LZ4 game state.
    Supergiant { header: Arc<Vec<u8>> },
    /// One `USER_DATA` entry of a FromSoftware save (Elden Ring, Dark Souls, Sekiro):
    /// MD5-checked and, in Dark Souls II/III, AES-encrypted.
    Bnd4 { archive: Arc<Vec<u8>>, name: String, key: Option<[u8; 16]>, iv: Vec<u8> },
    /// One chunk of a Minecraft region file (`.mca`).
    Region { archive: Arc<Vec<u8>>, index: usize, kind: u8 },
    /// Hollow Knight `user*.dat`: .NET string of base64 AES-encrypted JSON.
    HollowKnight,
    FalloutShelter,
    /// Axiom Verge (Steam) saves: AES-128-CBC XML with the game's fixed key.
    AxiomVerge,
    /// This War of Mine: a zlib stream with a CRC-32; the bytes in front of it.
    ThisWarOfMine([u8; 12]),
    /// Split Fiction `SaveData.Split`: text flags and counters shown as booleans and numbers.
    SplitFiction(Arc<fmt::splitfiction::Layout>),
    /// Potion Craft `.pcsave`: base64 lines of XORed JSON, one JSON array.
    PotionCraft,
    Wreckfest,
    /// JSON with bare `Infinity` / `NaN` numbers (Unity and .NET writers).
    NonFinite,
    /// Bloodstained: Ritual of the Night: GVAS XORed with a counter key stream.
    Bloodstained { tail: Arc<Vec<u8>> },
    /// World War Z profile files: zlib with the first four bytes XORed (key from the file name).
    Wwz { seed: u8 },
    /// PAYDAY 2 profile: XOR key stream, MD5 blocks and a typed dictionary (the decoded file is kept to rebuild the save).
    Payday2 { plain: Arc<Vec<u8>> },
    /// Hyper Light Drifter: hex header, then base64 of a JSON text with a trailing NUL.
    HyperLightDrifter { head: Arc<Vec<u8>>, json: Arc<Vec<u8>> },
    /// Don't Starve: `KLEI     1D`, base64, a 16-byte header and a zlib stream of Lua text.
    DontStarve,
    /// Geometry Dash `.dat`: XOR 11, URL-safe base64, gzip; the original file is kept for its gzip header.
    GeometryDash { original: Arc<Vec<u8>> },
    /// CrossCode `cc.save`: JSON whose slots are passphrase-encrypted JSON strings; the original keeps unchanged slots' bytes.
    CrossCode { original: Arc<Vec<u8>> },
    /// Mad Max: XOR key, integrity value kept by carrying its difference; the decoded file is kept to rebuild the save.
    MadMax { plain: Arc<Vec<u8>> },
    /// Every byte one less than the real one (Aliens: Fireteam Elite).
    Shifted,
    /// Cookie Clicker save text (base64): the decoded text and how it was wrapped are kept to patch values back.
    CookieClicker { wrap: fmt::cookieclicker::Wrap, plain: Arc<Vec<u8>> },
    /// Hotline Miami: the file bundle holding `saves.dat`; the original is kept for every other byte.
    HotlineMiami { original: Arc<Vec<u8>> },
    /// A game's own header around zlib or gzip data (one of its parts is opened).
    Packed(Arc<fmt::packed::Packed>),
    /// XOR with a repeating key that was worked out from the text itself.
    XorFound(fmt::xorguess::Key),
    /// Base64 text with something in front of it or white space after it.
    Base64Text { head: String, tail: String },
    /// JSON with bare values in objects (Inscryption): they get made-up keys while editing.
    LooseJson,
    /// Dead Island: level, health and money patched into the flat binary (the original bytes are kept).
    DeadIsland { original: Arc<Vec<u8>> },
    /// Persona 3 Reload Steam save (XOR key and bit permutation over a GVAS file).
    P3rSteam,
    /// Antimatter Dimensions export text (platform index, three letter version).
    Antimatter { kind: u8, version: String },
    /// JSON held in JSON strings: the pointers of the strings opened, and the file as it was read.
    NestedJson { paths: Vec<String>, original: Arc<Vec<u8>> },
    /// Capcom RE Engine "Mandarin" encryption (index into `mandarin::GAMES`, user id); the
    /// original file supplies the header and footer bytes when writing it back.
    Mandarin { original: Arc<Vec<u8>>, game: usize, user: u64 },
    /// Capcom RE Engine "Lime" encryption (Resident Evil 4, 2023): the file it came from (for
    /// its key banks) and the user id.
    Lime { original: Arc<Vec<u8>>, user: u64 },
    /// Capcom RE Engine "Autostrong" encryption (Resident Evil 2, 3, 7, Village, Devil May
    /// Cry 5): one key per game (index into `autostrong::GAMES`), checksum written again.
    Autostrong { game: usize },
    /// Capcom RE Engine save that isn't encrypted (`DSSS`, flags 0: Monster Hunter Rise before
    /// its 2023 update): the MurmurHash3 at the end, written again.
    DsssPlain,
    /// Borderlands 4: AES-256-ECB under the Steam account's key around zlib, Adler-32 and length.
    Bl4 { user: Vec<u8> },
    /// Animal Crossing: New Horizons: AES-CTR with the key in the header file beside the save.
    Acnh { header: Vec<u8> },
    /// Samurai Warriors 5: AES-128-CBC keyed by the Steam account number, the IV seed kept.
    Sw5 { account: u32, seed: u32 },
    /// Middle-earth: Shadow of War: AES-256-CBC keyed by the user id, the CRC-32 of the plain data in the header.
    Sow { user: u32 },
    /// DOOM Eternal: AES-128-GCM keyed by the SteamID64 and the file's name.
    DoomEternal { steam: u64, nonce: [u8; 12], name: String },
    /// Kingdom Come: Deliverance `.whs`: zlib pieces of 32 KB and a 64-byte trailer.
    Kcd(fmt::kcd::Packed),
    /// Capcom RE Engine "Citrus" encryption (Monster Hunter Rise on Steam): the file it came
    /// from (for its block keys), the curve and the Steam ID.
    Citrus { original: Arc<Vec<u8>>, curve: usize, steam: u64 },
    /// A Windows registry export (Unity PlayerPrefs): its values as JSON.
    RegFile(Arc<fmt::regfile::Meta>),
    /// A Flash / AIR shared object (`.sol`): the original file, whose values are replaced.
    Sol { original: Arc<Vec<u8>> },
    /// The Long Dark slot file: LZF JSON holding more LZF/base64 and JSON-in-string levels.
    Tld { wrapped: fmt::tld::Wrapped },
    /// Civilization VII: header, chunked zlib, footer.
    Civ7 { info: fmt::civ7::Info },
    /// Astroneer container: zlib streams of a GVAS file.
    Astroneer,
    /// A 4-byte length in front of a GVAS save (King's Bounty II inside its zlib chunks).
    SizePrefixedGvas,
    /// Satisfactory: a header, then zlib chunks.
    Satisfactory { info: fmt::uepack::SatInfo },
    /// Stoneshard `data.sav`: zlib, JSON, then an MD5 with a salt made from the folder names.
    Stoneshard { salt: String },
    /// Minecraft Dungeons: `D001` header, AES-256-ECB, JSON.
    Mcd,
    /// No Man's Sky: LZ4 chunks around a JSON text whose keys are scrambled.
    Nms { scrambled: bool },
    /// Final Fantasy Pixel Remaster slot: base64, Rijndael-256, deflate, JSON with JSON in strings.
    Ffpr { wrapped: fmt::tld::Wrapped, bom: bool },
    /// Haxe serialization (OpenFL and HaxeFlixel saves): the original text, whose values are
    /// replaced.
    Haxe { original: Arc<Vec<u8>> },
    /// Dead Cells: the 59-byte header; the chunks are packed again under a new SHA-1.
    DeadCells { header: Arc<Vec<u8>> },
    /// One save on a PlayStation memory card image: the image, where the raw card starts in
    /// it, and the save's blocks.
    Ps1Card { image: Arc<Vec<u8>>, offset: usize, blocks: Vec<usize> },
    /// Koei Tecmo "Katana" encryption: the game and the whole save decrypted (header and keys).
    Katana { kind: fmt::katana::Kind, plain: Arc<Vec<u8>> },
    /// LEGO Batman: Legacy of the Dark Knight: the whole save RC4-encrypted (an Unreal GVAS save).
    LegoTt,
    /// Attack on Titan 3: one AES-encrypted JSON chunk file; the original file is kept to put the edit back.
    Aot3 { original: Arc<Vec<u8>> },
    /// A checksum found with Tools › Find checksum, written again on save.
    Sum(fmt::sumfind::Sum),
    /// One file on a PlayStation 2 memory card image: the image and the file.
    Ps2Card { image: Arc<Vec<u8>>, file: fmt::memcard::Ps2File },
    /// A console save unpacked by its patch file's own codes (decrypt, decompress), packed
    /// again by the rest of them; `var` is the unpacked stream shown, if the codes made one.
    Apollo { id: String, file: String, var: Option<String>, original: Arc<Vec<u8>> },
    /// A Nexus `.DCI` Dreamcast save: the card's directory entry in front of the blocks.
    Dci { header: Arc<Vec<u8>> },
    /// A Dreamcast VMS file: its header CRC (at `off`) shows as zeros and is written on save.
    Vms { off: usize },
    /// A GBA or GameCube save exported by a cheat cartridge or a card tool.
    Cart { kind: fmt::cartsave::Kind, original: Arc<Vec<u8>> },
    /// One game on a Nintendo 64 Controller Pak that holds several.
    Pak { image: Arc<Vec<u8>>, game: fmt::mpk::Game },
    /// A single PS1/PS2 save exported by a cheat device or PC tool; `name` is the file open.
    PsSave { kind: fmt::pssave::Kind, original: Arc<Vec<u8>>, name: String },
    /// A single Sega Saturn save exported by a PC or flash-cart tool.
    Saturn { kind: fmt::saturn::Kind, original: Arc<Vec<u8>>, name: String },
    /// One save in a Saturn backup memory image, written back to the bytes it was read from.
    SaturnImage { kind: fmt::saturn::Image, image: Arc<Vec<u8>>, save: fmt::saturn::Save },
    /// FANTASIAN Neo Dimension `root.json`: one encrypted record of it.
    Fantasian { original: Arc<Vec<u8>>, record: fmt::fantasian::Record },
    /// Kingdom Hearts III (PC): AES under the owner's account id, a CRC and an MD5.
    Kh3 { account: String },
    /// DeSmuME `.dsv`: the footer after the raw DS save, kept as it is.
    Dsv { footer: Arc<Vec<u8>> },
    /// Action Replay Max DS `.duc`: 500 bytes of its own before the raw DS save, kept as they are.
    Duc { header: Arc<Vec<u8>> },
    /// Civilization V `.Civ5Save`: an uncompressed header, then the game as one zlib stream
    /// cut into chunks of up to 64 KiB, each after its u32 length (`chunked`; very old saves
    /// may hold one plain stream), then (older builds) a trailer kept as it is.
    Civ5 { chunked: bool, trailer: Arc<Vec<u8>> },
    /// CD Projekt RED's chunked saves (Cyberpunk 2077 `sav.dat`, The Witcher 3 `.sav`): a
    /// header with an `FZLC` table of LZ4 chunks, then a footer.
    /// `tagged`: each chunk starts "4ZLX" and its unpacked size (Cyberpunk).
    Cdpr { prefix: Arc<Vec<u8>>, fzlc: usize, sizes: Vec<u32>, footer: Arc<Vec<u8>>, tagged: bool },
    /// XCOM: Enemy Unknown / Within and XCOM 2 (incl. War of the Chosen): a header, then
    /// Unreal chunks of LZO1X data. `crc_at`: where the header keeps the CRC of the
    /// compressed data; the header has its own CRC too (both CRC-32/BZIP2).
    Xcom { header: Arc<Vec<u8>>, crc_at: usize, xcom2: bool, sizes: Vec<u32>, block: u32 },
    /// The Sims 2 neighbourhood package (DBPF 1.x): the family and Sim resources are shown
    /// as one flat document; changed ones are stored uncompressed when saving.
    Dbpf { original: Arc<Vec<u8>> },
    /// The Sims 4 save (DBPF 2.1 with one protobuf resource), shown as households and Sims.
    Dbpf4 { original: Arc<Vec<u8>> },
    Dbpf3 { original: Arc<Vec<u8>> },
    /// Mass Effect Legendary Edition (ME1) save: an Unreal chunk of zlib blocks, then the
    /// CRC-32/BZIP2 of everything before it, 1, and the unpacked size.
    Me1Le { block: u32 },
    /// Mass Effect (2008): "RGMH", a version, the header's length, the save image; then a zip.
    Me1Header { header: Arc<Vec<u8>> },
    /// Everspace 2: `DE C0 DE 00`, a version, the unpacked and the packed size, then one zlib
    /// stream holding the Unreal save.
    Es2Wrap { version: u32 },
    /// Paradox `SAV…` save (Crusader Kings III, Victoria 3, Imperator: Rome, Europa
    /// Universalis V): a header line, sometimes the metadata, then from `zip_at` a zip
    /// archive that holds `gamestate`.
    PdxSav { original: Arc<Vec<u8>>, zip_at: usize },
    /// Pathfinder (Owlcat) `.zks`: header, player and party JSON shown as one document.
    Owlcat { archive: Arc<Vec<u8>> },
    /// Borderlands 2 / The Pre-Sequel `.sav`: SHA-1, size, one LZO1X block around the
    /// "WSG" character data. Unchanged data is written back as the original file.
    Borderlands { original: Arc<Vec<u8>>, plain: Arc<Vec<u8>> },
    /// Grim Dawn character: rolling-XOR encryption with checksummed blocks; `plan` says how
    /// each part of the plain data is encrypted again.
    GrimDawn { seed: u32, plan: Arc<Vec<fmt::grimdawn::Seg>> },
    /// Torchlight II character (version 0x44): scrambled nibbles, a checksum and the file size.
    Torchlight2,
    /// Larian `.lsv` (Divinity: Original Sin 2, Baldur's Gate 3): one LSF file of the
    /// package, unpacked; packed again with the package's checksum on save.
    Larian { archive: Arc<Vec<u8>>, file: String },
    /// Wasteland 3 `.xml`: a `Key:=Value` text header, then the XML packed with LZF.
    Wasteland3 { original: Arc<Vec<u8>> },
    /// Torment: Tides of Numenera `SaveGame.sav`: one LZF stream around blocks of JSON.
    Numenera { original: Arc<Vec<u8>> },
    /// Godot-style JSON lines (Luck be a Landlord): one object per line, each with its own
    /// `path`. Opened as one object keyed by those paths; `ends_with_newline` is whether the
    /// last line ends in a line break.
    JsonByPath { ends_with_newline: bool },
    /// One value per line, each line the base64 of the value's text (Touhou Luna Nights):
    /// opened as a JSON array of numbers and text.
    Base64Values { crlf: bool },
    /// A text save in a small frame of the game's own (DYSMANTLE, Farm Together, TerraTech…).
    Framed(fmt::framed::Frame),
}

impl Layer {
    pub fn name(&self) -> String {
        match self {
            Layer::RenpyZip { .. } => "Ren'Py save archive".into(),
            Layer::RenpyPersistent { .. } => "Ren'Py persistent (zlib + signature)".into(),
            Layer::ZipEntry { name, .. } => format!("zip archive ({name})"),
            Layer::Utf8Bom => "UTF-8 BOM".into(),
            Layer::LenJson => "Length-prefixed JSON".into(),
            Layer::OldenEra { .. } => "Heroes of Might and Magic: Olden Era save".into(),
            Layer::NineKings => "JSON kept inside JSON (9 Kings)".into(),
            Layer::Form(form) => form.name.into(),
            Layer::ContentWarning => "Named JSON parts (Content Warning)".into(),
            Layer::Framed(f) => f.label().into(),
            Layer::CharXor { .. } => "XORed JSON text".into(),
            Layer::JsonByPath { .. } => "JSON lines (one object per node path)".into(),
            Layer::Base64Values { .. } => "One base64 value per line".into(),
            Layer::NulPadded(_) => "JSON followed by a NUL byte".into(),
            Layer::CodePage(name) => format!("{name} text"),
            Layer::Utf16 { big_endian, bom } => {
                format!("UTF-16 {}{}", if *big_endian { "BE" } else { "LE" }, if *bom { "" } else { " (no BOM)" })
            }
            Layer::Gzip => "gzip".into(),
            Layer::PaddedGzip(_) => "gzip, filled up with zeros".into(),
            Layer::Bloons => "Bloons TD 5 checksum and byte shift".into(),
            Layer::Zlib => "zlib".into(),
            Layer::Deflate => "deflate".into(),
            Layer::Zstd => "zstd".into(),
            Layer::Lz4 => "LZ4".into(),
            Layer::Snappy => "Snappy".into(),
            Layer::Evas => "EVAS envelope (CRC-32 written again)".into(),
            Layer::Ddda => "Dragon's Dogma: Dark Arisen packing (header and checksum written again)".into(),
            Layer::Header { label, .. } => (*label).into(),
            Layer::Ptde => "Dark Souls: Prepare to Die Edition slot".into(),
            Layer::ClickerHeroes(_) => "Clicker Heroes save (base64, deflate)".into(),
            Layer::SizedZlib => "zlib with a size header".into(),
            Layer::SaveZlib => "SAVE header with zlib".into(),
            Layer::Prey(_) => "Prey save (RC4, zlib chunks, MD5 written again)".into(),
            Layer::CrimeBoss(_) => "Unreal Engine save with packed JSON".into(),
            Layer::Wuchang(_) => "packed Unreal archive with JSON".into(),
            Layer::KeptCrc(_) => "text that keeps its CRC-32".into(),
            Layer::Lotf(_) => "Lords of the Fallen save (zlib chunks, CRC-32 written again)".into(),
            Layer::Ac8(_) => "Ace Combat 8 packed data (checksum written again)".into(),
            Layer::Sv6(_) => "RollerCoaster Tycoon 2 chunks (run-length packed, file sum written again)".into(),
            Layer::Sv4(_) => "RollerCoaster Tycoon run-length packing".into(),
            Layer::Grimrock(_) => "Legend of Grimrock save (GRIM header, zlib)".into(),
            Layer::Grimrock2(_) => "Legend of Grimrock II save (GRIM header, zlib)".into(),
            Layer::Ottd(_) => "OpenTTD save compression".into(),
            Layer::Underrail(_) => "Underrail save (header and gzip)".into(),
            Layer::Lz4Net(_) => "LZ4 chunks (lz4-net)".into(),
            Layer::Ff8Pc(_) => "Final Fantasy VIII PC save (LZSS)".into(),
            Layer::GreedFall(_) => "GreedFall save (header, gzip and preview)".into(),
            Layer::JediFo(_) => "Jedi: Fallen Order actor records (zlib)".into(),
            Layer::Xz => "xz".into(),
            Layer::Mgsv { .. } => "Metal Gear Solid V save encryption".into(),
            Layer::Scsc => "ScsC (truck simulator save, written back as plain text)".into(),
            Layer::Bzip2 => "bzip2".into(),
            Layer::Base64 => "Base64".into(),
            Layer::Base64Lines { .. } => "Base64 (wrapped lines)".into(),
            Layer::LzString => "LZString".into(),
            Layer::RpgMzZlib => "zlib-as-text (RPG Maker MZ)".into(),
            Layer::JsEscape | Layer::UriEscape => "URL-escaped (TyranoScript)".into(),
            Layer::Xor(k) => format!("XOR 0x{k:02X}"),
            Layer::XorKey(k) => match KNOWN_XOR_KEYS.iter().find(|(_, key)| key.as_bytes() == k.as_bytes()) {
                Some((game, _)) if !game.is_empty() => format!("XOR with {game}'s key"),
                _ => format!("XOR \u{201C}{k}\u{201D}"),
            },
            Layer::Keyed(w) => w.label().into(),
            Layer::PngChunk { chunk, .. } => format!("mGBA save state ({})", String::from_utf8_lossy(chunk)),
            Layer::Ff16 { name, .. } => format!("Final Fantasy XVI save ({name})"),
            Layer::KhPng { name, .. } => format!("Kingdom Hearts 1.5+2.5 save archive ({name})"),
            Layer::FileBundle { name, .. } => format!("file bundle ({name})"),
            Layer::Palworld { .. } => "Palworld container".into(),
            Layer::PalworldOodle => "Palworld container (compressed)".into(),
            Layer::Sn2(_) => "Subnautica 2 save (compressed blocks)".into(),
            Layer::AtomicHeart(_) => "Atomic Heart save (compressed blocks, SHA-1)".into(),
            Layer::Deathloop(_) => "Deathloop save (compressed, checksum)".into(),
            Layer::OblivionRemastered(_) => "Oblivion Remastered save (compressed blocks)".into(),
            Layer::Pbz(_) => "Phantom Blade Zero save (encrypted slots)".into(),
            Layer::Rdr1 => "Red Dead Redemption save encryption (CRC-32)".into(),
            Layer::Gta5 => "Grand Theft Auto V save encryption (checksum)".into(),
            Layer::Rdr2 => "Red Dead Redemption 2 save encryption (checksums)".into(),
            Layer::Ff9 => "Final Fantasy IX save encryption".into(),
            Layer::P5r { .. } => "Persona 5 Royal save (encrypted, zlib)".into(),
            Layer::BedrockLog(_) => "Minecraft Bedrock world database".into(),
            Layer::P5rConsole(_) => "Persona 5 Royal PS4 data".into(),
            Layer::Ff12 { .. } => "Final Fantasy XII save encryption".into(),
            Layer::Ff13 { .. } => "Final Fantasy XIII save encryption".into(),
            Layer::Ffr { .. } => "Final Fantasy Resonance save encryption".into(),
            Layer::MetroPlayer { .. } => "Metro level save (LZ4)".into(),
            Layer::Rgmh { blocks, .. } => format!("BioShock Remastered save ({} zlib blocks)", blocks.len()),
            Layer::RemedyCrc { .. } => "Control save (CRC-32)".into(),
            Layer::LostCrown(_) => "Prince of Persia: The Lost Crown save (gzip)".into(),
            Layer::Ffxv { .. } => "Final Fantasy XV save encryption".into(),
            Layer::Ao { kai } => if kai.is_some() { "Zero or Ao no Kiseki KAI save encryption (AES)".into() } else { "Trails from Zero or to Azure save (zstd)".into() },
            Layer::Forspoken { .. } => "Forspoken save encryption (AES, MD5)".into(),
            Layer::Torchlight(_) => "Torchlight III save (JSON in an Unreal string)".into(),
            Layer::Chronicon(_) => "Chronicon character (hex text)".into(),
            Layer::CotlSeal(_) => "Cult of the Lamb save encryption (AES)".into(),
            Layer::CotlBlocks(_) => "Cult of the Lamb save (LZ4 blocks)".into(),
            Layer::CotlZb => "Cult of the Lamb save (ZB header)".into(),
            Layer::Dqb2 { .. } => "Dragon Quest Builders 2 save (aerC header, zlib)".into(),
            Layer::Saofb { .. } => "Sword Art Online: Fatal Bullet save encryption (AES-256)".into(),
            Layer::Koei(_) => "Koei Tecmo save encryption".into(),
            Layer::Dq11 { .. } => "Dragon Quest XI S save encryption (AES-256, CRC-32)".into(),
            Layer::Ds2(_) => "Death Stranding 2 save (XOR, LZ4, MD5)".into(),
            Layer::Ds1(_) => "Death Stranding save (XOR, compressed, MD5)".into(),
            Layer::Rgg(w) => format!("Yakuza save (Dragon Engine: {})", fmt::rgg::games(w)),
            Layer::Ue3Pkg(_) => "Dishonored save (zlib chunks)".into(),
            Layer::Bioshock { chunks } => format!("BioShock Infinite save (MD5, {} zlib chunks)", chunks.len()),
            Layer::Copeck { name, .. } => format!("Cairn save pack ({name})"),
            Layer::MetroDezp { .. } => "Metro auto save (LZ4)".into(),
            Layer::HogwartsDb { block: 0, .. } => "Hogwarts Legacy save (database)".into(),
            Layer::HogwartsDb { .. } => "Hogwarts Legacy save (database, compressed)".into(),
            Layer::Es3 { .. } => "Easy Save 3 encryption".into(),
            Layer::KiriKiri { .. } => "KiriKiri text".into(),
            Layer::GodotPack { .. } => "Godot compression".into(),
            Layer::GodotEnc(_) => "Godot encryption".into(),
            Layer::Terraria => "Terraria player encryption".into(),
            Layer::Supergiant { .. } => "Supergiant save (checksum + LZ4)".into(),
            Layer::Bnd4 { name, key, .. } => format!("FromSoftware save ({name}{})", if key.is_some() { ", encrypted" } else { "" }),
            Layer::Region { index, .. } => format!("Minecraft region (chunk {},{})", index % 32, index / 32),
            Layer::HollowKnight => "Hollow Knight encryption".into(),
            Layer::FalloutShelter => "Fallout Shelter save encryption".into(),
            Layer::AxiomVerge => "Axiom Verge save encryption".into(),
            Layer::ThisWarOfMine(_) => "This War of Mine save (zlib, CRC-32)".into(),
            Layer::SplitFiction(_) => "Split Fiction save (flags and counters as text)".into(),
            Layer::PotionCraft => "Potion Craft save encryption".into(),
            Layer::Wreckfest => "Wreckfest block compression".into(),
            Layer::NonFinite => "JSON with Infinity / NaN numbers".into(),
            Layer::Bloodstained { .. } => "Bloodstained save obfuscation".into(),
            Layer::Wwz { .. } => "World War Z save encryption".into(),
            Layer::Payday2 { .. } => "PAYDAY 2 save encryption and blocks".into(),
            Layer::HyperLightDrifter { .. } => "Hyper Light Drifter header and base64".into(),
            Layer::DontStarve => "Don't Starve save (base64, zlib)".into(),
            Layer::GeometryDash { .. } => "Geometry Dash save (XOR, base64, gzip)".into(),
            Layer::CrossCode { .. } => "CrossCode save encryption".into(),
            Layer::MadMax { .. } => "Mad Max save encryption".into(),
            Layer::Shifted => "Every byte one less (Aliens: Fireteam Elite)".into(),
            Layer::CookieClicker { .. } => "Cookie Clicker save text (base64)".into(),
            Layer::HotlineMiami { .. } => "Hotline Miami save bundle".into(),
            Layer::LooseJson => "JSON with bare values (Inscryption)".into(),
            Layer::Packed(p) if p.names().len() > 1 => format!("packed data after a header (part {})", p.name()),
            Layer::Packed(_) => "packed data after a header".into(),
            Layer::XorFound(k) => format!("XOR (key {})", k.describe()),
            Layer::Base64Text { .. } => "Base64".into(),
            Layer::DeadIsland { .. } => "Dead Island save values".into(),
            Layer::P3rSteam => "Persona 3 Reload save encryption".into(),
            Layer::Antimatter { .. } => "Antimatter Dimensions export text".into(),
            Layer::NestedJson { paths, .. } => format!("JSON inside JSON strings ({})", paths.len()),
            Layer::Mandarin { game, .. } => format!("{} save encryption", fmt::mandarin::GAMES[*game].title),
            Layer::Lime { .. } => "Resident Evil 4 save encryption".into(),
            Layer::Autostrong { game } => format!("{} save encryption", fmt::autostrong::GAMES[*game].title),
            Layer::DsssPlain => "Capcom save checksum".into(),
            Layer::Bl4 { .. } => "Borderlands 4 save encryption".into(),
            Layer::Acnh { .. } => "Animal Crossing save encryption".into(),
            Layer::Sw5 { .. } => "Samurai Warriors 5 save encryption".into(),
            Layer::Sow { .. } => "Shadow of War save encryption (checksum written again)".into(),
            Layer::DoomEternal { .. } => "DOOM Eternal save encryption".into(),
            Layer::Kcd(_) => "CryEngine save (zlib pieces)".into(),
            Layer::Citrus { .. } => "Monster Hunter Rise save encryption".into(),
            Layer::RegFile(_) => "Registry values (Unity PlayerPrefs)".into(),
            Layer::Sol { .. } => "Flash shared object (.sol)".into(),
            Layer::Mcd => "Minecraft Dungeons save encryption (AES)".into(),
            Layer::Nms { .. } => "No Man's Sky save (LZ4 chunks, scrambled keys)".into(),
            Layer::Stoneshard { .. } => "Stoneshard save (zlib and MD5)".into(),
            Layer::Astroneer => "Astroneer save (zlib)".into(),
            Layer::SizePrefixedGvas => "Length-prefixed Unreal save".into(),
            // Satisfactory's own header names the map and the session, so it is never this short.
            Layer::Satisfactory { info } if !info.r2 && info.header.len() < 16 => "Unreal save (zlib chunks)".into(),
            Layer::Satisfactory { info } => if info.r2 { "Remnant 2 save (zlib chunks)".into() } else { "Satisfactory save (zlib chunks)".into() },
            Layer::Civ7 { .. } => "Civilization VII save (zlib chunks)".into(),
            Layer::Tld { .. } => "The Long Dark save (nested LZF)".into(),
            Layer::Ffpr { .. } => "Final Fantasy Pixel Remaster save encryption".into(),
            Layer::Haxe { .. } => "Haxe serialized save (OpenFL, HaxeFlixel)".into(),
            Layer::DeadCells { .. } => "Dead Cells save (zlib, SHA-1)".into(),
            Layer::LegoTt => "LEGO Batman: Legacy of the Dark Knight save encryption".into(),
            Layer::Aot3 { .. } => "Attack on Titan 3 save encryption".into(),
            Layer::Katana { kind, .. } => format!("Koei Tecmo encryption ({})", kind.name()),
            Layer::Sum(s) => format!("Checksum kept fixed ({})", s.describe()),
            Layer::Ps2Card { file, .. } => format!("PlayStation 2 memory card ({})", file.name),
            Layer::PsSave { kind, name, .. } => format!("{} ({name})", kind.label()),
            Layer::Apollo { id, .. } => format!("Console save unpacked by its patch file ({id})"),
            Layer::Dci { .. } => "Dreamcast save (.dci, Nexus)".into(),
            Layer::Cart { kind, .. } => kind.label().into(),
            Layer::Pak { game, .. } => format!("Nintendo 64 Controller Pak ({})", game.name),
            Layer::Vms { .. } => "Dreamcast VMU file (CRC kept right)".into(),
            Layer::Saturn { kind, name, .. } => format!("{} ({name})", kind.label()),
            Layer::SaturnImage { kind, save, .. } => format!("{} ({})", kind.label(), save.name),
            Layer::Fantasian { record, .. } => format!("FANTASIAN Neo Dimension save ({})", record.name),
            Layer::Kh3 { .. } => "Kingdom Hearts III save encryption".into(),
            Layer::Dsv { .. } => "DeSmuME save (.dsv footer)".into(),
            Layer::Duc { .. } => "Action Replay save (.duc header)".into(),
            Layer::Ps1Card { blocks, .. } => format!("PlayStation memory card (save in block {})", blocks[0]),
            Layer::Civ5 { .. } => "Civilization V save (compressed game data)".into(),
            Layer::Cdpr { sizes, .. } => format!("CD Projekt RED save ({} LZ4 chunks)", sizes.len()),
            Layer::Me1Le { .. } => "Mass Effect (Legendary Edition) save (zlib)".to_string(),
            Layer::Me1Header { .. } => "Mass Effect save (image header)".to_string(),
            Layer::Es2Wrap { .. } => "Everspace 2 save (zlib)".to_string(),
            Layer::PdxSav { .. } => "Paradox save archive (gamestate)".to_string(),
            Layer::Owlcat { .. } => "Pathfinder save archive".to_string(),
            Layer::Borderlands { .. } => "Borderlands save (SHA-1, LZO)".to_string(),
            Layer::GrimDawn { .. } => "Grim Dawn character (encrypted, checksummed blocks)".into(),
            Layer::Torchlight2 => "Torchlight II save (scrambled, checksum)".into(),
            Layer::Larian { file, .. } => format!("Larian save package ({file})"),
            Layer::Wasteland3 { .. } => "Wasteland 3 save (LZF)".to_string(),
            Layer::Numenera { .. } => "Torment: Tides of Numenera save (LZF)".to_string(),
            Layer::Dbpf { .. } => "The Sims 2 package (DBPF)".to_string(),
            Layer::Dbpf4 { .. } => "The Sims 4 save (DBPF 2.1)".to_string(),
            Layer::Dbpf3 { .. } => "The Sims 3 save (DBPF 2.0)".to_string(),
            Layer::Xcom { xcom2, sizes, .. } => format!("{} save ({} LZO chunks)", if *xcom2 { "XCOM 2" } else { "XCOM: Enemy Unknown" }, sizes.len()),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Content {
    Json { value: crate::tree::Shared, layout: Layout },
    Text(String),
    Binary(Vec<u8>),
    /// Any structured format with an editable tree (Ren'Py, XML, NBT, …).
    Tree(Box<TreeDoc>),
}

impl Content {
    pub fn kind(&self) -> String {
        match self {
            Content::Json { .. } => "JSON".into(),
            Content::Text(_) => "Text".into(),
            Content::Binary(_) => "Binary".into(),
            Content::Tree(t) => t.kind_name.clone(),
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        Ok(match self {
            Content::Json { value, layout } => layout.write(value)?,
            Content::Text(t) => t.clone().into_bytes(),
            Content::Binary(b) => b.clone(),
            Content::Tree(t) => t.to_bytes()?,
        })
    }
}

pub struct Decoded {
    pub layers: Vec<Layer>,
    pub content: Content,
    /// Entries of a generic zip archive (to let the player pick another one).
    pub zip_entries: Vec<String>,
    /// Advice when the data couldn't be decoded (e.g. "looks encrypted").
    pub hint: Option<String>,
}

pub fn describe(layers: &[Layer], content: &Content) -> String {
    let mut parts: Vec<String> = layers.iter().map(Layer::name).collect();
    parts.push(content.kind());
    parts.join("  \u{203A}  ")
}

/// Same encoding stack? Compares layer kinds only — a rebuilt zip never matches the
/// original archive byte-for-byte, and that's expected. JSON whose last `Infinity` was edited
/// away is plain JSON.
pub fn same_layers(a: &[Layer], b: &[Layer]) -> bool {
    // A packed truck simulator save is written back without its packing.
    let kinds = |l: &[Layer]| l.iter().filter(|l| !matches!(l, Layer::Scsc | Layer::NonFinite)).map(std::mem::discriminant).collect::<Vec<_>>();
    kinds(a) == kinds(b)
}

/// Does the file read back (`check`) hold what was edited (`edited`)? Usually the same data;
/// after an edit that changes the layout (adding items), the same values wherever both have them;
/// where the rest is worked out from the editable values, the same editable values;
/// and after a count is set to 0, everything but the entry that is now empty.
pub fn verified(check: &Content, edited: &Content) -> bool {
    same_data(check, edited)
        || matches!((check, edited), (Content::Tree(c), Content::Tree(e)) if e.compared_by_values() && e.agrees_with(c) || e.emptied_in(c) || e.differs_in_offers(c))
}

/// Do two decoded contents carry the same data? Used to verify a save before writing it.
pub fn same_data(a: &Content, b: &Content) -> bool {
    match (a, b) {
        (Content::Json { value: x, .. }, Content::Json { value: y, .. }) => x == y || same_json(x, y),
        (Content::Tree(x), Content::Tree(y)) => x.view == y.view || same_json(&x.view, &y.view),
        (Content::Text(x), Content::Text(y)) => x == y,
        (Content::Binary(x), Content::Binary(y)) => x == y,
        // Relaxed JSON is read as plain JSON once an edit took away what made it relaxed.
        (Content::Tree(t), Content::Json { value, .. }) | (Content::Json { value, .. }, Content::Tree(t)) if t.kind_name == fmt::laxjson::KIND => same_json(&t.view, value),
        // An edit can change how the data is detected (e.g. text that is now valid
        // JSON). That's fine as long as the bytes are identical.
        _ => matches!((a.to_bytes(), b.to_bytes()), (Ok(x), Ok(y)) if x == y),
    }
}

/// Is it the same JSON when a whole number may be kept as a decimal one (`1e18` for
/// 1000000000000000000), as the saves of web games do?
pub fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_json(v, w)),
        (Value::Number(x), Value::Number(y)) if x.is_f64() != y.is_f64() => {
            let (whole, decimal) = if x.is_f64() { (y, x) } else { (x, y) };
            // Exactly: a rounded number isn't the one that was asked for.
            let whole = whole.to_string().parse::<i128>().ok();
            whole.is_some() && decimal.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e38).map(|f| f as i128) == whole
        }
        // Games keep most decimals in 32 bits: a decimal typed with more digits than fit there
        // comes back as the nearest one. Past a million that is no longer a rounding.
        (Value::Number(x), Value::Number(y)) if x.is_f64() => {
            x == y || matches!((x.as_f64(), y.as_f64()), (Some(x), Some(y)) if x.fract() != 0.0 && y.fract() != 0.0 && x.abs() < 1e6 && x as f32 == y as f32)
        }
        _ => a == b,
    }
}

pub fn decode(raw: &[u8]) -> Decoded {
    decode_with(raw, &Options::default())
}

pub fn decode_with(raw: &[u8], opts: &Options) -> Decoded {
    match opts.most_values {
        Some(most) => crate::memory::with_most_values(most, || decode_deep(raw, opts, 0)),
        None => decode_deep(raw, opts, 0),
    }
}

/// `decode_here`, then a second look at what no reader knew: packing that can only be told from
/// the whole file, which must not get in the way of a format's own reader.
fn decode_deep(raw: &[u8], opts: &Options, depth: usize) -> Decoded {
    let mut d = decode_here(raw, opts);
    if matches!(opts.read_as, ReadAs::Bytes | ReadAs::Text) || depth >= 4 || d.layers.len() >= MAX_LAYERS || crate::progress::cancelled() {
        return d;
    }
    // Unpacked data is only looked into when it isn't something the editor reads.
    if opts.read_as == ReadAs::Unpacked && !matches!(decode_here(raw, &Options { read_as: ReadAs::NoScreen, ..opts.clone() }).content, Content::Text(_) | Content::Binary(_)) {
        return d;
    }
    let wanted = opts.zip_entry.as_deref().filter(|_| d.zip_entries.is_empty());
    if let Some((layer, inner)) = opts.sum.is_none().then(|| second_look(&d.content, wanted)).flatten() {
        let mut hint = None;
        let mut entries = d.zip_entries;
        if let Layer::Packed(p) = &layer {
            if entries.is_empty() && p.names().len() > 1 {
                entries = p.names();
            }
            if p.doubt {
                hint = Some(tx("The start of this file holds a number the editor doesn't know. If the game refuses the changed save, that number is probably a checksum: restore the backup.").to_string());
            }
            hint = hint.or(p.locked.map(|_| tx("The packed data in this file can be read, but not changed: the file has a checksum or layout of its own that the editor can't write to match, so the game would refuse it.").to_string()));
        }
        // An entry asked for is somewhere below, unless this layer had it.
        let used = matches!(&layer, Layer::Packed(p) if p.entry().is_some()) || d.layers.iter().any(|l| matches!(l, Layer::ZipEntry { .. }));
        let zip_entry = opts.zip_entry.clone().filter(|_| !used);
        let rest = decode_deep(&inner, &Options { zip_entry, ..opts.clone() }, depth + 1);
        d.layers.push(layer);
        d.layers.extend(rest.layers);
        return Decoded { layers: d.layers, content: rest.content, zip_entries: if entries.is_empty() { rest.zip_entries } else { entries }, hint: hint.or(rest.hint) };
    }
    if let (Content::Binary(_), ReadAs::Detected | ReadAs::NoScreen) = (&d.content, opts.read_as) {
        keep_sums(&mut d);
    }
    d
}

/// Unknown data with its checksums as the file has them; they show as zeros while editing.
pub fn with_sums(layers: &[Layer], content: &Content) -> Result<Vec<u8>, String> {
    let n = layers.iter().rev().take_while(|l| matches!(l, Layer::Sum(_))).count();
    encode(&layers[layers.len() - n..], content)
}

/// Finds the checksums of unknown data, to write them again when the file is saved.
fn keep_sums(d: &mut Decoded) {
    let Ok(whole) = with_sums(&d.layers, &d.content) else { return };
    let split = d.layers.iter().rposition(|l| !matches!(l, Layer::Sum(_))).map_or(0, |i| i + 1);
    let mut sums: Vec<_> = d.layers[split..].iter().filter_map(|l| if let Layer::Sum(s) = l { Some(*s) } else { None }).collect();
    // One the player picked stays.
    let picked = sums.len();
    for s in fmt::sumfind::auto(&whole) {
        if sums.iter().all(|p| s.at >= p.at + p.algo.width() || p.at >= s.at + s.algo.width()) {
            sums.push(s);
        }
    }
    if sums.len() == picked {
        return;
    }
    let Some(sums) = fmt::sumfind::in_order(sums) else { return };
    let mut shown = whole.clone();
    sums.iter().for_each(|s| shown[s.at..s.at + s.algo.width()].fill(0));
    let layers: Vec<Layer> = sums.into_iter().map(Layer::Sum).collect();
    let shown = Content::Binary(shown);
    if encode(&layers, &shown).is_ok_and(|b| b == whole) {
        d.layers.truncate(split);
        d.layers.extend(layers);
        d.content = shown;
    }
}

/// Packing found in data that nothing else could read.
fn second_look(content: &Content, wanted: Option<&str>) -> Option<(Layer, Vec<u8>)> {
    let readable = |t: &str| parse_json(t).is_some() || (fmt::xml::looks_like_xml(t) && fmt::xml::parse(t).is_ok());
    let bytes = match content {
        Content::Binary(b) => b.as_slice(),
        Content::Text(t) => t.as_bytes(),
        _ => return None,
    };
    if let Content::Text(t) = content {
        if let Some(found) = peel_base64_text(t) {
            return Some(found);
        }
    } else if let Some((p, inner)) = fmt::packed::open(bytes, wanted) {
        return Some((Layer::Packed(Arc::new(p)), inner));
    }
    fmt::xorguess::open(bytes, readable).map(|(k, plain)| (Layer::XorFound(k), plain))
}

/// Base64 of any data, when the text is long enough to be sure of it and encodes back to the
/// same characters. Some games put a word in front ("Binary" and then a .NET save) or several
/// pieces in one file: then the longest piece opens, if it is a kind of data the editor knows.
fn peel_base64_text(text: &str) -> Option<(Layer, Vec<u8>)> {
    let body = text.trim_end();
    if body.len() < 64 {
        return None;
    }
    let exact = |s: &str| STANDARD.decode(s).ok().filter(|b| STANDARD.encode(b) == s);
    let layer = |from: usize, to: usize| Layer::Base64Text { head: text[..from].into(), tail: text[to..].into() };
    let sure = |b: &[u8]| {
        b.starts_with(&[0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]) || b.starts_with(b"GVAS") || gunzip(b).is_ok() || inflate(b).is_ok() || std::str::from_utf8(b).is_ok_and(|t| parse_json(t.trim()).is_some())
    };
    let whole = is_base64_charset(body).then(|| exact(body)).flatten();
    if let Some(b) = whole.as_ref().filter(|b| sure(b)) {
        return Some((layer(0, body.len()), b.clone()));
    }
    // The longest run of base64 characters, and where in it the data could begin: how .NET,
    // gzip, zlib, JSON and Unreal data look once encoded.
    const STARTS: [&str; 8] = ["AAEAAAD/////", "H4sIA", "eyJ", "eJ", "eNo", "eAE", "eF4", "R1ZBU"];
    let (mut run, mut from) = ((0, 0), 0);
    for piece in body.split_inclusive(|c: char| !c.is_ascii() || !is_base64_charset(c.encode_utf8(&mut [0; 4]))) {
        let len = piece.trim_end_matches(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))).len();
        if len > run.1 - run.0 {
            run = (from, from + len);
        }
        from += piece.len();
    }
    if (run.1 - run.0) * 2 >= body.len() {
        let piece = &body[run.0..run.1];
        let found = (0..piece.len().min(64)).filter(|&i| STARTS.iter().any(|s| piece[i..].starts_with(s))).find_map(|i| Some((i, exact(&piece[i..]).filter(|b| sure(b))?)));
        if let Some((i, b)) = found {
            return Some((layer(run.0 + i, run.1), b));
        }
    }
    let mixed = body.bytes().any(|b| b.is_ascii_uppercase()) && body.bytes().any(|b| b.is_ascii_lowercase()) && body.bytes().any(|b| b.is_ascii_digit());
    whole.filter(|_| mixed).map(|b| (layer(0, body.len()), b))
}

fn decode_here(raw: &[u8], opts: &Options) -> Decoded {
    let plain = |content| Decoded { layers: vec![], content, zip_entries: vec![], hint: None };
    match opts.read_as {
        ReadAs::Bytes => return plain(Content::Binary(raw.to_vec())),
        ReadAs::Text => {
            return plain(match std::str::from_utf8(raw) {
                Ok(t) => Content::Text(t.to_string()),
                Err(_) => Content::Binary(raw.to_vec()),
            })
        }
        _ => {}
    }
    let mut ctx = Ctx { opts, zip_entries: vec![], hint: None };
    let mut layers = Vec::new();
    let mut data = raw.to_vec();
    // Console saves (PS3, PS4, PSP, Vita…) whose folder names the game: the patch
    // collection's own codes decrypt or unpack them.
    if let Some(path) = &opts.path {
        let path = path.to_string_lossy();
        if let Some(o) = crate::apollo::console::open(&path, raw) {
            ctx.hint = Some(if o.plain[..] == raw[..] {
                crate::i18n::trf("{0} ({1}) save: its checksums are written again on save, with the codes from its Apollo patch file.", &[&o.title, &o.platform])
            } else if o.var.is_some() {
                crate::i18n::trf("{0} ({1}) save: unpacked with the codes from its Apollo patch file, and packed again the same way when you save.", &[&o.title, &o.platform])
            } else {
                crate::i18n::trf("{0} ({1}) save: decrypted with the codes from its Apollo patch file, and packed again the same way when you save.", &[&o.title, &o.platform])
            });
            let file = path.replace('\\', "/").rsplit('/').next().unwrap_or_default().to_string();
            layers.push(Layer::Apollo { id: o.id, file, var: o.var, original: Arc::new(raw.to_vec()) });
            data = o.plain;
        }
    }
    // What the innermost data reads as when taken as JSON, if a reader of the last layer
    // already worked it out: kept so that a big JSON save is parsed only once.
    let mut json_seen = None;
    crate::progress::take_too_big();
    crate::progress::stage(crate::progress::Stage::Unpacking);
    while layers.len() < MAX_LAYERS && !crate::progress::cancelled() {
        let json = JsonOnce::new(&data);
        // What comes out of a Cult of the Lamb seal is known: packed blocks, or JSON.
        if let Some((b, p)) = matches!(layers.last(), Some(Layer::CotlSeal(_))).then(|| fmt::cotl::unpack(&data)).flatten() {
            layers.push(Layer::CotlBlocks(Arc::new(b)));
            data = p;
            break;
        }
        match peel(&data, &mut ctx, &json) {
            Some((layer, inner)) => {
                layers.push(layer);
                data = inner;
            }
            None => {
                json_seen = json.into_parsed();
                break;
            }
        }
    }
    if opts.read_as == ReadAs::Unpacked {
        return Decoded { layers, content: Content::Binary(data), zip_entries: ctx.zip_entries, hint: None };
    }
    // Satisfactory: the world is read in place, taking the unpacked data rather than copying
    // it (a world can be over 100 MB); when it can't be read, it is shown as bytes.
    let mut satisfactory = None;
    if let Some(Layer::Satisfactory { info }) = layers.last() {
        if !info.r2 {
            match fmt::satisfactory::parse(std::mem::take(&mut data), &info.header) {
                Ok(doc) => satisfactory = Some(doc),
                Err(back) => data = back,
            }
        }
    }
    // Palworld: the unpacked save is handed to the Unreal reader rather than copied (a world
    // unpacks to hundreds of megabytes).
    if satisfactory.is_none() && matches!(layers.last(), Some(Layer::Palworld { .. } | Layer::PalworldOodle)) && data.starts_with(b"GVAS") && fmt::template::find(&data, &opts.ext).is_none() {
        match fmt::gvas::parse_owned(std::mem::take(&mut data)) {
            Ok(doc) => satisfactory = Some(doc),
            Err(back) => data = back,
        }
    }
    // Cyberpunk 2077 keeps its table of sections in the file's tail, outside the packed data.
    let cyberpunk = if satisfactory.is_some() { satisfactory } else { match layers.last() {
        Some(Layer::Cdpr { prefix, footer, .. }) => fmt::cyberpunk::parse(&data, prefix.len(), footer, fmt::cyberpunk::save_version(prefix)),
        // Larian saves: the screen also reads the package's other files (summary, metadata).
        Some(Layer::Larian { archive, file }) => fmt::larian::parse(&data, archive, file),
        Some(Layer::PdxSav { original, .. }) => pdx_sav_doc(&data, original, opts),
        Some(Layer::CotlBlocks(_)) => fmt::cotl::parse(&data),
        // Dragon Quest Builders 2's data has no marker of its own: it is only what came out of
        // the game's `aerC` file. (Read from any data of a fitting size, it took other games'
        // saves for it.)
        Some(Layer::Dqb2 { .. }) => fmt::dqb2::parse(&data).ok(),
        Some(Layer::Framed(fmt::framed::Frame::Plague(_))) => fmt::plague::parse(&data).ok(),
        Some(_) if layers.iter().any(|l| matches!(l, Layer::ZipEntry { name, .. } if name == "save.json")) && layers.iter().any(|l| matches!(l, Layer::Framed(fmt::framed::Frame::Constance))) => fmt::constance::parse(&data),
        // Europa Universalis IV and Crusader Kings II keep the date and the player beside
        // the game state, in the archive's `meta` entry.
        Some(Layer::ZipEntry { archive, name }) if name == "gamestate" && (data.starts_with(b"EU4txt") || fmt::pdxbin::looks(&data)) => {
            let mut meta = Vec::new();
            if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(archive.as_slice())) {
                if let Ok(mut f) = zip.by_name("meta") {
                    let _ = f.read_to_end(&mut meta);
                }
            }
            if data.starts_with(b"EU4txt") { fmt::pdx::parse_with_meta(&data, &meta).ok() } else { fmt::pdxbin::parse_with_meta(&data, &meta).ok() }
        }
        _ => None,
    } };
    // A template the player wrote for this game comes before the editor's own guesses.
    let cyberpunk = cyberpunk.or_else(|| {
        let (t, file) = fmt::template::find(&data, &opts.ext)?;
        if let Some(s) = t.sum() {
            layers.push(Layer::Sum(s));
        }
        Some(t.parse(&data, &file))
    });
    crate::progress::stage(crate::progress::Stage::Values);
    let content = match cyberpunk {
        Some(doc) => Content::Tree(Box::new(doc)),
        None => match classify(data, opts, json_seen) {
            Content::Binary(b) => match code_page_text(&b, &opts.ext) {
                Some((layer, c)) => {
                    layers.push(layer);
                    c
                }
                None => Content::Binary(b),
            },
            c => c,
        },
    };
    // A checksum kept fixed shows as zeros: it is filled in when the file is saved.
    let content = match (opts.sum, content) {
        (Some(s), Content::Binary(mut b)) if s.holds(&b) => {
            b[s.at..s.at + s.algo.width()].fill(0);
            layers.push(Layer::Sum(s));
            Content::Binary(b)
        }
        (_, c) => c,
    };
    if let (Content::Binary(b), None) = (&content, &ctx.hint) {
        let battery = [512, 8192, 32768, 65536, 131072].iter().any(|&n| (n..=n + 48).contains(&b.len()))
            && matches!(opts.ext.as_str(), "sav" | "srm" | "sa1" | "sa2" | "fla" | "eep" | "dsv" | "duc");
        if battery && layers.is_empty() {
            ctx.hint = Some(tx("This looks like a Game Boy / GBA battery save. Use Value search to find a number you know (money, a stat), then edit it. Pokémon Red/Blue/Yellow, Gold/Silver/Crystal and Ruby/Sapphire/Emerald/FireRed/LeafGreen saves get a full editor automatically.").into());
        } else if matches!(layers.last(), Some(Layer::Bnd4 { .. })) {
            ctx.hint = Some(tx("Checksums and encryption are handled for you. Use Value search to find a number you know (souls, a stat), edit it and save. Tools \u{203A} Open another file in this archive picks another slot.").into());
        } else if let Some(game) = fmt::pdx::binary_kind(b) {
            ctx.hint = Some(crate::i18n::trf("This is a binary (ironman) {0} save, but its data couldn't be read, so it is shown as hex. Value search still finds a number you know.", &[&game]));
        } else if let Some(h) = fmt::terraria::old_version_hint(b) {
            ctx.hint = Some(h);
        } else if matches!(layers.last(), Some(Layer::PngChunk { .. })) {
            ctx.hint = Some(tx("This is the emulator's memory snapshot. Use Value search to find a number you know, then load this state in mGBA.").into());
        }
    }
    if let (Content::Binary(_), None, Some(len)) = (&content, &ctx.hint, crate::progress::take_too_big()) {
        let mb = (len >> 20).max(1);
        #[cfg(target_arch = "wasm32")]
        let hint = crate::i18n::trf("This save ({0} MB) is too big to open as a tree in the browser version, so it is shown as hex. Use the desktop app for this one, or use Value search.", &[&mb]);
        #[cfg(not(target_arch = "wasm32"))]
        let hint = crate::i18n::trf("This save ({0} MB) is too big to open as a tree with the memory free on this computer, so it is shown as hex. Close other programs and open it again, or use Value search.", &[&mb]);
        ctx.hint = Some(hint);
    }
    if let (Content::Binary(b), None) = (&content, &ctx.hint) {
        ctx.hint = not_a_save(b);
    }
    if matches!(content, Content::Binary(ref b) if ctx.hint.is_none() && fmt::crypto::looks_encrypted(b)) {
        ctx.hint = Some(tx("This data looks encrypted. If you know the game's password, use Tools \u{203A} Decrypt with password.").into());
    }
    if ctx.hint.is_none() {
        ctx.hint = empty_or_broken(&content, opts);
    }
    if cfg!(target_arch = "wasm32") && ctx.hint.is_none() {
        ctx.hint = download_only(&content).map(|t| crate::i18n::tr_any(t).into());
    }
    Decoded { layers, content, zip_entries: ctx.zip_entries, hint: ctx.hint }
}

/// Why the browser version shows a save it has no reader for as bytes, when the downloaded app
/// opens it.
fn download_only(content: &Content) -> Option<&'static str> {
    let Content::Binary(b) = content else { return None };
    if b.starts_with(b"SQLite format 3\0") {
        Some(tx("This save is a database, which the browser version can't open. The downloaded app can."))
    } else if fmt::sol::looks(b) {
        Some(tx("This is a Flash save (.sol), which the browser version can't open. The downloaded app can."))
    } else {
        None
    }
}

/// What a file that isn't a save is, by its first bytes.
fn not_a_save(b: &[u8]) -> Option<String> {
    let start = |m: &[u8]| b.starts_with(m);
    let archive = [(&b"7z\xBC\xAF\x27\x1C"[..], "7-Zip"), (b"Rar!\x1A\x07", "RAR"), (b"MSCF\0\0\0\0", "CAB")].into_iter().find(|(m, _)| start(m));
    if let Some((_, kind)) = archive {
        return Some(crate::i18n::trf("This is a {0} archive. Unpack it first, then open the files inside.", &[&kind]));
    }
    let picture = [(&b"\x89PNG\r\n\x1A\n"[..], "PNG"), (b"\xFF\xD8\xFF", "JPEG"), (b"DDS \x7C\0\0\0", "DDS"), (b"GIF8", "GIF")].into_iter().find(|(m, _)| start(m));
    let picture = picture.or_else(|| (start(b"RIFF") && b.get(8..12) == Some(b"WEBP")).then_some((&b""[..], "WebP")));
    let bmp = start(b"BM") && b.len() > 26 && u32::from_le_bytes([b[2], b[3], b[4], b[5]]) as usize == b.len();
    if let Some((_, kind)) = picture.or_else(|| bmp.then_some((&b""[..], "BMP"))) {
        return Some(crate::i18n::trf("This is a picture ({0}), not a save. Games often keep one next to the save it was taken for: look for a file with a similar name.", &[&kind]));
    }
    let program = start(b"\x7FELF") || (start(b"MZ") && b.len() > 0x40 && b.get(u32::from_le_bytes([b[0x3C], b[0x3D], b[0x3E], b[0x3F]]) as usize..).is_some_and(|r| r.starts_with(b"PE\0\0")));
    program.then(|| tx("This is a program or one of its libraries, not a save.").into())
}

/// A note for a file with nothing in it, or a .json file that isn't JSON (cut short or damaged),
/// which would otherwise just show as an empty hex view or plain text with no word why.
fn empty_or_broken(content: &Content, opts: &Options) -> Option<String> {
    match content {
        Content::Binary(b) if b.is_empty() => {
            Some(tx("This file is empty (0 bytes): there's nothing in it to edit. Games sometimes leave an empty file for a slot that was never used, or when saving was cut short; a backup may still be good.").into())
        }
        Content::Text(t) if opts.ext.eq_ignore_ascii_case("json") && !t.trim().is_empty() => {
            let e = serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).err()?;
            Some(crate::i18n::trf("This file should hold JSON but couldn't be read as JSON (line {0}, column {1}), so it is shown as plain text. It may be cut short or damaged; a backup may still be good.", &[&e.line(), &e.column()]))
        }
        _ => None,
    }
}

pub fn encode(layers: &[Layer], content: &Content) -> Result<Vec<u8>, String> {
    let mut data = content.to_bytes()?;
    for layer in layers.iter().rev() {
        data = wrap(layer, data)?;
    }
    Ok(data)
}

struct Ctx<'a> {
    opts: &'a Options,
    zip_entries: Vec<String>,
    hint: Option<String>,
}

fn renpy_unzip(data: &[u8]) -> Option<(Layer, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    let signed = zip.file_names().any(|n| n == "signatures");
    let mut log = Vec::new();
    zip.by_name("log").ok()?.read_to_end(&mut log).ok()?;
    Some((Layer::RenpyZip { archive: Arc::new(data.to_vec()), signed }, log))
}

/// Any other zip: open the chosen entry, or the first one that decodes to something editable.
fn generic_unzip(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    let mut names: Vec<String> = (0..zip.len())
        .filter_map(|i| zip.by_index(i).ok().filter(|f| f.is_file()).map(|f| f.name().to_string()))
        .collect();
    if names.is_empty() {
        return None;
    }
    let read = |zip: &mut zip::ZipArchive<Cursor<&[u8]>>, n: &str| -> Option<Vec<u8>> {
        let mut out = Vec::new();
        zip.by_name(n).ok()?.read_to_end(&mut out).ok()?;
        Some(out)
    };
    // A Bedrock world (.mcworld): the local player from the world's database is listed as an
    // entry of its own and opens first.
    if fmt::bedrock_db::is_world(&names) {
        if let Some(player) = fmt::bedrock_db::read_player(data) {
            let chosen = ctx.opts.zip_entry.clone().filter(|n| names.contains(n) || n == fmt::bedrock_db::PLAYER);
            names.insert(0, fmt::bedrock_db::PLAYER.to_string());
            let chosen = chosen.unwrap_or_else(|| fmt::bedrock_db::PLAYER.to_string());
            let bytes = if chosen == fmt::bedrock_db::PLAYER { player } else { read(&mut zip, &chosen)? };
            ctx.zip_entries = names;
            return Some((Layer::ZipEntry { archive: Arc::new(data.to_vec()), name: chosen }, bytes));
        }
    }
    let chosen = match ctx.opts.zip_entry.as_ref().filter(|n| names.contains(n)) {
        Some(n) => n.clone(),
        // Pillars of Eternity II has hundreds of maps beside the party's entry.
        None if names.iter().any(|n| n == fmt::pillars2::ENTRY) && names.iter().any(|n| n == "gameglobalobjects.lvl") => fmt::pillars2::ENTRY.to_string(),
        // Hard to Be a God has the hero among hundreds of entries about the map.
        None if names.iter().any(|n| n.ends_with(HERO_ENTRY)) => names.iter().find(|n| n.ends_with(HERO_ENTRY)).cloned()?,
        // Star Wars: Zero Company keeps the campaign in one entry among several Unreal ones.
        None if names.iter().any(|n| n == fmt::zero_company::ENTRY) && fmt::zero_company::BESIDE.iter().all(|b| names.iter().any(|n| n == b)) => fmt::zero_company::ENTRY.to_string(),
        // The Fall: the party is in the area it stands in, and the other areas can be as big.
        None if fmt::fall_gaia::BESIDE.iter().chain([&fmt::fall_gaia::ENTRY]).all(|b| names.iter().any(|n| n == b)) => fmt::fall_gaia::ENTRY.to_string(),
        None => {
            // The likeliest first (by name, then by size), so that only entries up to the first
            // one that can be edited are decoded.
            let mut order: Vec<(&String, (u8, u64))> = names.iter().filter_map(|n| Some((n, (save_like(n), zip.by_name(n).ok()?.size())))).collect();
            order.sort_by_key(|e| std::cmp::Reverse(e.1));
            let mut editable = |n: &str| {
                let Some(bytes) = read(&mut zip, n) else { return false };
                // Decoding a big entry just to rank it is slow (Stellaris' gamestate is tens
                // of MB): text-looking big entries count as editable without it.
                if bytes.len() > 1 << 20 {
                    !bytes[..4096].contains(&0) || fmt::pdxbin::looks(&bytes) || fmt::pillars::looks(&bytes) || fmt::numenera::packed(&bytes)
                } else {
                    !matches!(decode(&bytes).content, Content::Binary(_))
                }
            };
            let best = order.iter().map(|e| e.0).find(|n| editable(n)).cloned();
            // Nothing to edit in any: the largest one that can be read.
            best.or_else(|| {
                order.sort_by_key(|e| std::cmp::Reverse(e.1.1));
                order.iter().map(|e| e.0).find(|n| read(&mut zip, n).is_some()).cloned()
            })?
        }
    };
    let bytes = read(&mut zip, &chosen)?;
    ctx.zip_entries = names;
    Some((Layer::ZipEntry { archive: Arc::new(data.to_vec()), name: chosen }, bytes))
}

/// A Paradox `SAV…` file that ends in a zip: the game state inside it.
fn peel_pdx_sav(data: &[u8]) -> Option<(Layer, Vec<u8>)> {
    let h = fmt::pdxbin::SavHeader::read(data).filter(|h| h.zipped())?;
    let after = h.len + h.meta_len;
    let zip_at = if data.get(after..after + 4) == Some(b"PK\x03\x04") { after } else { h.len + crate::fmt::find_bytes(&data[h.len..], b"PK\x03\x04")? };
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    let mut out = Vec::new();
    zip.by_name("gamestate").ok()?.read_to_end(&mut out).ok()?;
    Some((Layer::PdxSav { original: Arc::new(data.to_vec()), zip_at }, out))
}

/// The game state of a Paradox `SAV…` archive: binary (ironman) or text.
fn pdx_sav_doc(data: &[u8], original: &[u8], opts: &Options) -> Option<TreeDoc> {
    use fmt::pdxbin::Game;
    let h = fmt::pdxbin::SavHeader::read(original)?;
    let game = Game::from_ext(&opts.ext);
    if !h.binary() {
        return fmt::pdx::parse(data).ok();
    }
    let mut lookup = vec![];
    if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(original)) {
        if let Ok(mut f) = zip.by_name("string_lookup") {
            let mut raw = Vec::new();
            if f.read_to_end(&mut raw).is_ok() {
                lookup = fmt::pdxbin::string_lookup(&raw);
            }
        }
    }
    fmt::pdxbin::parse_as(data, game, &lookup).ok()
}

/// Writes a zip entry back: the archive as it was when the entry is unchanged, else rebuilt.
fn zip_entry_close(archive: &[u8], name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let read = |entry: &str| -> Option<Vec<u8>> {
        let mut zip = zip::ZipArchive::new(Cursor::new(archive)).ok()?;
        let mut out = Vec::new();
        zip.by_name(entry).ok()?.read_to_end(&mut out).ok()?;
        Some(out)
    };
    if read(name).as_deref() == Some(data) {
        return Ok(archive.to_vec());
    }
    if name == fmt::bedrock_db::PLAYER {
        return fmt::bedrock_db::write_player(archive, data);
    }
    // Pillars of Eternity: the load screen's difficulty (saveinfo.xml) follows the save's.
    if name == "MobileObjects.save" && fmt::pillars::looks(data) {
        let info = fmt::pillars::difficulty_id(data).zip(read("saveinfo.xml")).and_then(|(id, xml)| fmt::pillars::saveinfo_with_difficulty(&xml, id));
        if let Some(info) = info {
            return rezip_after(Vec::new(), archive, &[(name, data), ("saveinfo.xml", &info)], false);
        }
    }
    // Stellaris: the load menu reads the save's name from `meta`, which follows the game
    // state's own `name` line.
    if name == "gamestate" {
        if let Some(meta) = read("meta").and_then(|m| pdx_meta_named(&m, data)) {
            return rezip_after(Vec::new(), archive, &[(name, data), ("meta", &meta)], false);
        }
    }
    rezip(archive, name, data, false)
}

/// The top `name="…"` line of a Paradox game state, near its start.
fn pdx_name_line(d: &[u8]) -> Option<(usize, usize)> {
    let head = &d[..d.len().min(4096)];
    let start = if head.starts_with(b"name=\"") { 0 } else { crate::fmt::find_bytes(head, b"\nname=\"")? + 1 };
    let end = head[start..].iter().position(|&c| c == b'\n').map(|i| start + i)?;
    Some((start, end))
}

/// `meta` with the game state's `name` line, when the two differ.
fn pdx_meta_named(meta: &[u8], state: &[u8]) -> Option<Vec<u8>> {
    let (a, b) = pdx_name_line(state)?;
    let (c, e) = pdx_name_line(meta)?;
    if meta[c..e] == state[a..b] {
        return None;
    }
    Some([&meta[..c], &state[a..b], &meta[e..]].concat())
}

/// Rebuild a zip, replacing `name` with `data` (and re-signing Ren'Py saves).
fn rezip(archive: &[u8], name: &str, data: &[u8], renpy: bool) -> Result<Vec<u8>, String> {
    rezip_after(Vec::new(), archive, &[(name, data)], renpy)
}

/// Writes a Paradox `SAV…` archive back around an edited game state. The metadata is kept
/// twice, at the start of the game state and on its own (after the header line, or as the
/// archive's `meta` entry), so the separate copy follows an edit to it.
fn pdx_sav_wrap(original: &[u8], zip_at: usize, data: &[u8]) -> Result<Vec<u8>, String> {
    let h = fmt::pdxbin::SavHeader::read(original).ok_or("the save's header can't be read")?;
    let mut prefix = original[..zip_at].to_vec();
    let inline = &original[h.len.min(zip_at)..zip_at];
    if h.binary() && !inline.is_empty() && !data.starts_with(inline) {
        if let Some(n) = fmt::pdxbin::token_prefix_len(inline, data) {
            prefix.truncate(h.len);
            prefix[15..23].copy_from_slice(format!("{n:08x}").as_bytes());
            prefix.extend_from_slice(&data[..n]);
        }
    }
    if !h.binary() && !inline.is_empty() && !data.starts_with(inline) {
        // Text: the copy is the `meta_data={ … }` block the game state starts with.
        if let (Some(old), Some(new)) = (fmt::pdx::first_block(inline), fmt::pdx::first_block(data)) {
            if inline[old..].iter().all(u8::is_ascii_whitespace) && data[..new].starts_with(b"meta_data") {
                let text = [&data[..new], &inline[old..]].concat();
                prefix.truncate(h.len);
                prefix[15..23].copy_from_slice(format!("{:08x}", text.len()).as_bytes());
                prefix.extend(text);
            }
        }
    }
    let mut meta_entry = None;
    if h.binary() {
        if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(original)) {
            if let Ok(mut f) = zip.by_name("meta") {
                let mut old = Vec::new();
                if f.read_to_end(&mut old).is_ok() && !old.is_empty() && !data.starts_with(&old) {
                    meta_entry = fmt::pdxbin::token_prefix_len(&old, data).map(|n| &data[..n]);
                }
            }
        }
    }
    let mut files = vec![("gamestate", data)];
    if let Some(m) = meta_entry {
        files.push(("meta", m));
    }
    rezip_after(prefix, original, &files, false)
}

/// `rezip` for several entries, with the new archive written after `prefix` (its offsets
/// count from the start of the whole file, as in the original).
fn rezip_after(prefix: Vec<u8>, archive: &[u8], files: &[(&str, &[u8])], renpy: bool) -> Result<Vec<u8>, String> {
    use zip::write::SimpleFileOptions;
    let err = |e: zip::result::ZipError| e.to_string();
    let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut src = zip::ZipArchive::new(Cursor::new(archive)).map_err(err)?;
    let mut start = Cursor::new(prefix);
    start.set_position(start.get_ref().len() as u64);
    let mut out = zip::ZipWriter::new(start);
    for i in 0..src.len() {
        let f = src.by_index_raw(i).map_err(err)?;
        let entry = f.name().to_string();
        if let Some((_, data)) = files.iter().find(|(n, _)| *n == entry) {
            drop(f);
            out.start_file(entry, deflated).map_err(err)?;
            out.write_all(data).map_err(|e| e.to_string())?;
        } else if renpy && entry == "signatures" {
            // The old signature no longer matches the edited log, and Ren'Py refuses
            // to load a save with a wrong signature even after the player says yes.
            // Re-sign with the player's own key; without a key, drop the entry so the
            // game asks once and then loads it.
            drop(f);
            if let Some(sig) = files.first().and_then(|(_, log)| crate::renpy_sign::sign(log)) {
                out.start_file("signatures", deflated).map_err(err)?;
                out.write_all(sig.as_bytes()).map_err(|e| e.to_string())?;
            }
        } else {
            out.raw_copy_file(f).map_err(err)?;
        }
    }
    Ok(out.finish().map_err(err)?.into_inner())
}

fn compress<W: Write>(mut enc: W, data: &[u8]) -> Result<W, String> {
    enc.write_all(data).map_err(|e| e.to_string())?;
    Ok(enc)
}

fn wrap(layer: &Layer, data: Vec<u8>) -> Result<Vec<u8>, String> {
    let io = |e: std::io::Error| e.to_string();
    Ok(match layer {
        Layer::RenpyZip { archive, .. } => rezip(archive, "log", &data, true)?,
        Layer::ZipEntry { archive, name } => zip_entry_close(archive, name, &data)?,
        Layer::PdxSav { original, zip_at } => pdx_sav_wrap(original, *zip_at, &data)?,
        Layer::RenpyPersistent { signed } => {
            let mut out = compress(ZlibEncoder::new(Vec::new(), Compression::new(3)), &data)?.finish().map_err(io)?;
            if *signed {
                let sig = crate::renpy_sign::sign(&data).ok_or(
                    "this persistent file must be signed, but your Ren'Py key wasn't found \
                     (%APPDATA%\\RenPy\\tokens). Saving it unsigned would make the game discard it.",
                )?;
                out.extend_from_slice(sig.as_bytes());
            }
            out
        }
        Layer::Utf8Bom => [BOM, &data].concat(),
        Layer::LenJson => fmt::lenjson::pack(&data),
        Layer::OldenEra { around } => fmt::olden_era::pack(around, &data),
        Layer::NineKings => fmt::nine_kings::pack(&data)?,
        Layer::Form(form) => fmt::forms::pack(form, &data)?,
        Layer::ContentWarning => fmt::content_warning::pack(&data)?,
        Layer::Framed(f) => fmt::framed::pack(f, &data)?,
        Layer::CharXor { key, tail } => fmt::charxor::pack(&data, *key, tail)?,
        Layer::JsonByPath { ends_with_newline } => json_by_path_close(&data, *ends_with_newline)?,
        Layer::Base64Values { crlf } => base64_values_close(&data, *crlf)?,
        Layer::NulPadded(n) => [data, vec![0u8; *n]].concat(),
        Layer::CodePage(name) => {
            let text = std::str::from_utf8(&data).map_err(|e| e.to_string())?;
            let page = encoding_rs::Encoding::for_label(name.as_bytes()).ok_or("unknown code page")?;
            let (out, _, bad) = page.encode(text);
            if bad {
                return Err(format!("This game keeps its text in {name}, which doesn't have all of these letters"));
            }
            out.into_owned()
        }
        Layer::Utf16 { big_endian, bom } => {
            let s = String::from_utf8(data).map_err(|_| "UTF-16 layer needs text".to_string())?;
            let mut out = match (bom, big_endian) {
                (false, _) => vec![],
                (true, true) => vec![0xFE, 0xFF],
                (true, false) => vec![0xFF, 0xFE],
            };
            for u in s.encode_utf16() {
                out.extend_from_slice(&if *big_endian { u.to_be_bytes() } else { u.to_le_bytes() });
            }
            out
        }
        Layer::Bloons => fmt::bloons::close(&data),
        Layer::PaddedGzip(size) => {
            let mut out = compress(GzEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?;
            if out.len() > *size {
                return Err("The save no longer fits in the file's fixed size".into());
            }
            out.resize(*size, 0);
            out
        }
        Layer::Gzip => compress(GzEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?,
        Layer::Zlib => compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?,
        Layer::Deflate => compress(flate2::write::DeflateEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?,
        Layer::Zstd => zstd_frame(&data)?,
        Layer::Lz4 => compress(lz4_flex::frame::FrameEncoder::new(Vec::new()), &data)?.finish().map_err(|e| e.to_string())?,
        Layer::Ac8(p) => fmt::ac8::close(p, &data)?,
        Layer::Sv6(p) => fmt::sv6::close(p, &data)?,
        Layer::Sv4(p) => fmt::sv4::close(p, &data)?,
        Layer::Grimrock(p) => fmt::grimrock::close(p, &data)?,
        Layer::Grimrock2(p) => fmt::grimrock2::close(p, &data)?,
        Layer::Ottd(p) => fmt::ottd::close(p, &data)?,
        Layer::Underrail(p) => fmt::underrail::close(p, &data)?,
        Layer::Lz4Net(p) => fmt::lz4net::close(p, &data),
        Layer::Ff8Pc(p) => fmt::ff8pc::close(p, &data)?,
        Layer::GreedFall(p) => fmt::greedfall::close(p, &data)?,
        Layer::JediFo(p) => fmt::jedi::close(p, &data)?,
        Layer::Prey(p) => fmt::prey::close(p, &data)?,
        Layer::Lotf(p) => fmt::lotf::close(p, &data)?,
        Layer::CrimeBoss(p) => fmt::crime_boss::close(p, &data)?,
        Layer::Wuchang(p) => fmt::wuchang::close(p, &data)?,
        Layer::KeptCrc(p) => fmt::kept_crc::close(p, &data),
        Layer::SizedZlib => {
            let packed = compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?;
            let mut out = 12u32.to_le_bytes().to_vec();
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend(packed);
            out
        }
        Layer::SaveZlib => {
            let packed = compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?;
            let mut out = b"SAVE\x01\x00\x00\x00".to_vec();
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(packed);
            out
        }
        Layer::Evas => {
            let mut h = flate2::Crc::new();
            h.update(&data);
            let mut out = b"EVAS\x01\x00\x00\x00".to_vec();
            out.extend_from_slice(&data);
            out.extend_from_slice(&h.sum().to_le_bytes());
            out
        }
        Layer::Ddda => fmt::ddda::pack(&data)?,
        Layer::Snappy => compress(snap::write::FrameEncoder::new(Vec::new()), &data)?.into_inner().map_err(|e| e.to_string())?,
        Layer::Mgsv { key } => fmt::mgsv::encrypt(key, &data),
        // The packing's signature needs a key only the game has. It opens plain text just the same.
        Layer::Scsc => data,
        Layer::Xz => {
            let mut out = Vec::new();
            lzma_rs::xz_compress(&mut &data[..], &mut out).map_err(io)?;
            out
        }
        Layer::Bzip2 => compress(bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::default()), &data)?
            .finish()
            .map_err(io)?,
        Layer::Base64 => STANDARD.encode(&data).into_bytes(),
        Layer::Base64Lines { width, crlf } => {
            let b64 = STANDARD.encode(&data);
            let nl = if *crlf { "\r\n" } else { "\n" };
            b64.as_bytes().chunks(*width).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(nl).into_bytes()
        }
        Layer::LzString => {
            let s = String::from_utf8(data).map_err(|_| "LZString layer needs UTF-8 text".to_string())?;
            lz_str::compress_to_base64(s.as_str()).into_bytes()
        }
        Layer::RpgMzZlib => {
            // RPG Maker MZ uses pako.deflate(level 1, to:"string") and writes that string as UTF-8.
            let zipped = compress(ZlibEncoder::new(Vec::new(), Compression::new(1)), &data)?.finish().map_err(io)?;
            zipped.iter().map(|&b| b as char).collect::<String>().into_bytes()
        }
        Layer::UriEscape => {
            let s = String::from_utf8(data).map_err(|_| "escaped layer needs text".to_string())?;
            uri_escape(&s).into_bytes()
        }
        Layer::JsEscape => {
            let s = String::from_utf8(data).map_err(|_| "escaped layer needs text".to_string())?;
            js_escape(&s).into_bytes()
        }
        Layer::Xor(k) => data.iter().map(|b| b ^ k).collect(),
        Layer::Ptde => fmt::fromsoft::ptde_unpad(&data)?,
        Layer::ClickerHeroes(zlib) => {
            let zipped = if *zlib {
                compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?
            } else {
                compress(flate2::write::DeflateEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?
            };
            let mut out = CLICKER_KEYS[usize::from(*zlib)].as_bytes().to_vec();
            out.extend(STANDARD.encode(zipped).into_bytes());
            out
        }
        Layer::Header { head, key, label } => {
            let mut out = head.to_vec();
            let data = if *label == EXIT_GUNGEON {
                let bare = unquote_refs(&data);
                if !refs_hold(&bare) || quote_refs(&bare) != data {
                    return Err("a value that holds $iref: must be the reference alone and name an object of this save".into());
                }
                bare
            } else {
                data
            };
            out.extend(if key.is_empty() { data } else { xor_key(&data, key.as_bytes()) });
            out
        }
        Layer::XorKey(k) => xor_key(&data, k.as_bytes()),
        Layer::Keyed(w) => fmt::keyed::close(w, &data),
        Layer::Ff16 { png, entry, .. } => {
            let c = fmt::ff16::chunk(png).ok_or("the save's picture has lost its save data")?;
            png_replace(png, &fmt::ff16::CHUNK, &fmt::ff16::repack_chunk(c, *entry, &data)?)?
        }
        Layer::KhPng { png, entry, .. } => png_replace(png, &fmt::khpng::CHUNK, &fmt::khpng::repack(png, *entry, &data)?)?,
        Layer::PngChunk { png, chunk } => png_replace(png, chunk, &compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?)?,
        Layer::FileBundle { files, name } => {
            let mut out = Vec::new();
            for (n, bytes) in files.iter() {
                let units: Vec<u16> = n.encode_utf16().collect();
                out.extend((units.len() as i32).to_le_bytes());
                units.iter().for_each(|u| out.extend(u.to_le_bytes()));
                let body = if n == name { &data } else { bytes };
                out.extend((body.len() as i32).to_le_bytes());
                out.extend(body);
            }
            out
        }
        Layer::Palworld { double } => {
            let inner = compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?;
            let payload = if *double {
                compress(ZlibEncoder::new(Vec::new(), Compression::default()), &inner)?.finish().map_err(io)?
            } else {
                inner.clone()
            };
            let mut out = (data.len() as u32).to_le_bytes().to_vec();
            out.extend((inner.len() as u32).to_le_bytes());
            out.extend(b"PlZ");
            out.push(if *double { 0x32 } else { 0x31 });
            out.extend(payload);
            out
        }
        Layer::HogwartsDb { head, size_at, count_at, tail, block: 0 } => {
            // An uncompressed database is the whole array.
            let mut out = head.as_ref().clone();
            out[*count_at..count_at + 4].copy_from_slice(&u32::try_from(data.len()).map_err(|_| "database too large")?.to_le_bytes());
            out[*size_at..size_at + 8].copy_from_slice(&((data.len() + 4) as u64).to_le_bytes());
            out.extend_from_slice(&data);
            out.extend_from_slice(tail);
            out
        }
        Layer::HogwartsDb { head, size_at, count_at, tail, block } => {
            // The array holds [len + 4][len][database], cut into chunks that Oodle packs.
            let mut inner = ((data.len() + 4) as u32).to_le_bytes().to_vec();
            inner.extend((data.len() as u32).to_le_bytes());
            inner.extend_from_slice(&data);
            let parts: Vec<&[u8]> = inner.chunks(*block as usize).collect();
            let packed = crate::par::map(&parts, |p| crate::oodle::compress(p));
            let mut arr = Vec::with_capacity(inner.len() / 3);
            for (c, p) in packed.into_iter().zip(&parts) {
                let c = c.ok_or("Couldn't pack the database again (no compression library found)")?;
                for v in [0x9E2A_83C1u64, *block, c.len() as u64, p.len() as u64, c.len() as u64, p.len() as u64] {
                    arr.extend(v.to_le_bytes());
                }
                arr.extend(c);
            }
            let mut out = head.as_ref().clone();
            out[*count_at..count_at + 4].copy_from_slice(&(arr.len() as u32).to_le_bytes());
            out[*size_at..size_at + 8].copy_from_slice(&((arr.len() + 4) as u64).to_le_bytes());
            out.extend(arr);
            out.extend_from_slice(tail);
            out
        }
        Layer::Ff9 => fmt::ff9::encrypt(&data)?,
        Layer::Ffxv { foot } => fmt::ffxv::encrypt(&data, foot)?,
        Layer::Ao { kai: None } => fmt::ao::zstd_pack(&data)?,
        Layer::Ao { kai: Some(o) } => {
            let mut d = data.clone();
            fmt::ao::fix_sums(&mut d);
            fmt::ao::cle_pack(&d, o)?
        }
        Layer::Forspoken { foot } => fmt::forspoken::encrypt(&data, foot)?,
        Layer::Dq11 { header } => fmt::dq11::pack(&data, header)?,
        Layer::Koei(w) => fmt::koei::pack(w, &data)?,
        Layer::Torchlight(w) => fmt::torchlight::pack(w, &data)?,
        Layer::Chronicon(w) => fmt::chronicon::pack(w, &data)?,
        Layer::CotlSeal(s) => fmt::cotl::seal(s, &data),
        Layer::CotlBlocks(b) => fmt::cotl::pack(b, &data),
        Layer::CotlZb => [b"ZB", &data[..]].concat(),
        Layer::Dqb2 { header } => fmt::dqb2::pack(&data, header)?,
        Layer::Saofb { tail } => fmt::saofb::pack(&data, tail)?,
        Layer::Ds2(w) => fmt::ds2::pack(w, &data)?,
        Layer::Ds1(w) => fmt::ds1::pack(w, &data)?,
        Layer::P5r { head } => fmt::p5r::pack(head, &data),
        Layer::BedrockLog(log) => fmt::bedrock_db::write_log(log, &data),
        Layer::P5rConsole(was) => fmt::p5r_console::pack(was, &data).ok_or("the Persona 5 Royal data changed size")?,
        Layer::Ff12 { turn } => fmt::ff12::pack(*turn, &data)?,
        Layer::Ff13 { head } => fmt::ff13::pack(head, &data),
        Layer::Ffr { head } => fmt::ffr::pack(head, &data),
        Layer::MetroPlayer { head } => fmt::metro::pack_player(head, &data),
        Layer::Bioshock { chunks } => fmt::bioshock::pack(chunks, &data)?,
        Layer::Ue3Pkg(l) => fmt::ue3pkg::pack(l, &data)?,
        Layer::Rgg(w) => fmt::rgg::encrypt(w, &data),
        Layer::LostCrown(w) => fmt::lost_crown::pack(w, &data)?,
        Layer::RemedyCrc { head } => {
            let mut h = flate2::Crc::new();
            h.update(&data);
            let mut out = head.to_vec();
            out.extend(h.sum().to_le_bytes());
            out.extend(&data);
            out
        }
        Layer::Rgmh { original, blocks } => fmt::rgmh::pack_from(original, blocks, &data)?,
        Layer::Copeck { pack, entry, .. } => copeck_put(pack, *entry, &data)?,
        Layer::MetroDezp { layout } => fmt::metro::pack_dezp(layout, &data)?,
        Layer::Sn2(l) => fmt::sn2::pack(l, &data)?,
        Layer::AtomicHeart(l) => fmt::atomic_heart::pack(l, &data)?,
        Layer::Deathloop(l) => fmt::deathloop::pack(l, &data)?,
        Layer::OblivionRemastered(l) => fmt::oblivion_remastered::pack(l, &data)?,
        Layer::Pbz(l) => fmt::pbz::pack(l, &data)?,
        Layer::Rdr1 => fmt::rdr::pack_1(&data)?,
        Layer::Rdr2 => fmt::rdr::pack_2(&data)?,
        Layer::Gta5 => fmt::gta5::pack(&data)?,
        Layer::PalworldOodle => {
            let packed = crate::oodle::compress(&data).ok_or("Couldn't pack the save again (no compression library found)")?;
            let mut out = (data.len() as u32).to_le_bytes().to_vec();
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend(b"PlM1");
            out.extend(packed);
            out
        }
        Layer::Es3 { password, iv } => fmt::crypto::es3_encrypt(&data, password, iv)?,
        // Packed again only when something changed: another packer gives other bytes.
        Layer::KiriKiri { wrap, original } => match fmt::kirikiri::unwrap(original) {
            Some((_, same)) if same == data => original.to_vec(),
            _ => fmt::kirikiri::wrap(&data, wrap)?,
        },
        Layer::GodotPack { info, original } => match fmt::godot_pack::unpack(original) {
            Some((_, same)) if same == data => original.to_vec(),
            _ => fmt::godot_pack::pack(&data, info)?,
        },
        Layer::GodotEnc(info) => fmt::crypto::godot_encrypt(&data, info)?,
        Layer::Terraria => fmt::crypto::terraria_encrypt(&data),
        Layer::Supergiant { header } => fmt::luabins::close(header, &data),
        Layer::Bnd4 { archive, name, key, iv } => fmt::containers::bnd4_replace(archive, name, &data, *key, iv)?,
        Layer::Region { archive, index, kind } => fmt::containers::region_replace(archive, *index, &data, *kind)?,
        Layer::HollowKnight => fmt::crypto::hollow_knight_encrypt(&data),
        Layer::FalloutShelter => fmt::crypto::fallout_shelter_encrypt(&data),
        Layer::AxiomVerge => fmt::crypto::axiom_verge_encrypt(&data),
        Layer::ThisWarOfMine(head) => fmt::twom::pack(head, &data)?,
        Layer::SplitFiction(layout) => fmt::splitfiction::pack(&data, layout)?,
        Layer::PotionCraft => fmt::potion::pack(&data)?,
        Layer::Wreckfest => fmt::wreckfest::pack(&data)?,
        Layer::NonFinite => fmt::nonfinite::pack(&data)?,
        Layer::Bloodstained { tail } => fmt::bloodstained::pack(&data, tail),
        Layer::Wwz { seed } => fmt::wwz::pack(*seed, &data)?,
        Layer::Payday2 { plain } => fmt::payday2::pack(plain, &data)?,
        Layer::HyperLightDrifter { head, json } => fmt::hld::pack(head, json, &data),
        Layer::DontStarve => fmt::dontstarve::pack(&data),
        Layer::GeometryDash { original } => fmt::geometrydash::pack(&data, original)?,
        Layer::CrossCode { original } => fmt::crosscode::pack(&data, original)?,
        Layer::MadMax { plain } => fmt::madmax::pack(plain, &data)?,
        Layer::Shifted => fmt::shifted::pack(&data),
        Layer::CookieClicker { wrap, plain } => fmt::cookieclicker::pack(wrap, plain, &data),
        Layer::HotlineMiami { original } => fmt::hotlinemiami::pack(original, &data)?,
        Layer::LooseJson => fmt::looseson::pack(&data),
        Layer::Packed(p) => p.close(&data)?,
        Layer::XorFound(k) => k.apply(&data)?,
        Layer::Base64Text { head, tail } => format!("{head}{}{tail}", STANDARD.encode(&data)).into_bytes(),
        Layer::DeadIsland { original } => fmt::deadisland::pack(original, &data)?,
        Layer::P3rSteam => fmt::p3r::steam_encrypt(&data),
        Layer::Antimatter { kind, version } => fmt::antimatter::close(*kind, version, &data)?,
        Layer::NestedJson { paths, original } => fmt::nested::close(&data, paths, original)?,
        Layer::Mandarin { original, game, user } => fmt::mandarin::encrypt(&data, original, &fmt::mandarin::GAMES[*game], *user)?,
        Layer::Lime { original, user } => fmt::lime::encrypt(&data, original, *user)?,
        Layer::Autostrong { game } => fmt::autostrong::encrypt(&data, *game)?,
        Layer::DsssPlain => fmt::ree::seal_plain(&data)?,
        Layer::Bl4 { user } => fmt::bl4::encrypt(&data, user)?,
        Layer::Acnh { header } => fmt::acnh::crypt(&data, header)?,
        Layer::Sw5 { account, seed } => fmt::sw5::encrypt(&data, *account, *seed)?,
        Layer::Sow { user } => fmt::sow::encrypt(&data, *user),
        Layer::DoomEternal { steam, nonce, name } => fmt::doometernal::encrypt(&data, nonce, *steam, name),
        Layer::Kcd(p) => fmt::kcd::close(p, &data)?,
        Layer::Citrus { original, curve, steam } => fmt::citrus::encrypt(&data, original, *curve, *steam)?,
        Layer::RegFile(meta) => fmt::regfile::save(meta, &data)?,
        Layer::Sol { original } => fmt::sol::save(original, &data)?,
        Layer::Mcd => fmt::mcd::pack(&data),
        Layer::Nms { scrambled } => fmt::nms::pack(&data, *scrambled)?,
        Layer::Stoneshard { salt } => fmt::stoneshard::pack(salt, &data)?,
        Layer::Astroneer => fmt::uepack::astro_pack(&data),
        Layer::SizePrefixedGvas => {
            let mut v = (data.len() as u32).to_le_bytes().to_vec();
            v.extend_from_slice(&data);
            v
        }
        Layer::Satisfactory { info } => fmt::uepack::sat_pack(info, &data)?,
        Layer::Civ7 { info } => fmt::civ7::pack(info, &data)?,
        Layer::Tld { wrapped } => fmt::tld::pack(wrapped, &data)?,
        Layer::Ffpr { wrapped, bom } => fmt::ffpr::pack(wrapped, *bom, &data)?,
        Layer::Haxe { original } => fmt::haxe::save(original, &data)?,
        Layer::DeadCells { header } => fmt::deadcells::close(header, &data)?,
        Layer::Katana { kind, plain } => fmt::katana::close(*kind, plain, &data)?,
        Layer::LegoTt => fmt::ttgames::close(&data),
        Layer::Aot3 { original } => fmt::aot3::close(original, &data)?,
        Layer::Sum(s) => {
            let mut d = data;
            s.fix(&mut d)?;
            d
        }
        Layer::Ps2Card { image, file } => {
            let card = fmt::memcard::Ps2Card::open(image).ok_or("the memory card image no longer reads")?;
            let mut out = card.write_file(image, file, &data)?;
            // .hack keeps each slot's checksum and preview in the folder's system file.
            if fmt::dothack::is_slot_file(&file.name) {
                if let Some(c) = fmt::memcard::Ps2Card::open(&out) {
                    let folder = file.name.rsplit_once('/').map_or("", |x| x.0).to_string();
                    let sys = c.files(&out).and_then(|fs| fs.into_iter().find(|f| fmt::dothack::is_system_file(&f.name) && f.name.starts_with(&folder)));
                    if let Some(sys) = sys {
                        if let Some(old) = c.read_file(&out, &sys) {
                            if let Some(new) = fmt::dothack::system_after(&file.name, &old, &data) {
                                if new != old {
                                    out = c.write_file(&out, &sys, &new)?;
                                }
                            }
                        }
                    }
                }
            }
            out
        }
        Layer::Dsv { footer } => [&data[..], footer].concat(),
        Layer::Duc { header } => [header, &data[..]].concat(),
        Layer::Kh3 { account } => fmt::kh3::close(account, &data)?,
        Layer::Fantasian { original, record } => fmt::fantasian::close(original, record, &data)?,
        Layer::Saturn { kind, original, .. } => fmt::saturn::save(*kind, original, &data)?,
        Layer::SaturnImage { image, save, .. } => fmt::saturn::write(image, save, &data)?,
        Layer::PsSave { kind, original, name } => fmt::pssave::save(*kind, original, name, &data)?,
        Layer::Dci { header } => fmt::dreamcast::dci_close(header, &data)?,
        Layer::Cart { kind, original } => fmt::cartsave::close(*kind, original, &data)?,
        Layer::Pak { image, game } => fmt::mpk::put_game(image, game, &data)?,
        Layer::Vms { off } => fmt::dreamcast::vms_close(&data, *off)?,
        Layer::Apollo { id, file, var, original } => crate::apollo::console::close(id, file, var, original, &data)?,
        Layer::Ps1Card { image, offset, blocks } => {
            fmt::memcard::ps1_write(image, *offset, &fmt::memcard::Ps1Save { name: String::new(), blocks: blocks.clone() }, &data)?
        }
        Layer::Cdpr { prefix, fzlc, sizes, footer, tagged } => {
            let mut out = prefix.as_ref().clone();
            let mut sizes = sizes.clone();
            if data.len() != sizes.iter().map(|&n| n as usize).sum::<usize>() {
                // The Witcher 3's chunks are all as big as the first, except the last.
                // Cyberpunk's section table holds positions in the data, so it stays the same size.
                // A lone chunk is that last one, so the size the game uses stands in for it.
                let full = if sizes.len() == 1 { sizes[0].max(0x10_0000) } else { sizes[0] } as usize;
                let room = (prefix.len() - fzlc - 12) / 12;
                if *tagged || full == 0 || data.is_empty() || data.len().div_ceil(full) > room {
                    return Err("this save's data can't change size".into());
                }
                sizes = data.chunks(full).map(|c| c.len() as u32).collect();
                out[fzlc + 4..fzlc + 8].copy_from_slice(&(sizes.len() as u32).to_le_bytes());
                out[fzlc + 12..].fill(0);
            }
            let mut at = 0;
            let parts: Vec<(usize, u32)> = sizes
                .iter()
                .map(|&n| {
                    let from = at;
                    at += n as usize;
                    (from, n)
                })
                .collect();
            let chunks = crate::par::map(&parts, |&(from, n)| {
                let mut chunk = if *tagged { [&b"4ZLX"[..], &n.to_le_bytes()].concat() } else { vec![] };
                chunk.extend(lz4_flex::block::compress(&data[from..from + n as usize]));
                chunk
            });
            let mut end = out.len();
            for (k, chunk) in chunks.into_iter().enumerate() {
                end += chunk.len();
                let e = fzlc + 12 + 12 * k;
                out[e..e + 4].copy_from_slice(&(chunk.len() as u32).to_le_bytes());
                out[e + 4..e + 8].copy_from_slice(&sizes[k].to_le_bytes());
                if k + 1 < sizes.len() {
                    out[e + 8..e + 12].copy_from_slice(&(end as u32).to_le_bytes());
                }
                out.extend(chunk);
            }
            // Cyberpunk's tail ends with the file position of its section table ("EDON") and
            // "DONE"; the table moves when the packed data changes size.
            let mut tail = footer.as_ref().clone();
            if tail.len() >= 8 && tail.ends_with(b"ENOD") {
                if let Some(pos) = crate::fmt::find_bytes(&tail, b"EDON") {
                    let n = tail.len();
                    tail[n - 8..n - 4].copy_from_slice(&((out.len() + pos) as u32).to_le_bytes());
                }
            }
            out.extend_from_slice(&tail);
            out
        }
        Layer::Owlcat { archive } => fmt::owlcat::save(archive, &data)?,
        Layer::Borderlands { original, plain } => {
            if data == **plain {
                original.to_vec()
            } else {
                fmt::borderlands::pack(&data)?
            }
        }
        Layer::GrimDawn { seed, plan } => fmt::grimdawn::encrypt(*seed, plan, &data)?,
        Layer::Torchlight2 => fmt::torchlight2::pack(&data),
        Layer::Larian { archive, file } => fmt::larian::save(archive, file, &data)?,
        Layer::Wasteland3 { original } => fmt::wasteland3::pack(original, &data)?,
        Layer::Numenera { original } => fmt::numenera::pack(original, &data)?,
        Layer::Es2Wrap { version } => {
            let packed = compress(ZlibEncoder::new(Vec::new(), Compression::default()), &data)?.finish().map_err(io)?;
            let mut out = vec![0xDE, 0xC0, 0xDE, 0x00];
            out.extend(version.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend(packed);
            out
        }
        Layer::Me1Header { header } => {
            let mut out = header.to_vec();
            out.extend_from_slice(&data);
            out
        }
        Layer::Me1Le { block } => {
            let bs = (*block as usize).max(1);
            let parts: Vec<&[u8]> = data.chunks(bs).collect();
            let packed = crate::par::map(&parts, |p| compress(ZlibEncoder::new(Vec::new(), Compression::default()), p).and_then(|e| e.finish().map_err(io)));
            let mut table = Vec::new();
            let mut body = Vec::new();
            for (c, p) in packed.into_iter().zip(&parts) {
                let c = c?;
                table.extend((c.len() as u32).to_le_bytes());
                table.extend((p.len() as u32).to_le_bytes());
                body.extend(c);
            }
            let mut out = Vec::with_capacity(body.len() + 64);
            for v in [0x9E2A_83C1u32, *block, body.len() as u32, data.len() as u32] {
                out.extend(v.to_le_bytes());
            }
            out.extend(table);
            out.extend(body);
            let crc = fmt::crc32_bzip2(&out);
            out.extend(crc.to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out
        }
        Layer::Dbpf { original } => fmt::dbpf::rebuild(original, &data, fmt::sims2::editable)?,
        Layer::Dbpf4 { original } => fmt::sims4::rebuild(original, &data)?,
        Layer::Dbpf3 { original } => fmt::sims3::rebuild(original, &data)?,
        Layer::Xcom { header, crc_at, xcom2, sizes, block } => {
            let same = data.len() == sizes.iter().map(|&n| n as usize).sum::<usize>();
            // XCOM 2 reads its chunks one after the other whatever their sizes, so a save that grew or
            // shrank is cut into chunks of the block size; the older game's saves keep their sizes.
            if !same && (!*xcom2 || *block == 0) {
                return Err("this save's data can't change size".into());
            }
            let sizes: Vec<u32> = if same {
                sizes.clone()
            } else {
                let b = *block as usize;
                (0..data.len().div_ceil(b)).map(|i| (data.len() - i * b).min(b) as u32).collect()
            };
            let mut at = 0;
            let parts: Vec<(usize, u32)> = sizes
                .iter()
                .map(|&n| {
                    let from = at;
                    at += n as usize;
                    (from, n)
                })
                .collect();
            let packed = crate::par::map(&parts, |&(from, n)| lzokay_native::compress(&data[from..from + n as usize]).map_err(|e| format!("{e:?}")));
            let mut body = Vec::with_capacity(data.len() / 2);
            for (c, &(_, n)) in packed.into_iter().zip(&parts) {
                let c = c?;
                for v in [0x9E2A_83C1u32, *block, c.len() as u32, n, c.len() as u32, n] {
                    body.extend(v.to_le_bytes());
                }
                body.extend(c);
            }
            let mut out = header.as_ref().clone();
            out[*crc_at..crc_at + 4].copy_from_slice(&fmt::crc32_bzip2(&body).to_le_bytes());
            if *xcom2 {
                out[8..12].fill(0);
                let crc = fmt::crc32_bzip2(&out);
                out[8..12].copy_from_slice(&crc.to_le_bytes());
            } else {
                let len = u32::from_le_bytes(out[1016..1020].try_into().unwrap()) as usize;
                let crc = fmt::crc32_bzip2(&out[..len]);
                out[1020..1024].copy_from_slice(&crc.to_le_bytes());
            }
            out.extend(body);
            out
        }
        Layer::Civ5 { chunked, trailer } => {
            // Written the way the game does: everything, then a sync flush and no final block,
            // cut into 64 KiB chunks.
            // The header is edited with the game data and may have changed.
            let (start, data) = fmt::civ5::split(&data).ok_or("the start of the unpacked data was changed, so it can't be packed again")?;
            let mut out = start.to_vec();
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            e.write_all(data).map_err(|e| e.to_string())?;
            e.flush().map_err(|e| e.to_string())?;
            if *chunked {
                for c in e.get_ref().chunks(CIV5_CHUNK) {
                    out.extend((c.len() as u32).to_le_bytes());
                    out.extend_from_slice(c);
                }
            } else {
                out.extend_from_slice(e.get_ref());
            }
            out.extend_from_slice(trailer);
            out
        }
    })
}

/// `data` read as JSON text (UTF-8, trimmed, then `parse_json`), worked out at most once:
/// several readers ask the same question of the same data, and parsing a big save is slow.
struct JsonOnce<'a> {
    data: &'a [u8],
    value: std::cell::OnceCell<Option<Value>>,
}

impl<'a> JsonOnce<'a> {
    fn new(data: &'a [u8]) -> Self {
        JsonOnce { data, value: std::cell::OnceCell::new() }
    }

    /// `std::str::from_utf8(data).ok().and_then(|t| parse_json(t.trim()))`, by reference.
    fn get(&self) -> Option<&Value> {
        self.value
            .get_or_init(|| if not_json_start(self.data) { None } else { std::str::from_utf8(self.data).ok().and_then(|t| parse_json(t.trim())) })
            .as_ref()
    }

    fn is_json(&self) -> bool {
        self.get().is_some()
    }

    /// The answer, if it was asked for.
    fn into_parsed(self) -> Option<Option<Value>> {
        self.value.into_inner()
    }
}

/// Whether the editor has a screen for this save on its own.
fn has_screen(save: &[u8]) -> bool {
    thread_local!(static LOOKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    // A container inside the save doesn't look into its own saves again: files nested many
    // times over would take twice as long at every level.
    if LOOKING.replace(true) {
        return false;
    }
    let found = match &decode_with(save, &Options::default()).content {
        Content::Tree(t) => crate::game_ui::detect(&t.kind_name, &t.view).is_some(),
        _ => false,
    };
    LOOKING.set(false);
    found
}

/// Of the saves in one container, the first with a screen of its own, else the first.
fn first_known<T>(saves: &[T], read: impl Fn(&T) -> Vec<u8>) -> Option<&T> {
    if saves.len() < 2 {
        return saves.first();
    }
    saves.iter().find(|s| has_screen(&read(s))).or(saves.first())
}

fn peel(data: &[u8], ctx: &mut Ctx, json: &JsonOnce) -> Option<(Layer, Vec<u8>)> {
    // The reader unpacks the file and packs it again on its own.
    if fmt::dark_envoy::looks(data) {
        return None;
    }
    if let Some((s, p)) = fmt::cotl::unseal(data) {
        return Some((Layer::CotlSeal(s), p));
    }
    if data.starts_with(b"ZB\x1f\x8b") {
        return Some((Layer::CotlZb, data[2..].to_vec()));
    }
    if fmt::sv6::maybe(data) {
        if let Some((p, inner)) = fmt::sv6::open(data) {
            return Some((Layer::Sv6(p), inner));
        }
    }
    if ctx.opts.ext.eq_ignore_ascii_case("sv4") && fmt::sv4::maybe(data) {
        if let Some((p, inner)) = fmt::sv4::open(data) {
            return Some((Layer::Sv4(p), inner));
        }
    }
    if fmt::underrail::maybe(data) {
        if let Some((p, inner)) = fmt::underrail::open(data) {
            return Some((Layer::Underrail(p), inner));
        }
    }
    if fmt::lz4net::maybe(data) {
        if let Some((p, inner)) = fmt::lz4net::open(data) {
            return Some((Layer::Lz4Net(p), inner));
        }
    }
    if fmt::ff8pc::maybe(data) {
        if let Some((p, inner)) = fmt::ff8pc::open(data) {
            return Some((Layer::Ff8Pc(p), inner));
        }
    }
    if fmt::greedfall::maybe(data) {
        if let Some((p, inner)) = fmt::greedfall::open(data) {
            return Some((Layer::GreedFall(p), inner));
        }
    }
    if fmt::ottd::maybe(data) {
        if let Some((p, inner)) = fmt::ottd::open(data) {
            return Some((Layer::Ottd(p), inner));
        }
    }
    if fmt::kcd::maybe(data) {
        if let Some((p, inner)) = fmt::kcd::open(data) {
            return Some((Layer::Kcd(p), inner));
        }
    }
    if fmt::grimrock::maybe(data) {
        if let Some((p, inner)) = fmt::grimrock::open(data) {
            return Some((Layer::Grimrock(p), inner));
        }
        if let Some((p, inner)) = fmt::grimrock2::open(data) {
            return Some((Layer::Grimrock2(p), inner));
        }
    }
    if fmt::oblivion_remastered::looks(data) {
        match fmt::oblivion_remastered::unpack(data) {
            Ok((l, p)) => {
                return Some((Layer::OblivionRemastered(Arc::new(l)), p));
            }
            Err(e) => {
                ctx.hint = Some(if e.contains("compression library") { format!("{e}. {}", crate::i18n::tr_any(crate::oodle::MISSING)) } else { e });
                return None;
            }
        }
    }
    if data.starts_with(b"GVAS") {
        if let Some((p, inner)) = fmt::ac8::open(data) {
            return Some((Layer::Ac8(p), inner));
        }
        if let Some((p, inner)) = fmt::jedi::open(data) {
            return Some((Layer::JediFo(p), inner));
        }
        if let Some((p, inner)) = fmt::lotf::open(data) {
            return Some((Layer::Lotf(p), inner));
        }
        if let Some((p, inner)) = fmt::crime_boss::open(data) {
            return Some((Layer::CrimeBoss(p), inner));
        }
    }
    if let Some((p, inner)) = fmt::kept_crc::open(data) {
        return Some((Layer::KeptCrc(p), inner));
    }
    if let Some((p, inner)) = fmt::wuchang::open(data) {
        return Some((Layer::Wuchang(p), inner));
    }
    if data.starts_with(b"CRY3SDK") {
        if let Some((p, inner)) = fmt::prey::open(data) {
            return Some((Layer::Prey(p), inner));
        }
    }
    if let Some(padded) = fmt::fromsoft::ptde_pad(data) {
        return Some((Layer::Ptde, padded));
    }
    for (zlib, key) in [(false, CLICKER_KEYS[0]), (true, CLICKER_KEYS[1])] {
        let zipped = data.strip_prefix(key.as_bytes()).and_then(|body| STANDARD.decode(body.trim_ascii()).ok());
        // A zlib stream is a 2-byte header, bare deflate, and a 4-byte checksum.
        if let Some(plain) = zipped.and_then(|z| inflate_raw(if zlib { z.get(2..z.len().checked_sub(4)?)? } else { &z }).ok()) {
            return Some((Layer::ClickerHeroes(zlib), plain));
        }
    }
    if let Some((head, key, label, plain)) = peel_header(data) {
        return Some((Layer::Header { head: Arc::new(head), key, label }, plain));
    }
    // 12-byte size header and a zlib stream: only when both sizes match.
    if data.len() > 14 && data[..4] == [12, 0, 0, 0] && data[12] == 0x78 {
        let raw = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        let packed = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
        if packed == data.len() - 12 && raw > 0 && raw < (1 << 30) {
            let mut out = Vec::with_capacity(raw);
            if flate2::read::ZlibDecoder::new(&data[12..]).read_to_end(&mut out).is_ok() && out.len() == raw {
                return Some((Layer::SizedZlib, out));
            }
        }
    }
    // Bravely Default II: "SAVE", 1, the unpacked size, a zlib stream with a GVAS save inside.
    if data.len() > 16 && data.starts_with(b"SAVE\x01\x00\x00\x00") {
        let raw = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        if raw > 0 && raw < (1 << 30) {
            let mut out = Vec::with_capacity(raw);
            if flate2::read::ZlibDecoder::new(&data[12..]).read_to_end(&mut out).is_ok() && out.len() == raw && out.starts_with(b"GVAS") {
                return Some((Layer::SaveZlib, out));
            }
        }
    }
    // Dragon's Dogma: Dark Arisen: only a 512 KB file whose header, sizes and checksum all agree.
    if data.len() == fmt::ddda::FILE_SIZE && data.starts_with(&[21, 0, 0, 0]) {
        if let Some(xml) = fmt::ddda::open(data) {
            return Some((Layer::Ddda, xml));
        }
    }
    // EVAS v1 (Stellar Blade): only when the stored CRC-32 matches.
    if data.len() >= 16 && data.starts_with(b"EVAS\x01\x00\x00\x00GVAS") {
        let body = &data[8..data.len() - 4];
        let mut h = flate2::Crc::new();
        h.update(body);
        if h.sum().to_le_bytes() == data[data.len() - 4..] {
            return Some((Layer::Evas, body.to_vec()));
        }
    }
    if data.starts_with(b"SAV") {
        if let Some(found) = peel_pdx_sav(data) {
            return Some(found);
        }
    }
    if data.starts_with(b"DBPF") {
        if fmt::sims4::looks_package(data) {
            if let Some(flat) = fmt::sims4::flatten(data) {
                ctx.hint = Some(tx("The Sims 4 save: the file grows when you save. Close the game first.").into());
                return Some((Layer::Dbpf4 { original: Arc::new(data.to_vec()) }, flat));
            }
        }
        if fmt::sims3::looks_package(data) {
            if let Some(flat) = fmt::sims3::flatten(data) {
                ctx.hint = Some(tx("The Sims 3 save: households, funds, Sims, lifetime reward points and skills are shown; the game data is stored uncompressed when you save (the file grows). Close the game first.").into());
                return Some((Layer::Dbpf3 { original: Arc::new(data.to_vec()) }, flat));
            }
        }
        if let Some(flat) = fmt::sims2::flatten(data) {
            ctx.hint = Some(tx("The Sims 2 neighbourhood: families, funds and Sims are shown; changed parts are stored uncompressed when you save. Close the game first.").into());
            return Some((Layer::Dbpf { original: Arc::new(data.to_vec()) }, flat));
        }
    }
    if data.starts_with(b"PK\x03\x04") {
        // Jurassic World Evolution careers are zips the game reads by its own rules: opened whole.
        if fmt::jwe::looks(data) {
            return None;
        }
        if let Some(json) = fmt::owlcat::open(data) {
            ctx.hint = Some(tx("Owlcat save: its party, money and header are shown together; changed parts are written back with their checksums.").into());
            return Some((Layer::Owlcat { archive: Arc::new(data.to_vec()) }, json));
        }
        return renpy_unzip(data).or_else(|| generic_unzip(data, ctx));
    }
    if fmt::lspk::looks(data) {
        if let Some((file, lsf)) = fmt::larian::open(data) {
            ctx.hint = Some(if file.eq_ignore_ascii_case("meta.lsf") {
                tx("Baldur's Gate 3 save: the party summary is shown read-only.").into()
            } else {
                tx("Larian save package: its game data is unpacked here and packed again, with the package checksum, when you save.").into()
            });
            return Some((Layer::Larian { archive: Arc::new(data.to_vec()), file }, lsf));
        }
    }
    if data.starts_with(b"XLZF\n") {
        if let Some(xml) = fmt::wasteland3::open(data) {
            return Some((Layer::Wasteland3 { original: Arc::new(data.to_vec()) }, xml));
        }
    }
    if let Some(blocks) = fmt::numenera::open(data) {
        return Some((Layer::Numenera { original: Arc::new(data.to_vec()) }, blocks));
    }
    if data.starts_with(b"CIV7") {
        if let Some((info, un)) = fmt::civ7::open(data) {
            ctx.hint = Some(tx("Civilization VII save: unpacked for you and packed again on save. Each civilization's gold and influence are on the game screen; any other number can be found with Value search.").into());
            return Some((Layer::Civ7 { info }, un));
        }
    }
    if data.len() > 12 && &data[4..8] == b"GVAS" && u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize == data.len() - 4 {
        ctx.hint = Some(tx("Unreal save with a length in front: unpacked for you and packed again on save.").into());
        return Some((Layer::SizePrefixedGvas, data[4..].to_vec()));
    }
    if let Some(body) = fmt::uepack::astro_open(data) {
        ctx.hint = Some(tx("Astroneer save: unpacked for you and packed again on save.").into());
        return Some((Layer::Astroneer, body));
    }
    // These two use the same chunks but have readers of their own.
    // The Xbox app gives its files no extension.
    let known_ext = ["sav", "save", "aesave"].iter().any(|e| ctx.opts.ext.eq_ignore_ascii_case(e));
    if data.len() > 400 && (known_ext || data.starts_with(&fmt::uepack::SAT_TAG)) && !fmt::midnight_suns::looks(data) && !fmt::forgive_me_father::looks(data) {
        if let Some((info, body)) = fmt::uepack::sat_open(data).filter(|(_, body)| known_ext || fmt::avowed::looks(body)) {
            ctx.hint = if fmt::amid_evil::looks(&body) || fmt::avowed::looks(&body) {
                None
            } else if info.r2 {
                Some(tx("Remnant 2 save: unpacked for you; its CRC-32 is worked out again and it is packed again on save. Use Value search to find a number you know (for example your Scrap), then change it.").into())
            } else if fmt::satisfactory::header(&info.header).is_none_or(|h| h.map.is_empty()) {
                Some(tx("Unreal save: unpacked for you and packed again on save.").into())
            } else {
                Some(tx("Satisfactory save: unpacked for you and packed again on save. Use Value search to find a number you know, then change it.").into())
            };
            return Some((Layer::Satisfactory { info }, body));
        }
    }
    if data.first() == Some(&0x78) {
        let path = ctx.opts.path.clone().unwrap_or_default();
        if let Some((salt, ok, json)) = fmt::stoneshard::open(data, &path.to_string_lossy()) {
            ctx.hint = Some(if ok {
                tx("Stoneshard save: unpacked for you; its MD5 is worked out again and it is packed again on save.").into()
            } else {
                tx("Stoneshard save: unpacked for you. Its checksum depends on the folder names (characters_v1\\character_N\\<save folder>\\data.sav) and didn't match here, so open the file from its own folder before saving.").into()
            });
            return Some((Layer::Stoneshard { salt }, json));
        }
    }
    if let Some((json, scrambled)) = fmt::nms::open(data) {
        ctx.hint = Some(tx("No Man's Sky save: unpacked for you with its keys shown by name, and packed again on save. The mf_ file beside the save is made to agree with it. Close the game first.").into());
        return Some((Layer::Nms { scrambled }, json));
    }
    if let Some(json) = fmt::mcd::open(data) {
        ctx.hint = Some(tx("Minecraft Dungeons save: decrypted for you and encrypted again on save.").into());
        return Some((Layer::Mcd, json));
    }
    if let Some((wrapped, json)) = fmt::ffpr::open(data) {
        ctx.hint = Some(tx("Final Fantasy Pixel Remaster save: decrypted for you (the character data kept as text inside it is opened too) and encrypted again on save.").into());
        return Some((Layer::Ffpr { wrapped, bom: data.starts_with(b"\xEF\xBB\xBF") }, json));
    }
    if let Some((wrapped, json)) = fmt::tld::open(data) {
        ctx.hint = Some(tx("The Long Dark save: its compressed levels are opened for you and packed again on save.").into());
        return Some((Layer::Tld { wrapped }, json));
    }
    if data.starts_with(BOM) {
        return Some((Layer::Utf8Bom, data[BOM.len()..].to_vec()));
    }
    if let Some((json, key, tail)) = fmt::charxor::open(data) {
        return Some((Layer::CharXor { key, tail }, json));
    }
    if let Some((around, json)) = fmt::olden_era::open(data) {
        return Some((Layer::OldenEra { around }, json));
    }
    if let Some(json) = fmt::nine_kings::open(data) {
        return Some((Layer::NineKings, json));
    }
    if let Some(json) = fmt::content_warning::open(data) {
        return Some((Layer::ContentWarning, json));
    }
    if let Some((form, json)) = fmt::forms::open(data) {
        return Some((Layer::Form(form), json));
    }
    if let Some((json, _)) = fmt::lenjson::open(data) {
        return Some((Layer::LenJson, json));
    }
    if let Some(opened) = json_by_path_open(data) {
        return Some(opened);
    }
    if let Some((frame, text)) = fmt::framed::open(data) {
        return Some((Layer::Framed(frame), text));
    }
    if data.last() == Some(&0) {
        let end = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        let body = &data[..end];
        if matches!(body.first(), Some(b'{' | b'[')) && std::str::from_utf8(body).is_ok_and(|t| parse_json(t.trim()).is_some()) {
            return Some((Layer::NulPadded(data.len() - end), body.to_vec()));
        }
    }
    if fmt::sol::looks(data) {
        if let Some(json) = fmt::sol::open(data) {
            return Some((Layer::Sol { original: Arc::new(data.to_vec()) }, json));
        }
    }
    if let Some(at) = fmt::memcard::dsv_split(data) {
        return Some((Layer::Dsv { footer: Arc::new(data[at..].to_vec()) }, data[..at].to_vec()));
    }
    if data.len() > 500 && data.starts_with(b"ARDS000000000001") {
        return Some((Layer::Duc { header: Arc::new(data[..500].to_vec()) }, data[500..].to_vec()));
    }
    if let Some(json) = fmt::aot3::open(data) {
        ctx.hint = Some(tx("Attack on Titan 3 save: decrypted for you and encrypted again on save. Close the game first.").into());
        return Some((Layer::Aot3 { original: Arc::new(data.to_vec()) }, json));
    }
    if let Some(plain) = fmt::ttgames::open(data) {
        ctx.hint = Some(tx("LEGO Batman save: decrypted for you and encrypted again on save. Each SaveSlot file has a BackupCopy file next to it; the game checks the pair, so edit both.").into());
        return Some((Layer::LegoTt, plain));
    }
    if let Some((kind, plain)) = fmt::katana::open(data) {
        let inner = fmt::katana::content(kind, &plain);
        return Some((Layer::Katana { kind, plain: Arc::new(plain) }, inner));
    }
    if ctx.opts.ext == "dci" {
        if let Some((header, blocks)) = fmt::dreamcast::dci_open(data) {
            return Some((Layer::Dci { header: Arc::new(header) }, blocks));
        }
    }
    if matches!(ctx.opts.ext.as_str(), "vms" | "dci") {
        if let Some(off) = fmt::dreamcast::vms_header(data) {
            ctx.hint = Some(tx("Dreamcast VMU save: the file's CRC shows as zeros and is written again on save. Use the value search to find a number you know, and test the edit in the emulator.").into());
            return Some((Layer::Vms { off }, fmt::dreamcast::vms_open(data, off)));
        }
    }
    if let Some((kind, name, inner)) = fmt::saturn::open(data, &ctx.opts.ext) {
        ctx.hint = Some(match kind {
            fmt::saturn::Kind::Sro => crate::i18n::trf("{0}: the save's data is open without its header, and its CRC is worked out again on save. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&kind.label()]),
            fmt::saturn::Kind::Cms => crate::i18n::trf("{0}: the save's data is open without its header, with its block headers left out. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&kind.label()]),
            _ => crate::i18n::trf("{0}: the save's data is open without its header. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&kind.label()]),
        });
        return Some((Layer::Saturn { kind, original: Arc::new(data.to_vec()), name }, inner));
    }
    if let Some((kind, saves)) = fmt::saturn::image(data) {
        if saves.is_empty() {
            ctx.hint = Some(crate::i18n::trf("This {0} holds no saves.", &[&kind.label()]));
            return None;
        }
        let s = ctx.opts.zip_entry.as_ref().and_then(|n| saves.iter().find(|s| &s.name == n)).unwrap_or(&saves[0]).clone();
        ctx.zip_entries = saves.iter().map(|s| s.name.clone()).collect();
        ctx.hint = Some(crate::i18n::trf("{0}: one save is open; Tools › Open another file in this archive lists the others. Its bytes are written back where they came from, so the save keeps its size. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&kind.label()]));
        let inner = fmt::saturn::read(data, &s);
        return Some((Layer::SaturnImage { kind, image: Arc::new(data.to_vec()), save: s }, inner));
    }
    if let Some((kind, inner)) = fmt::cartsave::open(data) {
        ctx.hint = Some(crate::i18n::trf("{0}: the save's own file is open. It is packed back the same way on save; each game checks its own data its own way, so test the edit in the emulator.", &[&kind.label()]));
        let inner = fmt::cartsave::sizes(kind, &inner).into_iter().find(|s| has_screen(s)).unwrap_or(inner);
        return Some((Layer::Cart { kind, original: Arc::new(data.to_vec()) }, inner));
    }
    let games = fmt::mpk::games(data);
    if !games.is_empty() {
        let named = ctx.opts.zip_entry.as_ref().and_then(|n| games.iter().find(|g| &g.name == n));
        let g = named.or_else(|| first_known(&games, |g| fmt::mpk::game(data, g).unwrap_or_default())).unwrap_or(&games[0]).clone();
        ctx.zip_entries = games.iter().map(|g| g.name.clone()).collect();
        ctx.hint = Some(crate::i18n::trf("{0}: one save is open; Tools › Open another file in this archive lists the others. Its bytes are written back where they came from, so the save keeps its size. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&"Nintendo 64 Controller Pak"]));
        let inner = fmt::mpk::game(data, &g)?;
        return Some((Layer::Pak { image: Arc::new(data.to_vec()), game: g }, inner));
    }
    if let Some((kind, files)) = fmt::pssave::open(data, &ctx.opts.ext) {
        let pick = |f: &&fmt::pssave::Entry| {
            let n = f.name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
            n != "icon.sys" && !n.ends_with(".ico") && !n.ends_with(".icn")
        };
        // The biggest file that isn't the icon or its description is usually the game's data,
        // unless a smaller one is what the game's screen reads.
        let mut order: Vec<_> = files.iter().filter(pick).collect();
        order.sort_by_key(|f| std::cmp::Reverse(f.data.len()));
        let f = ctx.opts.zip_entry.as_ref().and_then(|n| files.iter().find(|f| &f.name == n)).or_else(|| first_known(&order, |f| f.data.clone()).copied()).unwrap_or(&files[0]).clone();
        if files.len() > 1 {
            ctx.zip_entries = files.iter().map(|f| f.name.clone()).collect();
        }
        let mut hint = crate::i18n::trf("{0}: the save's own file is open. It is packed back the same way on save; each game checks its own data its own way, so test the edit in the emulator.", &[&kind.label()]);
        if files.len() > 1 {
            hint = format!("{hint} {}", crate::i18n::tr("Tools › Open another file in this archive lists the rest."));
        }
        if matches!(kind, fmt::pssave::Kind::Psv1 | fmt::pssave::Kind::Psv2) {
            hint = format!("{hint} {}", crate::i18n::tr("It is signed again for the PS3 when you save."));
        }
        ctx.hint = Some(hint);
        return Some((Layer::PsSave { kind, original: Arc::new(data.to_vec()), name: f.name }, f.data));
    }
    if let Some(card) = fmt::memcard::Ps2Card::open(data) {
        let files = card.files(data).unwrap_or_default();
        if files.is_empty() {
            ctx.hint = Some(tx("This PlayStation 2 memory card holds no saves the editor can read.").into());
            return None;
        }
        // Default to the first file with a screen, else the first that isn't the folder's icon or
        // its description.
        let pick = |f: &&fmt::memcard::Ps2File| {
            let n = f.name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
            n != "icon.sys" && !n.ends_with(".ico") && !n.ends_with(".icn")
        };
        let f = ctx.opts.zip_entry.as_ref().and_then(|n| files.iter().find(|f| &f.name == n)).or_else(|| {
            let order: Vec<_> = files.iter().filter(pick).collect();
            first_known(&order, |f| card.read_file(data, f).unwrap_or_default()).copied()
        }).unwrap_or(&files[0]).clone();
        ctx.zip_entries = files.iter().map(|f| f.name.clone()).collect();
        ctx.hint = Some(tx("PlayStation 2 memory card: Tools › Open another file in this archive lists every file in every save folder. The card's ECC is written again on save; each game checks its own data its own way, so test the edit in the emulator.").into());
        let bytes = card.read_file(data, &f)?;
        return Some((Layer::Ps2Card { image: Arc::new(data.to_vec()), file: f }, bytes));
    }
    if let Some(offset) = fmt::memcard::ps1_offset(data) {
        let saves = fmt::memcard::ps1_saves(&data[offset..]);
        if saves.is_empty() {
            ctx.hint = Some(tx("This PlayStation memory card is empty.").into());
            return None;
        }
        let named = ctx.opts.zip_entry.as_ref().and_then(|n| saves.iter().find(|s| &s.name == n));
        let s = named.or_else(|| first_known(&saves, |s| fmt::memcard::ps1_read(&data[offset..], s))).unwrap_or(&saves[0]).clone();
        ctx.zip_entries = saves.iter().map(|s| s.name.clone()).collect();
        ctx.hint = Some(crate::i18n::trf("{0}: one save is open; Tools › Open another file in this archive lists the others. Its bytes are written back where they came from, so the save keeps its size. Each game checks its own data its own way, so use the value search and test the edit in the emulator.", &[&"PlayStation memory card"]));
        let save = fmt::memcard::ps1_read(&data[offset..], &s);
        return Some((Layer::Ps1Card { image: Arc::new(data.to_vec()), offset, blocks: s.blocks }, save));
    }
    if data.len() > 33 && (data.len() - 17) % 16 == 0 && data[data.len() - 17] == 0x08 {
        let path = ctx.opts.path.clone().unwrap_or_default();
        let mut extra: Vec<String> = ctx.opts.password.as_deref().map(|p| p.trim().to_string()).into_iter().collect();
        extra.extend(fmt::mandarin::accounts_for(&path).into_iter().map(|n| if n <= u32::MAX as u64 { n + 76_561_197_960_265_728 } else { n }.to_string()));
        if let Some((account, plain)) = fmt::kh3::open(data, &fmt::kh3::candidates(&path.to_string_lossy(), &extra)) {
            ctx.hint = Some(tx("Kingdom Hearts III save: decrypted for you; its CRC and MD5 are worked out again and it is encrypted again on save.").into());
            return Some((Layer::Kh3 { account }, plain));
        }
        if path.to_string_lossy().to_ascii_lowercase().contains("kingdom hearts iii") {
            ctx.hint = Some(tx("This looks like an encrypted Kingdom Hearts III save, but the Steam account that opens it wasn't found. Open it from its own folder (…\\KINGDOM HEARTS III\\Steam\\<Steam id>\\SaveGames), or type the 17-digit Steam id into Tools \u{203A} Decrypt with password.").into());
        }
    }
    if fmt::fantasian::looks(data) {
        if let Some(recs) = fmt::fantasian::records(data) {
            let pick = ctx.opts.zip_entry.as_ref().and_then(|n| recs.iter().find(|r| &r.name == n)).or_else(|| recs.iter().find(|r| r.span.1 > r.span.0)).or(recs.first());
            if let Some((record, shown)) = pick.cloned().and_then(|r| fmt::fantasian::open(data, r)) {
                ctx.zip_entries = recs.iter().map(|r| r.name.clone()).collect();
                ctx.hint = Some(tx("FANTASIAN Neo Dimension save: one save slot is open, decrypted (Tools \u{203A} Open another file in this archive lists the others). It is encrypted again on save and the other slots are left as they were.").into());
                return Some((Layer::Fantasian { original: Arc::new(data.to_vec()), record }, shown));
            }
        }
    }
    if fmt::deadcells::looks(data) {
        if let Some((header, chunks)) = fmt::deadcells::open(data) {
            ctx.hint = Some(tx("A run in progress is kept as it is, so change things between runs.").into());
            return Some((Layer::DeadCells { header: Arc::new(header) }, chunks));
        }
    }
    if fmt::haxe::looks(data) {
        if let Some(json) = fmt::haxe::open(data) {
            return Some((Layer::Haxe { original: Arc::new(data.to_vec()) }, json));
        }
    }
    if data.starts_with(b"Windows Registry Editor") {
        if let Some((meta, json)) = std::str::from_utf8(data).ok().and_then(fmt::regfile::open) {
            return Some((Layer::RegFile(Arc::new(meta)), json));
        }
    }
    // (A game with a reader of its own keeps the JSON it holds in text as text.)
    if std::str::from_utf8(data).is_ok_and(fmt::is_json_game) {
        return None;
    }
    if let Some(o) = fmt::nested::open(data) {
        return Some((Layer::NestedJson { paths: o.paths, original: Arc::new(data.to_vec()) }, o.bytes));
    }
    if let Some(r) = peel_arpg(data, ctx) {
        return r;
    }
    if let Some((header, state)) = fmt::luabins::open(data) {
        return Some((Layer::Supergiant { header: Arc::new(header) }, state));
    }
    if let Some(r) = peel_bnd4(data, ctx) {
        return Some(r);
    }
    if fmt::lime::looks(data) {
        return peel_lime(data, ctx);
    }
    if fmt::ree::plain_dsss_sealed(data) {
        return Some((Layer::DsssPlain, data[..data.len() - 4].to_vec()));
    }
    if fmt::autostrong::looks(data) {
        let Some(game) = fmt::autostrong::find_game(data) else {
            ctx.hint = Some(tx("This is an encrypted Capcom (RE Engine) save of a game the editor doesn't have the key for.").into());
            return None;
        };
        let plain = fmt::autostrong::decrypt(data, game)?;
        return Some((Layer::Autostrong { game }, plain));
    }
    if let Some(name) = ctx.opts.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).filter(|n| fmt::doometernal::maybe(data, n)) {
        if let Some((steam, nonce, plain)) = fmt::doometernal::find(data, &name, &ree_accounts(ctx)) {
            ctx.hint = Some(tx("DOOM Eternal save: decrypted with your Steam account and encrypted again on save. game.details carries a checksum the editor doesn't work out, so change values in profile.bin. Close the game first and turn Steam Cloud off for it.").into());
            return Some((Layer::DoomEternal { steam, nonce, name }, plain));
        }
        // (the decrypted data passes through here again under the same name; keep the first hint)
        ctx.hint.get_or_insert_with(|| crate::i18n::tx("This looks like a DOOM Eternal save, but no Steam account on this computer opens it. Keep the file's own name and open it from its folder (Steam\\userdata\\<account>\\782330\\remote), or enter your Steam ID (17 digits) in Tools \u{203A} Decrypt with password.").into());
    }
    if fmt::sow::maybe(data) {
        let users = fmt::sow::users(ctx.opts.path.as_deref(), ctx.opts.password.as_deref());
        if let Some((user, plain)) = fmt::sow::find(data, &users) {
            ctx.hint = Some(tx("Shadow of War save: decrypted with the user id in its file name and encrypted again on save, with its checksum written again. Close the game first and turn Steam Cloud off for it.").into());
            return Some((Layer::Sow { user }, plain));
        }
        ctx.hint = Some(tx("This looks like a Shadow of War save, but no user id opens it. Keep the file's own name (<8 hex digits>_ShadowOfWar.sav) or enter its user id in Tools \u{203A} Decrypt with password (0 opens a GOG save).").into());
    }
    if ctx.opts.ext.eq_ignore_ascii_case("log") {
        if let Some((log, player)) = fmt::bedrock_db::open_log(data, ctx.opts.path.as_deref()) {
            ctx.hint = Some(tx("The player of this Minecraft Bedrock world. Close the world in the game before you save. After you have played, open the newest .log file instead: the game starts a new one.").into());
            return Some((Layer::BedrockLog(log), player));
        }
    }
    match fmt::acnh::open(data, ctx.opts.path.as_deref()) {
        Some(fmt::acnh::Found::Open { header, plain }) => {
            ctx.hint = Some(tx("Animal Crossing: New Horizons save: decrypted with the header file beside it and encrypted again on save. Keep the two files together.").into());
            return Some((Layer::Acnh { header }, plain));
        }
        Some(fmt::acnh::Found::NoHeader) => {
            ctx.hint = Some(tx("This looks like an Animal Crossing: New Horizons save, but the header file that opens it is missing or belongs to another save. Open main.dat with mainHeader.dat beside it, or personal.dat with personalHeader.dat beside it.").into());
        }
        Some(fmt::acnh::Found::Newer) => {
            ctx.hint = Some(tx("This Animal Crossing: New Horizons save is from a newer version of the game than the editor knows, so it isn't opened.").into());
        }
        None => {}
    }
    if data.len() == fmt::sw5::SIZE {
        let mut ids: Vec<u32> = vec![];
        if let Some(dir) = ctx.opts.path.as_ref().and_then(|p| p.parent()) {
            // steam_autocloud.vdf beside the save names the owner: "accountid" "<number>".
            if let Ok(text) = std::fs::read_to_string(dir.join("steam_autocloud.vdf")) {
                if let Some(n) = text.split('"').skip_while(|t| !t.eq_ignore_ascii_case("accountid")).nth(2).and_then(|t| t.trim().parse::<u32>().ok()) {
                    ids.push(n);
                }
            }
        }
        for a in ree_accounts(ctx) {
            let low = if a > 76_561_197_960_265_728 { a - 76_561_197_960_265_728 } else { a };
            if let Ok(n) = u32::try_from(low) {
                if !ids.contains(&n) {
                    ids.push(n);
                }
            }
        }
        if let Some((account, plain)) = fmt::sw5::find(data, &ids) {
            ctx.hint = Some(tx("Samurai Warriors 5 save: decrypted with your Steam account number and encrypted again on save.").into());
            return Some((Layer::Sw5 { account, seed: fmt::sw5::seed(data) }, plain));
        }
        ctx.hint = Some(tx("This looks like a Samurai Warriors 5 save, but none of the Steam accounts on this computer opens it. Open it from its own folder (keep steam_autocloud.vdf beside it) or enter your Steam ID in Tools \u{203A} Decrypt with password.").into());
    }
    if ctx.opts.ext == "sav" && data.len() >= 32 && data.len() % 16 == 0 {
        let mut ids: Vec<Vec<u8>> = ctx.opts.password.as_deref().and_then(fmt::bl4::typed_id).into_iter().collect();
        if let Some(p) = ctx.opts.password.as_deref().filter(|p| p.trim().parse::<u64>().is_err()) {
            ids.extend(fmt::bl4::typed_id(&p.to_ascii_lowercase()));
        }
        ids.extend(fmt::bl4::ids_in_path(&ctx.opts.path.clone().unwrap_or_default()));
        ids.extend(ree_accounts(ctx).into_iter().flat_map(|a| [a, 76_561_197_960_265_728 + a]).map(fmt::bl4::steam_id));
        if let Some((user, plain)) = fmt::bl4::find(data, &ids) {
            return Some((Layer::Bl4 { user }, plain));
        }
        if ctx.opts.path.as_ref().is_some_and(|p| p.to_string_lossy().contains("Borderlands 4")) {
            ctx.hint = Some(tx("This looks like a Borderlands 4 save, but no account found from its folder opens it. Open it from its own folder (SaveGames\\<Steam id or Epic account id>) or enter your Steam ID or Epic account ID (32 characters) in Tools \u{203A} Decrypt with password.").into());
        }
    }
    if fmt::citrus::looks(data) {
        let Some((curve, steam)) = fmt::citrus::find_key(data, &ree_accounts(ctx)) else {
            ctx.hint = Some(tx("This is an encrypted Monster Hunter Rise save, but none of the Steam accounts on this computer opens it. Open it from its own folder (Steam\\userdata\\<account>\\1446780\\remote\\win64_save) so the account can be found, or enter your Steam ID (17 digits) in Tools \u{203A} Decrypt with password.").into());
            return None;
        };
        let plain = fmt::citrus::decrypt(data, curve, steam)?;
        return Some((Layer::Citrus { original: Arc::new(data.to_vec()), curve, steam }, plain));
    }
    if fmt::mandarin::looks(data) {
        return peel_mandarin(data, ctx);
    }
    if data.starts_with(b"CIV5") {
        return peel_civ5(data, ctx);
    }
    if let Some(r) = peel_cdpr(data, ctx) {
        return Some(r);
    }
    if data.starts_with(&[0xDE, 0xC0, 0xDE, 0x00]) && data.len() > 20 {
        let u = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        if u(12) as usize == data.len() - 16 {
            if let Ok((v, rest)) = inflate_with_rest(&data[16..]) {
                if rest.is_empty() && v.len() == u(8) as usize {
                    return Some((Layer::Es2Wrap { version: u(4) }, v));
                }
            }
        }
    }
    if data.starts_with(b"RGMH") {
        let len = data.get(8..12).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)?;
        if data.get(len..len + 4) == Some(&b"PK\x03\x04"[..]) {
            return Some((Layer::Me1Header { header: Arc::new(data[..len].to_vec()) }, data[len..].to_vec()));
        }
    }
    if let Some(r) = peel_xcom(data, ctx) {
        return Some(r);
    }
    if let Some(inner) = fmt::borderlands::unpack(data) {
        return Some((Layer::Borderlands { original: Arc::new(data.to_vec()), plain: Arc::new(inner.clone()) }, inner));
    }
    if data.len() >= 64 && data.iter().all(|&b| b == 0) {
        ctx.hint = Some(tx("This file is all zero bytes: there's nothing in it to edit. If the game crashed while saving, its backup (a .bak file next to it) may still be good.").into());
        return None;
    }
    if let Some(r) = peel_me1le(data, ctx) {
        return Some(r);
    }
    if matches!(ctx.opts.ext.as_str(), "mca" | "mcr" | "mcc") && ctx.zip_entries.is_empty() {
        if let Some(r) = peel_region(data, ctx) {
            return Some(r);
        }
    }
    if let Some(r) = peel_utf16(data) {
        return Some(r);
    }
    if let Some((key, v)) = fmt::mgsv::decrypt(data) {
        return Some((Layer::Mgsv { key }, v));
    }
    if fmt::sii::looks_encrypted(data) {
        if let Ok(v) = fmt::sii::decrypt(data) {
            if v.starts_with(b"SiiN") {
                return Some((Layer::Scsc, v));
            }
            if fmt::bsii::looks(&v) {
                let text = fmt::bsii::to_text(&v).map(String::into_bytes);
                return Some((Layer::Scsc, text.unwrap_or(v)));
            }
        }
    }
    if let Some(v) = fmt::bloons::open(data) {
        return Some((Layer::Bloons, v));
    }
    if data.starts_with(&[0x1F, 0x8B]) {
        if let Ok(v) = gunzip(data) {
            return Some((Layer::Gzip, v));
        }
        if let Some(v) = gunzip_padded(data) {
            return Some((Layer::PaddedGzip(data.len()), v));
        }
        if let Some(v) = fmt::heroes3::gunzip_lax(data) {
            return Some((Layer::Gzip, v));
        }
    }
    if looks_zlib(data) {
        if let Ok((v, rest)) = inflate_with_rest(data) {
            if rest.is_empty() {
                return Some((Layer::Zlib, v));
            }
            // Ren'Py persistent: signature lines follow the compressed data.
            if std::str::from_utf8(rest)
                .is_ok_and(|t| t.lines().all(|l| l.trim().is_empty() || l.starts_with("signature ")))
            {
                return Some((Layer::RenpyPersistent { signed: true }, v));
            }
        }
    }
    if data.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        if let Ok(v) = zstd::decode_all(data) {
            return Some((Layer::Zstd, v));
        }
    }
    if let Some((wrap, v)) = fmt::kirikiri::unwrap(data) {
        return Some((Layer::KiriKiri { wrap, original: Arc::new(data.to_vec()) }, v));
    }
    if let Some((info, v)) = fmt::godot_pack::unpack(data) {
        return Some((Layer::GodotPack { info, original: Arc::new(data.to_vec()) }, v));
    }
    if data.starts_with(b"\xff\x06\x00\x00sNaPpY") {
        let mut v = Vec::new();
        if snap::read::FrameDecoder::new(data).read_to_end(&mut v).is_ok() {
            return Some((Layer::Snappy, v));
        }
    }
    if data.starts_with(&[0x04, 0x22, 0x4D, 0x18]) {
        let mut v = Vec::new();
        if lz4_flex::frame::FrameDecoder::new(data).read_to_end(&mut v).is_ok() {
            return Some((Layer::Lz4, v));
        }
    }
    if data.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
        let mut v = Vec::new();
        if lzma_rs::xz_decompress(&mut &data[..], &mut v).is_ok() {
            return Some((Layer::Xz, v));
        }
    }
    if data.len() > 10 && data.starts_with(b"BZh") && (b'1'..=b'9').contains(&data[3]) {
        let mut v = Vec::new();
        if bzip2::read::BzDecoder::new(data).read_to_end(&mut v).is_ok() {
            return Some((Layer::Bzip2, v));
        }
    }
    if data.len() > 12 && &data[8..11] == b"PlZ" && matches!(data[11], 0x31 | 0x32) {
        let double = data[11] == 0x32;
        // The header gives both sizes: the output is made that big at once, not grown by
        // doubling (a world unpacks to hundreds of megabytes).
        let (unpacked, packed) = (u32::from_le_bytes(data[0..4].try_into().unwrap()) as usize, u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize);
        let once = inflate_sized(&data[12..], if double { packed } else { unpacked }).ok();
        let plain = if double { once.and_then(|i| inflate_sized(&i, unpacked).ok()) } else { once };
        if let Some(p) = plain.filter(|p| p.len() == u32::from_le_bytes(data[0..4].try_into().unwrap()) as usize) {
            return Some((Layer::Palworld { double }, p));
        }
    }
    if data.len() > 64 {
        if let Some((chunks, p)) = fmt::bioshock::unpack(data) {
            return Some((Layer::Bioshock { chunks: Arc::new(chunks) }, p));
        }
        if let Some((l, p)) = fmt::ue3pkg::unpack(data) {
            return Some((Layer::Ue3Pkg(Arc::new(l)), p));
        }
    }
    if data.len() > 16 && data[..4] == data[4..8] && u32::from_le_bytes(data[..4].try_into().unwrap()) < 64 {
        let mut h = flate2::Crc::new();
        h.update(&data[12..]);
        if h.sum().to_le_bytes() == data[8..12] {
            return Some((Layer::RemedyCrc { head: data[..8].try_into().unwrap() }, data[12..].to_vec()));
        }
    }
    if let Some((w, p)) = fmt::lost_crown::unpack(data) {
        return Some((Layer::LostCrown(w), p));
    }
    if let Some((w, p)) = fmt::rgg::decrypt(data) {
        return Some((Layer::Rgg(w), p));
    }
    // The level the player is in has a reader of its own; anything else is unpacked in place.
    if fmt::rgmh::looks(data) && !fmt::bioshock_player::opens(data) {
        if let Some((blocks, p)) = fmt::rgmh::unpack(data) {
            return Some((Layer::Rgmh { original: Arc::new(data.to_vec()), blocks: Arc::new(blocks) }, p));
        }
    }
    if data.starts_with(b"COPECK") {
        if let Some(r) = peel_copeck(data, ctx) {
            return Some(r);
        }
    }
    if data.starts_with(b"artm") {
        if let Some((head, p)) = fmt::metro::unpack_player(data) {
            return Some((Layer::MetroPlayer { head: Arc::new(head) }, p));
        }
    }
    if data.starts_with(b"DEZP") {
        if let Some((layout, p)) = fmt::metro::unpack_dezp(data) {
            return Some((Layer::MetroDezp { layout: Arc::new(layout) }, p));
        }
    }
    if data.starts_with(b"SAFH") {
        if let Some((turn, p)) = fmt::ff12::unpack(data) {
            return Some((Layer::Ff12 { turn }, p));
        }
    }
    if data.starts_with(b"SVHD") {
        if let Some((head, p)) = fmt::ffr::unpack(data) {
            return Some((Layer::Ffr { head: Arc::new(head) }, p));
        }
    }
    if data.len() == 300_600 {
        if let Some((head, p)) = fmt::ff13::unpack(data) {
            return Some((Layer::Ff13 { head: Arc::new(head) }, p));
        }
    }
    if data.starts_with(b"DATA") {
        if let Some((head, p)) = fmt::p5r::unpack(data) {
            return Some((Layer::P5r { head: Arc::new(head) }, p));
        }
    }
    if let Some(p) = fmt::p5r_console::unpack(data) {
        return Some((Layer::P5rConsole(Arc::new(data.to_vec())), p));
    }
    if fmt::ds2::looks(data) {
        if let Some((w, p)) = fmt::ds2::unpack(data) {
            return Some((Layer::Ds2(Arc::new(w)), p));
        }
    }
    if fmt::ds1::looks(data) {
        if let Some((w, p)) = fmt::ds1::unpack(data) {
            return Some((Layer::Ds1(Arc::new(w)), p));
        }
        if fmt::ds1::needs_oodle(data) {
            ctx.hint = Some(crate::i18n::tr_any(crate::oodle::MISSING).into());
            return None;
        }
    }
    if data.len() > 117 && data[data.len() - 1] == 2 {
        if let Some((p, foot)) = fmt::ffxv::decrypt(data) {
            return Some((Layer::Ffxv { foot: Arc::new(foot) }, p));
        }
        if let Some((p, foot)) = fmt::forspoken::decrypt(data) {
            return Some((Layer::Forspoken { foot: Arc::new(foot) }, p));
        }
    }
    if let Some((w, p)) = fmt::chronicon::unpack(data) {
        return Some((Layer::Chronicon(Arc::new(w)), p));
    }
    if let Some((w, p)) = fmt::torchlight::unpack(data) {
        return Some((Layer::Torchlight(Arc::new(w)), p));
    }
    if let Some((w, p)) = fmt::koei::unpack(data) {
        return Some((Layer::Koei(w), p));
    }
    if let Some((h, p)) = fmt::dq11::unpack(data) {
        return Some((Layer::Dq11 { header: Arc::new(h) }, p));
    }
    if let Some((h, p)) = fmt::dqb2::unpack(data) {
        return Some((Layer::Dqb2 { header: Arc::new(h) }, p));
    }
    if let Some((tail, p)) = (data.len() <= 8 << 20).then(|| fmt::saofb::unpack(data)).flatten() {
        return Some((Layer::Saofb { tail: Arc::new(tail) }, p));
    }
    if let Some(p) = fmt::ao::unzstd(data) {
        return Some((Layer::Ao { kai: None }, p));
    }
    if let Some((p, orig)) = fmt::ao::uncle(data) {
        return Some((Layer::Ao { kai: Some(Arc::new(orig)) }, p));
    }
    if data.len() == fmt::ff9::FILE_LEN {
        if let Some(p) = fmt::ff9::decrypt(data) {
            return Some((Layer::Ff9, p));
        }
    }
    if let Some(r) = peel_hogwarts(data, ctx) {
        return Some(r);
    }
    if fmt::rdr::looks_1(data) {
        if let Some(p) = fmt::rdr::unpack_1(data) {
            ctx.hint = Some(tx("Red Dead Redemption save: decrypted, and encrypted again with its CRC-32 when you save.").into());
            return Some((Layer::Rdr1, p));
        }
    }
    if fmt::gta5::looks_packed(data) {
        if let Some(p) = fmt::gta5::unpack(data) {
            ctx.hint = Some(tx("Grand Theft Auto V save: decrypted, and its checksum written again and encrypted when you save.").into());
            return Some((Layer::Gta5, p));
        }
    }
    if fmt::rdr::looks_2(data) {
        if let Some(p) = fmt::rdr::unpack_2(data) {
            ctx.hint = Some(tx("Red Dead Redemption 2 save: decrypted, and its checksums written again and encrypted when you save.").into());
            return Some((Layer::Rdr2, p));
        }
    }
    if fmt::pbz::looks(data) {
        match fmt::pbz::unpack(data) {
            Ok((l, p)) => return Some((Layer::Pbz(Arc::new(l)), p)),
            Err(e) => {
                ctx.hint = Some(if e.contains("compression library") { format!("{e}. {}", crate::i18n::tr_any(crate::oodle::MISSING)) } else { e });
                return None;
            }
        }
    }
    if fmt::deathloop::looks(data) {
        match fmt::deathloop::unpack(data) {
            Ok((l, p)) => {
                return Some((Layer::Deathloop(Arc::new(l)), p));
            }
            Err(e) => {
                ctx.hint = Some(if e.contains("compression library") { format!("{e}. {}", crate::i18n::tr_any(crate::oodle::MISSING)) } else { e });
                return None;
            }
        }
    }
    if fmt::atomic_heart::looks(data) {
        match fmt::atomic_heart::unpack(data) {
            Ok((l, p)) => {
                return Some((Layer::AtomicHeart(Arc::new(l)), p));
            }
            Err(e) => {
                ctx.hint = Some(if e.contains("compression library") { format!("{e}. {}", crate::i18n::tr_any(crate::oodle::MISSING)) } else { e });
                return None;
            }
        }
    }
    if data.starts_with(b"GSWU") {
        match fmt::sn2::unpack(data) {
            Ok((l, p)) => {
                return Some((Layer::Sn2(Arc::new(l)), p));
            }
            Err(e) => {
                ctx.hint = Some(e);
                return None;
            }
        }
    }
    if data.len() > 12 && &data[8..11] == b"PlM" {
        let raw = u32::from_le_bytes(data[0..4].try_into().unwrap()) as usize;
        let packed = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        if packed + 12 == data.len() {
            if let Some(p) = crate::oodle::decompress(&data[12..], raw) {
                return Some((Layer::PalworldOodle, p));
            }
        }
        ctx.hint = Some(crate::i18n::tr_any(crate::oodle::MISSING).into());
        return None;
    }
    if std::str::from_utf8(data).is_err() {
        if let Ok(v) = inflate_raw(data) {
            if ctx.opts.ext == "jkr" || fmt::ninesols::looks(&v) || (v.len() > 32 && is_recognisable(&v) && !looks_zlib(&v)) {
                return Some((Layer::Deflate, v));
            }
        }
    }
    if let Some(r) = peel_bundle(data, ctx) {
        return Some(r);
    }
    if let Some((info, plain)) = fmt::crypto::godot_decrypt(data, ctx.opts.password.as_deref()) {
        return Some((Layer::GodotEnc(info), plain));
    }
    if data.starts_with(b"GDEC") {
        ctx.hint = Some(tx("This is an encrypted Godot save. Use Tools \u{203A} Decrypt with password if you know the game's password.").into());
        return None;
    }
    if let Some(plain) = fmt::crypto::terraria_decrypt(data) {
        return Some((Layer::Terraria, plain));
    }
    if let Some(plain) = fmt::crypto::hollow_knight_decrypt(data) {
        return Some((Layer::HollowKnight, plain));
    }
    if let Some((kind, version, plain)) = fmt::antimatter::open(data) {
        return Some((Layer::Antimatter { kind, version }, plain));
    }
    if let Some(plain) = fmt::p3r::steam_decrypt(data) {
        return Some((Layer::P3rSteam, plain));
    }
    if let Some(name) = ctx.opts.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()) {
        if let Some((seed, plain)) = fmt::wwz::open(data, &name) {
            return Some((Layer::Wwz { seed }, plain));
        }
    }
    if let Some(json) = fmt::deadisland::open(data) {
        return Some((Layer::DeadIsland { original: Arc::new(data.to_vec()) }, json));
    }
    if let Some((plain, json)) = fmt::madmax::open(data) {
        return Some((Layer::MadMax { plain: Arc::new(plain) }, json));
    }
    if let Some(json) = fmt::hotlinemiami::open(data) {
        return Some((Layer::HotlineMiami { original: Arc::new(data.to_vec()) }, json));
    }
    if let Some((wrap, plain, json)) = fmt::cookieclicker::open(data) {
        return Some((Layer::CookieClicker { wrap, plain: Arc::new(plain) }, json));
    }
    if let Some(plain) = fmt::shifted::open(data) {
        return Some((Layer::Shifted, plain));
    }
    if let Some(plain) = fmt::looseson::open(data, || json.is_json()) {
        return Some((Layer::LooseJson, plain));
    }
    if let Some(text) = fmt::dontstarve::open(data) {
        return Some((Layer::DontStarve, text));
    }
    if let Some(text) = fmt::geometrydash::open(data) {
        return Some((Layer::GeometryDash { original: Arc::new(data.to_vec()) }, text));
    }
    if let Some(json) = fmt::crosscode::open(data) {
        return Some((Layer::CrossCode { original: Arc::new(data.to_vec()) }, json));
    }
    if let Some((head, json)) = fmt::hld::open(data) {
        return Some((Layer::HyperLightDrifter { head: Arc::new(head), json: Arc::new(json.clone()) }, json));
    }
    if let Some((plain, json)) = fmt::payday2::open(data) {
        return Some((Layer::Payday2 { plain: Arc::new(plain) }, json));
    }
    if let Some((plain, tail)) = fmt::bloodstained::open(data) {
        return Some((Layer::Bloodstained { tail: Arc::new(tail) }, plain));
    }
    if let Some((json, layout)) = fmt::splitfiction::open(data) {
        return Some((Layer::SplitFiction(Arc::new(layout)), json));
    }
    if let Some(plain) = fmt::nonfinite::open(data) {
        return Some((Layer::NonFinite, plain));
    }
    if let Some(plain) = fmt::potion::open(data) {
        return Some((Layer::PotionCraft, plain));
    }
    if let Some(plain) = fmt::wreckfest::open(data) {
        return Some((Layer::Wreckfest, plain));
    }
    if let Some(plain) = fmt::crypto::fallout_shelter_decrypt(data) {
        return Some((Layer::FalloutShelter, plain));
    }
    if let Some(plain) = fmt::crypto::axiom_verge_decrypt(data) {
        return Some((Layer::AxiomVerge, plain));
    }
    if let Some((head, plain)) = fmt::twom::open(data) {
        return Some((Layer::ThisWarOfMine(head), plain));
    }
    if let Some((password, iv, plain)) = fmt::crypto::es3_decrypt_any(data, ctx.opts.password.as_deref(), es3_plain) {
        return Some((Layer::Es3 { password, iv }, plain));
    }
    if let Some((w, plain)) = fmt::keyed::open(data) {
        ctx.hint = Some(crate::i18n::trf("{0} save: decrypted for you and encrypted again on save.", &[&w.game()]));
        return Some((Layer::Keyed(w), plain));
    }
    if let Some((k, plain)) = peel_known_xor(data, json) {
        return Some((Layer::XorKey(k), plain));
    }
    if fmt::khpng::looks(data) {
        match fmt::khpng::unpack(data, ctx.opts.zip_entry.as_deref()) {
            Ok((entry, names, plain)) => {
                let name = names[entry].clone();
                if names.len() > 1 {
                    ctx.zip_entries = names;
                }
                ctx.hint = Some(if fmt::khbbs::looks(&plain) {
                    tx("Kingdom Hearts HD 1.5+2.5 ReMIX (PC): one save slot of the file. Close the game first; pick another slot from the archive's list.").into()
                } else {
                    tx("Kingdom Hearts HD 1.5+2.5 ReMIX (PC): one save slot of the file, the same save as the PlayStation 2 Final Mix. Close the game first; pick another slot from the archive's list.").into()
                });
                return Some((Layer::KhPng { png: Arc::new(data.to_vec()), entry, name }, plain));
            }
            Err(e) => {
                ctx.hint = Some(e);
                return None;
            }
        }
    }
    if fmt::ff16::looks(data) {
        match fmt::ff16::unpack(data, ctx.opts.zip_entry.as_deref()) {
            Ok((entry, names, plain)) => {
                let name = names[entry].clone();
                if names.len() > 1 {
                    ctx.zip_entries = names;
                }
                return Some((Layer::Ff16 { png: Arc::new(data.to_vec()), entry, name }, plain));
            }
            Err(e) => {
                ctx.hint = Some(e);
                return None;
            }
        }
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        if let Some((chunk, body)) = png_find(data, &[*b"gbAs"]) {
            if let Ok(v) = inflate(&body) {
                return Some((Layer::PngChunk { png: Arc::new(data.to_vec()), chunk }, v));
            }
        }
    }
    if let Some((k, plain)) = peel_xor(data, json) {
        return Some((Layer::Xor(k), plain));
    }

    let text = std::str::from_utf8(data).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() || json.is_json() || trimmed.starts_with('<') {
        return None;
    }

    if text.starts_with('x') && text.chars().all(|c| (c as u32) < 256) {
        let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
        if looks_zlib(&bytes) {
            if let Ok(v) = inflate(&bytes) {
                return Some((Layer::RpgMzZlib, v));
            }
        }
    }

    if trimmed.len() >= 8 && is_base64_charset(trimmed) {
        if let Some(wide) = lz_str::decompress_from_base64(trimmed) {
            if let Ok(s) = String::from_utf16(&wide) {
                if parse_json(s.trim()).is_some() {
                    return Some((Layer::LzString, s.into_bytes()));
                }
            }
        }
        if let Ok(bytes) = STANDARD.decode(trimmed) {
            if is_recognisable(&bytes) || peel_known_xor(&bytes, &JsonOnce::new(&bytes)).is_some() {
                return Some((Layer::Base64, bytes));
            }
        }
    }
    if let Some(r) = peel_base64_lines(text) {
        return Some(r);
    }
    if let Some(r) = base64_values_open(text) {
        return Some(r);
    }
    if trimmed.contains('%') && !trimmed.contains(char::is_whitespace) {
        // Letters outside ASCII written as UTF-8 also read as `escape()`'s own, but wrongly.
        if let Some(plain) = uri_unescape(trimmed) {
            let other = !plain.is_ascii() || js_escape(&plain) != trimmed;
            if other && parse_json(plain.trim()).is_some() && uri_escape(&plain) == trimmed {
                return Some((Layer::UriEscape, plain.into_bytes()));
            }
        }
        if let Some(plain) = js_unescape(trimmed) {
            if parse_json(plain.trim()).is_some() && js_escape(&plain) == trimmed {
                return Some((Layer::JsEscape, plain.into_bytes()));
            }
        }
    }
    None
}

/// Grim Dawn and Torchlight II characters. `Some(None)`: recognised, but can't be opened.
fn peel_arpg(data: &[u8], ctx: &mut Ctx) -> Option<Option<(Layer, Vec<u8>)>> {
    match fmt::grimdawn::decrypt(data) {
        Some(Ok((seed, plain, plan))) => return Some(Some((Layer::GrimDawn { seed, plan: Arc::new(plan) }, plain))),
        Some(Err(e)) => {
            ctx.hint = Some(crate::i18n::trf("This is a Grim Dawn character, but part of it is laid out in a way this editor doesn't know ({0}), so it can't be edited safely.", &[&e]));
            return Some(None);
        }
        None => {}
    }
    if let Some(plain) = fmt::torchlight2::unpack(data) {
        return Some(Some((Layer::Torchlight2, plain)));
    }
    if fmt::torchlight2::is_old(data) {
        ctx.hint = Some(tx("This is a Torchlight II character from an older version of the game (format 0x40). Its layout is different and isn't supported.").into());
        return Some(None);
    }
    None
}

/// FromSoftware BND4 save: open the chosen `USER_DATA` entry (default: first character).
fn peel_bnd4(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let entries = fmt::containers::bnd4_entries(data)?;
    let chosen = match ctx.opts.zip_entry.as_ref().and_then(|n| entries.iter().position(|e| &e.name == n)) {
        Some(i) => i,
        None => fmt::containers::bnd4_default(data, &entries)?,
    };
    let (plain, key, iv) = fmt::containers::bnd4_open(data, &entries[chosen])?;
    ctx.zip_entries = entries.iter().map(|e| e.name.clone()).collect();
    Some((Layer::Bnd4 { archive: Arc::new(data.to_vec()), name: entries[chosen].name.clone(), key, iv }, plain))
}

/// Minecraft region file: open the chosen chunk (default: the first one).
/// Hogwarts Legacy: `RawDatabaseImage` (an ArrayProperty of bytes) holds the game's
/// SQLite database in Unreal compressed chunks (each: tag, block size, packed and unpacked
/// size, the same for its one block, then Oodle data).
fn peel_hogwarts(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    const NAME: &[u8] = b"\x11\x00\x00\x00RawDatabaseImage\x00";
    const TYPE: &[u8] = b"\x0e\x00\x00\x00ArrayProperty\x00";
    const INNER: &[u8] = b"\x0d\x00\x00\x00ByteProperty\x00";
    if !data.starts_with(b"GVAS") {
        return None;
    }
    let at = crate::fmt::find_bytes(data, NAME)? + NAME.len();
    if data.get(at..at + TYPE.len())? != TYPE {
        return None;
    }
    let size_at = at + TYPE.len();
    let p = size_at + 8;
    if data.get(p..p + INNER.len())? != INNER {
        return None;
    }
    let count_at = p + INNER.len() + 1; // after the "has GUID" byte
    let count = u32::from_le_bytes(data.get(count_at..count_at + 4)?.try_into().ok()?) as usize;
    let start = count_at + 4;
    let end = start.checked_add(count).filter(|&e| e <= data.len())?;
    // Saves from the game's first months keep the database as it is, without compression.
    if data[start..end].starts_with(b"SQLite format 3\0") {
        ctx.hint = Some(tx("Hogwarts Legacy: the game's database is opened here (gold, experience, talent points, inventory); it's written back as it was found, uncompressed.").into());
        return Some((Layer::HogwartsDb { head: Arc::new(data[..start].to_vec()), size_at, count_at, tail: Arc::new(data[end..].to_vec()), block: 0 }, data[start..end].to_vec()));
    }
    let u64_at = |o: usize| data.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    let mut q = start;
    let mut parts = vec![];
    let mut block = 0;
    while q < end {
        if u64_at(q)? != 0x9E2A_83C1 {
            return None;
        }
        // Block 0 stands for the uncompressed database, so a packed chunk must name a real size.
        block = u64_at(q + 8).filter(|&b| b != 0)?;
        let (c, u) = (u64_at(q + 16)? as usize, u64_at(q + 24)? as usize);
        if u64_at(q + 32)? as usize != c || u64_at(q + 40)? as usize != u {
            return None;
        }
        parts.push((data.get(q + 48..q + 48 + c)?, u));
        q += 48 + c;
    }
    if q != end || parts.is_empty() {
        return None;
    }
    let mut inner = Vec::new();
    for b in crate::par::map(&parts, |&(b, u)| crate::oodle::decompress(b, u)) {
        match b {
            Some(b) => inner.extend(b),
            None => {
                ctx.hint = Some(format!("{} {}", crate::i18n::tr("Hogwarts Legacy keeps gold, experience and the inventory in a compressed database."), crate::i18n::tr_any(crate::oodle::MISSING)));
                return None;
            }
        }
    }
    let n = u32::from_le_bytes(inner.get(4..8)?.try_into().ok()?) as usize;
    let db = inner.get(8..8 + n)?.to_vec();
    if !db.starts_with(b"SQLite format 3\0") {
        return None;
    }
    ctx.hint = Some(tx("Hogwarts Legacy: the game's database is unpacked here (gold, experience, talent points, inventory); it's packed again with Oodle when you save.").into());
    Some((Layer::HogwartsDb { head: Arc::new(data[..start].to_vec()), size_at, count_at, tail: Arc::new(data[end..].to_vec()), block }, db))
}

/// Mass Effect 1 (Legendary Edition): tag, block size, packed and unpacked totals, a
/// (packed, unpacked) size per block, the zlib blocks, then CRC, 1 and the unpacked size.
fn peel_me1le(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let u = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if u(0)? != 0x9E2A_83C1 || data.len() < 40 {
        return None;
    }
    let (bs, cs, us) = (u(4)?, u(8)?, u(12)?);
    if bs == 0 || us == 0 {
        return None;
    }
    let n = us.div_ceil(bs);
    let mut at = 16 + 8 * n;
    if at + cs + 12 != data.len() || u(data.len() - 4)? != us || u(data.len() - 8)? != 1 {
        return None;
    }
    if fmt::crc32_bzip2(&data[..data.len() - 12]) as usize != u(data.len() - 12)? {
        return None;
    }
    let mut plain = Vec::with_capacity(us);
    for i in 0..n {
        let c = u(16 + 8 * i)?;
        let mut d = ZlibDecoder::new(data.get(at..at + c)?);
        std::io::Read::read_to_end(&mut d, &mut plain).ok()?;
        at += c;
    }
    if plain.len() != us {
        return None;
    }
    ctx.hint = Some(tx("Mass Effect (Legendary Edition) save: unpacked here so Value search can find a number you know (credits, experience); it's packed again and its checksum updated when you save.").into());
    Some((Layer::Me1Le { block: bs as u32 }, plain))
}

/// XCOM: the header (1024 bytes in Enemy Unknown / Within, its own size at offset 4 in
/// XCOM 2), then chunks: tag, block size, packed and unpacked size, the same for its one
/// block, and the LZO1X block.
fn peel_xcom(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    const TAG: [u8; 4] = [0xC1, 0x83, 0x2A, 0x9E];
    let u = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let version = u(0)?;
    let (start, xcom2) = if matches!(version, 0x0F | 0x10) && data.get(1024..1028) == Some(&TAG[..]) {
        (1024, false)
    } else if (0x13..0x40).contains(&version) && u(4).is_some_and(|h| h > 16 && data.get(h..h + 4) == Some(&TAG[..])) {
        (u(4)?, true)
    } else {
        return None;
    };
    let mut at = start;
    let mut blocks = vec![];
    let mut block = 0;
    while at < data.len() {
        if data.get(at..at + 4) != Some(&TAG[..]) {
            return None;
        }
        let (bs, cs, us) = (u(at + 4)?, u(at + 8)?, u(at + 12)?);
        if us > bs || us > fmt::plain_limit(cs) || u(at + 16)? != cs || u(at + 20)? != us {
            return None;
        }
        block = bs as u32;
        blocks.push((data.get(at + 24..at + 24 + cs)?, us));
        at += 24 + cs;
    }
    let crc = fmt::crc32_bzip2(&data[start..]).to_le_bytes();
    let crc_at = data[..start].windows(4).position(|w| w == crc)?;
    let mut plain = Vec::new();
    for b in crate::par::map(&blocks, |&(b, us)| fmt::lzo1x::decompress(b, us)) {
        plain.extend(b?);
    }
    let sizes = blocks.iter().map(|b| b.1 as u32).collect();
    ctx.hint = Some(crate::i18n::trf("{0} save: the game data is unpacked here so Value search can find a number you know (money, a soldier's stat); it's packed again and its checksums updated when you save.", &[&if xcom2 { "XCOM 2" } else { "XCOM: Enemy Unknown / Within" }]));
    Some((Layer::Xcom { header: Arc::new(data[..start].to_vec()), crc_at, xcom2, sizes, block }, plain))
}

/// A CD Projekt RED save's unpacked data, with the length of the part before it and the footer.
#[cfg(test)]
pub fn cdpr_plain(data: &[u8]) -> Option<(usize, Vec<u8>, Vec<u8>)> {
    let opts = Options::default();
    let mut ctx = Ctx { opts: &opts, zip_entries: vec![], hint: None };
    match peel_cdpr(data, &mut ctx)? {
        (Layer::Cdpr { prefix, footer, .. }, plain) => Some((prefix.len(), plain, footer.to_vec())),
        _ => None,
    }
}

/// Cyberpunk 2077 / The Witcher 3: `FZLC`, chunk count, where the first chunk starts, then
/// (compressed size, unpacked size, end) per chunk (the last one's end is left 0).
fn peel_cdpr(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let fzlc = crate::fmt::find_bytes(&data[..data.len().min(64)], b"FZLC")?;
    let u = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let n = u(fzlc + 4)?;
    let start = u(fzlc + 8)?;
    if n == 0 || n > 4096 || start > data.len() || fzlc + 12 + 12 * n > start {
        return None;
    }
    let mut at = start;
    let mut parts = vec![];
    let mut sizes = vec![];
    for k in 0..n {
        let (c, un) = (u(fzlc + 12 + 12 * k)?, u(fzlc + 16 + 12 * k)?);
        let chunk = data.get(at..at + c)?;
        parts.push((if chunk.starts_with(b"4ZLX") { chunk.get(8..)? } else { chunk }, un));
        sizes.push(un as u32);
        at += c;
        if k + 1 < n && u(fzlc + 20 + 12 * k)? != at {
            return None;
        }
    }
    let mut plain = Vec::new();
    for c in crate::par::map(&parts, |&(body, un)| fmt::lz4_block(body, un)) {
        plain.extend(c?);
    }
    ctx.hint = Some(tx("The game data is unpacked here so Value search can find a number you know (money, a stat); it's packed again when you save. Check the save in the game afterwards \u{2014} the previous version is kept as a backup.").into());
    let tagged = data[start..].starts_with(b"4ZLX");
    Some((Layer::Cdpr { prefix: Arc::new(data[..start].to_vec()), fzlc, sizes, footer: Arc::new(data[at..].to_vec()), tagged }, plain))
}

/// Civilization V: the header's readable entries (civilization, difficulty, eras, speed,
/// map size) for the status line, and the zlib-compressed game for value search.
const CIV5_CHUNK: usize = 0x10000;

/// The compressed game data of a Civilization V save: chunks of up to 64 KiB, each after its
/// u32 length, starting at `at` (the first chunk's length). Returns the stream put back
/// together and where the last chunk ends.
fn civ5_chunks(data: &[u8], at: usize) -> Option<(Vec<u8>, usize)> {
    let mut z = Vec::new();
    let mut p = at;
    loop {
        let len = u32::from_le_bytes(data.get(p..p + 4)?.try_into().ok()?) as usize;
        if len == 0 || len > CIV5_CHUNK || (p + 4).saturating_add(len) > data.len() {
            return None;
        }
        z.extend_from_slice(&data[p + 4..p + 4 + len]);
        p += 4 + len;
        if len < CIV5_CHUNK || p == data.len() {
            return Some((z, p));
        }
    }
}

fn civ5_inflate(z: &[u8]) -> Option<(Vec<u8>, usize)> {
    // The game ends the stream with a sync flush instead of a final block, so the decoder
    // stops with "incomplete" once everything is out.
    let mut d = flate2::read::ZlibDecoder::new(z);
    let mut plain = Vec::new();
    match d.read_to_end(&mut plain) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {}
        Err(_) => return None,
    }
    (plain.len() > 1024).then_some((plain, d.total_in() as usize))
}

fn peel_civ5(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    // The first chunked zlib stream that unpacks completely.
    let chunked = (4..data.len().min(1 << 20).saturating_sub(2)).find_map(|i| {
        if data[i] != 0x78 || !matches!(data[i + 1], 0x9C | 0xDA | 0x01) {
            return None;
        }
        let (z, end) = civ5_chunks(data, i - 4)?;
        let (plain, used) = civ5_inflate(&z)?;
        (used == z.len()).then_some((i - 4, plain, end))
    });
    if let Some((at, plain, end)) = chunked {
        civ5_hint(data, at, ctx);
        let layer = Layer::Civ5 { chunked: true, trailer: Arc::new(data[end..].to_vec()) };
        return Some((layer, fmt::civ5::join(&data[..at], &plain)));
    }
    // Otherwise the first zlib stream that unpacks completely and runs to the end of the file.
    let (at, plain) = (0..data.len().min(1 << 20).saturating_sub(2)).find_map(|i| {
        if data[i] != 0x78 || !matches!(data[i + 1], 0x9C | 0xDA | 0x01) {
            return None;
        }
        // The game ends the stream with a sync flush instead of a final block, so the
        // decoder stops with "incomplete" once everything is out.
        let mut d = flate2::read::ZlibDecoder::new(&data[i..]);
        let mut plain = Vec::new();
        match d.read_to_end(&mut plain) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {}
            Err(_) => return None,
        }
        (plain.len() > 1024 && i + d.total_in() as usize == data.len()).then_some((i, plain))
    })?;
    civ5_hint(data, at, ctx);
    Some((Layer::Civ5 { chunked: false, trailer: Arc::new(vec![]) }, fmt::civ5::join(&data[..at], &plain)))
}

/// What the save's header says about the game, as the hint above the data.
fn civ5_hint(data: &[u8], at: usize, ctx: &mut Ctx) {
    let words: Vec<String> = data[..at]
        .split(|&b| b < 0x20 || b > 0x7E)
        .filter(|w| w.len() >= 6 && w.iter().all(|c| c.is_ascii_uppercase() || *c == b'_'))
        .map(|w| String::from_utf8_lossy(w).to_string())
        .filter(|w| ["CIVILIZATION_", "HANDICAP_", "ERA_", "GAMESPEED_", "WORLDSIZE_"].iter().any(|p| w.starts_with(p)))
        .collect();
    let nice = |w: &str| crate::game_ui::words(&w.splitn(2, '_').nth(1).unwrap_or(w).to_lowercase());
    let mut parts = vec![];
    for (p, label) in [("CIVILIZATION_", ""), ("HANDICAP_", " difficulty"), ("GAMESPEED_", " speed"), ("WORLDSIZE_", " map")] {
        if let Some(w) = words.iter().find(|w| w.starts_with(p)) {
            parts.push(format!("{}{label}", nice(w)));
        }
    }
    if let Some(e) = words.iter().filter(|w| w.starts_with("ERA_")).last() {
        parts.push(format!("{} era", nice(e)));
    }
    ctx.hint = Some(crate::i18n::trf("{0}. The game data is unpacked here so Value search can find a number you know (gold, faith, a city's population); it's packed again when you save.", &[&parts.join(", ")]));
}

/// Steam accounts to try on an RE Engine save: from its path, this computer, and a Steam ID
/// typed into Tools › Decrypt with password.
fn ree_accounts(ctx: &Ctx) -> Vec<u64> {
    let path = ctx.opts.path.clone().unwrap_or_default();
    let mut accounts = fmt::mandarin::accounts_for(&path);
    if let Some(id) = ctx.opts.password.as_deref().and_then(|p| p.trim().parse::<u64>().ok()) {
        accounts.insert(0, id);
    }
    accounts
}

/// Resident Evil 4 (2023): find the Steam account that opens it.
fn peel_lime(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let Some(user) = fmt::lime::find_user(data, &ree_accounts(ctx)) else {
        ctx.hint = Some(tx("This is an encrypted Resident Evil 4 save, but none of the Steam accounts on this computer opens it. Open it from its own folder (Steam\\userdata\\<account>\\2050650\\remote\\win64_save) so the account can be found, or enter your Steam ID (17 digits) in Tools \u{203A} Decrypt with password.").into());
        return None;
    };
    let plain = fmt::lime::decrypt(data, user)?;
    Some((Layer::Lime { original: Arc::new(data.to_vec()), user }, plain))
}

/// A Capcom RE Engine save: find the game and Steam account that open it.
fn peel_mandarin(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    use fmt::mandarin;
    let path = ctx.opts.path.clone().unwrap_or_default();
    let mut accounts = mandarin::accounts_for(&path);
    // A Steam ID typed into Tools › Decrypt with password (needed away from Steam's folders,
    // e.g. on a phone): the 64-bit id or the account number.
    if let Some(id) = ctx.opts.password.as_deref().and_then(|p| p.trim().parse::<u64>().ok()) {
        accounts.insert(0, if id > u32::MAX as u64 { id & 0xFFFF_FFFF } else { id });
        if id > u32::MAX as u64 {
            accounts.insert(0, id);
        }
    }
    let found = mandarin::find_key(data, &path.to_string_lossy(), &accounts);
    let Some((game, user)) = found else {
        ctx.hint = Some(tx("This is an encrypted Capcom (RE Engine) save, but none of the Steam accounts on this computer opens it. Open it from its own folder (Steam\\userdata\\<account>\\<game>\\remote\\win64_save) so the account can be found, or enter your Steam ID (17 digits) in Tools \u{203A} Decrypt with password.").into());
        return None;
    };
    let plain = mandarin::decrypt(data, game, user)?;
    let index = mandarin::GAMES.iter().position(|g| std::ptr::eq(g, game))?;
    Some((Layer::Mandarin { original: Arc::new(data.to_vec()), game: index, user }, plain))
}

fn peel_region(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let chunks = fmt::containers::region_chunks(data)?;
    let (index, _) = ctx.opts.zip_entry.as_ref().and_then(|n| chunks.iter().find(|c| &c.1 == n)).unwrap_or(&chunks[0]).clone();
    let (nbt, kind) = fmt::containers::region_open(data, index)?;
    ctx.zip_entries = chunks.into_iter().map(|c| c.1).collect();
    Some((Layer::Region { archive: Arc::new(data.to_vec()), index, kind }, nbt))
}

/// Repeating-key XOR keys used by known games, with the game's name.
const KNOWN_XOR_KEYS: &[(&str, &str)] = &[
    ("", "key"),
    // Bounty of One (gamedata.sav), as game-bounty-of-one-save-editor (n0isy, MIT) gives it.
    ("Bounty of One", "cheh"),
    // Magicraft (WorldData0.Json and the other slots), the repeating key the game uses.
    ("Magicraft", "Encrypt"),
    // Idle Slayer (savedata.sav), the phrase the game itself leaves in the file.
    ("Idle Slayer", "If you manage to get this string you are allowed to hack the game all you want"),
    // CloverPit (GameDataFull.json): the game's password "uoiyiuh_+=-5216gh;lj??!/345" with each
    // byte XORed with the one (its value mod the length) places further on, as
    // cloverpit-save-editor (jexxme, GPL-3.0) and Serialize-Deserialize-Save-CloverPit (MIT) do.
    ("CloverPit", "H\x06\\\x11\x06C\x01`\x18UB\x18\x19\x1a\x00JZ\x1a\x00QVFNG\x0c\x1b\x01"),
];

/// What Clicker Heroes writes before the text: for bare deflate, and for zlib.
const CLICKER_KEYS: [&str; 2] = ["7e8bb5a89f2842ac4af01b3b7e228592", "7a990d405d2c6fb93aa8fbb0ec1a3b23"];

/// Enter the Gungeon: the text the game itself uses as the key (without its last line feed).
const GUNGEON_KEY: &str = "Putting in a super basic encryption pass so our saves are a little harder to edit than just opening a text or hex editor.  Need a secret key or some such... so here's some nonsense.";

/// Saves with a plain header and a JSON body: Last Epoch (`EPOCH`), Enter and Exit the Gungeon.
fn peel_header(data: &[u8]) -> Option<(Vec<u8>, &'static str, &'static str, Vec<u8>)> {
    if let Some(body) = data.strip_prefix(b"EPOCH") {
        if std::str::from_utf8(body).is_ok_and(|t| parse_json(t.trim()).is_some()) {
            return Some((b"EPOCH".to_vec(), "", "Last Epoch save header", body.to_vec()));
        }
    }
    if data.starts_with(b"version: ") {
        let at = data.iter().position(|&b| b == b'\n')? + 1;
        let plain = xor_key(&data[at..], GUNGEON_KEY.as_bytes());
        if std::str::from_utf8(&plain).is_ok_and(|t| parse_json(t.trim()).is_some()) {
            return Some((data[..at].to_vec(), GUNGEON_KEY, "Enter the Gungeon save (XOR with the game's key)", plain));
        }
        // Exit the Gungeon points at an earlier object with a bare `$iref:9`.
        let quoted = quote_refs(&plain);
        if quoted.len() > plain.len()
            && unquote_refs(&quoted) == plain
            && std::str::from_utf8(&quoted).is_ok_and(|t| parse_json(t.trim()).is_some())
        {
            return Some((data[..at].to_vec(), GUNGEON_KEY, EXIT_GUNGEON, quoted));
        }
    }
    // Gods Will Fall puts the version of its data in one byte before the .NET part.
    if let Some((_, net)) = data.split_first().filter(|(_, net)| fmt::nrbf::looks(net)) {
        let has = |name: &[u8]| net[..net.len().min(800)].windows(name.len()).any(|w| w == name);
        if has(b"\x09GameState") && has(b"HagsVisited") {
            return Some((data[..1].to_vec(), "", "Gods Will Fall save", net.to_vec()));
        }
    }
    None
}

const EXIT_GUNGEON: &str = "Exit the Gungeon save (XOR with the game's key)";

/// Puts quotes around every bare `$iref:9`, so the text is plain JSON.
fn quote_refs(data: &[u8]) -> Vec<u8> {
    const REF: &[u8] = b" $iref:";
    let mut out = Vec::with_capacity(data.len() + 256);
    let mut rest = data;
    while let Some(at) = memchr::memmem::find(rest, REF) {
        let digits = rest[at + REF.len()..].iter().take_while(|b| b.is_ascii_digit()).count();
        let end = at + REF.len() + digits;
        out.extend_from_slice(&rest[..=at]);
        out.push(b'"');
        out.extend_from_slice(&rest[at + 1..end]);
        out.push(b'"');
        rest = &rest[end..];
    }
    out.extend_from_slice(rest);
    out
}

/// Whether every bare `$iref:9` names an object of the save.
fn refs_hold(data: &[u8]) -> bool {
    let ids: std::collections::HashSet<&[u8]> = numbers_after(data, b"\"$id\": ").collect();
    numbers_after(data, b"$iref:").all(|n| ids.contains(n))
}

fn numbers_after<'a>(data: &'a [u8], name: &'static [u8]) -> impl Iterator<Item = &'a [u8]> {
    memchr::memmem::find_iter(data, name).map(move |at| {
        let rest = &data[at + name.len()..];
        &rest[..rest.iter().take_while(|b| b.is_ascii_digit()).count()]
    })
}

/// Takes the quotes of [`quote_refs`] away again.
fn unquote_refs(data: &[u8]) -> Vec<u8> {
    const REF: &[u8] = b"\"$iref:";
    let mut out = Vec::with_capacity(data.len());
    let mut rest = data;
    while let Some(at) = memchr::memmem::find(rest, REF) {
        let digits = rest[at + REF.len()..].iter().take_while(|b| b.is_ascii_digit()).count();
        let end = at + REF.len() + digits;
        out.extend_from_slice(&rest[..at]);
        let quoted = digits > 0 && rest.get(end) == Some(&b'"');
        out.extend_from_slice(&rest[at + usize::from(quoted)..end]);
        rest = &rest[end + usize::from(quoted)..];
    }
    out.extend_from_slice(rest);
    out
}

fn xor_key(data: &[u8], key: &[u8]) -> Vec<u8> {
    data.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

fn peel_known_xor(data: &[u8], json: &JsonOnce) -> Option<(String, Vec<u8>)> {
    if json.is_json() {
        return None;
    }
    KNOWN_XOR_KEYS.iter().find_map(|(_, k)| {
        // The first bytes say whether this key can give JSON at all, before the whole file is
        // gone through with it.
        if json_ruled_out_by_start(&xor_key(&data[..data.len().min(64)], k.as_bytes())) {
            return None;
        }
        let plain = xor_key(data, k.as_bytes());
        std::str::from_utf8(&plain).ok().and_then(|t| parse_json(t.trim())).map(|_| (k.to_string(), plain))
    })
}

/// Find the first chunk of one of `kinds` in a PNG; returns its type and data.
fn png_find(png: &[u8], kinds: &[[u8; 4]]) -> Option<([u8; 4], Vec<u8>)> {
    let mut i = 8;
    while i + 12 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().ok()?) as usize;
        let kind: [u8; 4] = png[i + 4..i + 8].try_into().ok()?;
        let data = png.get(i + 8..i + 8 + len)?;
        if kinds.contains(&kind) {
            return Some((kind, data.to_vec()));
        }
        i += 12 + len;
    }
    None
}

/// Replace a chunk's data (with a fresh CRC), keeping every other chunk as it was.
fn png_replace(png: &[u8], kind: &[u8; 4], data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = png[..8].to_vec();
    let mut i = 8;
    let mut done = false;
    while i + 12 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        let end = i + 12 + len;
        if end > png.len() {
            return Err("damaged PNG".into());
        }
        if &png[i + 4..i + 8] == kind && !done {
            let mut crc = flate2::Crc::new();
            crc.update(kind);
            crc.update(data);
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&crc.sum().to_be_bytes());
            done = true;
        } else {
            out.extend_from_slice(&png[i..end]);
        }
        i = end;
    }
    out.extend_from_slice(&png[i..]);
    done.then_some(out).ok_or_else(|| "chunk not found".into())
}

/// How much a file name looks like the main save data (higher = more likely).
fn save_like(name: &str) -> u8 {
    let n = name.to_lowercase();
    ["session", "save", "player", "profile", "progress", "game"].iter().filter(|k| n.contains(*k)).count() as u8
}

/// Cairn "COPECK" pack: from 0x10, directory entries of 0xA0 bytes (u32 offset, u32 size,
/// u32 size unpacked (gzip files; 0 when stored), u64 modification time, a byte, the
/// NUL-terminated name) until one without a name;
/// deleted entries start with FFFFFFFF. Files are stored from 0x50000 on, each at a 16-byte
/// boundary after the last.
fn copeck_entries(data: &[u8]) -> Option<Vec<(usize, String, usize, usize, u64)>> {
    let u32_at = |p: usize| data.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let mut out = Vec::new();
    let mut p = 0x10;
    while p + 0xA0 <= data.len() {
        let raw = data[p + 0x15..p + 0xA0].split(|&b| b == 0).next()?;
        if raw.is_empty() {
            break;
        }
        if !raw.iter().all(|&c| (32..127).contains(&c)) {
            return None;
        }
        let (at, size) = (u32_at(p)?, u32_at(p + 4)?);
        if at != 0xFFFF_FFFF {
            if at.checked_add(size)? > data.len() {
                return None;
            }
            let time = u64::from_le_bytes(data[p + 0x0C..p + 0x14].try_into().ok()?) & 0x3FFF_FFFF_FFFF_FFFF;
            out.push((p, String::from_utf8_lossy(raw).into_owned(), at, size, time));
        }
        p += 0xA0;
    }
    (!out.is_empty()).then_some(out)
}

fn peel_copeck(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let files = copeck_entries(data)?;
    // The file asked for, else the newest save.
    let chosen = ctx
        .opts
        .zip_entry
        .as_ref()
        .and_then(|n| files.iter().find(|f| &f.1 == n))
        .or_else(|| files.iter().filter(|f| f.1.ends_with(".SAV")).max_by_key(|f| f.4))
        .or_else(|| files.iter().max_by_key(|f| f.3))?
        .clone();
    ctx.zip_entries = files.iter().map(|f| f.1.clone()).collect();
    let bytes = data[chosen.2..chosen.2 + chosen.3].to_vec();
    Some((Layer::Copeck { pack: Arc::new(data.to_vec()), name: chosen.1, entry: chosen.0 }, bytes))
}

/// The save Cairn continues from: the newest .SAV in the pack.
pub fn copeck_newest(layers: &[Layer]) -> Option<String> {
    layers.iter().find_map(|l| match l {
        Layer::Copeck { pack, .. } => copeck_entries(pack)?.into_iter().filter(|f| f.1.ends_with(".SAV")).max_by_key(|f| f.4).map(|f| f.1),
        _ => None,
    })
}

/// Puts a file back: in its place if it fits, else after the last file.
fn copeck_put(pack: &[u8], entry: usize, data: &[u8]) -> Result<Vec<u8>, String> {
    let files = copeck_entries(pack).ok_or("the Cairn save pack can't be read")?;
    let (_, _, at, size, _) = files.iter().find(|f| f.0 == entry).cloned().ok_or("the file is missing from the pack")?;
    let mut out = pack.to_vec();
    let new_at = if data.len() <= size {
        out[at..at + size].fill(0);
        at
    } else {
        let end = files.iter().map(|f| f.2 + f.3).max().unwrap_or(0);
        let a = (end + 15) & !15;
        if a + data.len() > out.len() {
            return Err("the Cairn save pack is full".into());
        }
        out[at..at + size].fill(0);
        a
    };
    out[new_at..new_at + data.len()].copy_from_slice(data);
    out[entry..entry + 4].copy_from_slice(&(new_at as u32).to_le_bytes());
    out[entry + 4..entry + 8].copy_from_slice(&(data.len() as u32).to_le_bytes());
    // Then the size unpacked: gzip keeps it in its last four bytes (0 for a stored file).
    // The game checks it, so a save that grew must say so.
    if data.starts_with(&[0x1F, 0x8B]) && data.len() >= 18 {
        let isize: [u8; 4] = data[data.len() - 4..].try_into().unwrap();
        out[entry + 8..entry + 12].copy_from_slice(&isize);
    }
    Ok(out)
}

/// Barotrauma-style bundle: repeated [i32 name length (UTF-16 units), name, i32 size, bytes].
/// Must consume the data exactly, with sensible names.
fn peel_bundle(data: &[u8], ctx: &mut Ctx) -> Option<(Layer, Vec<u8>)> {
    let i32_at = |p: usize| data.get(p..p + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap()));
    let mut files = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let nc = i32_at(pos)?;
        if !(1..=512).contains(&nc) {
            return None;
        }
        pos += 4;
        let units: Vec<u16> = data.get(pos..pos + nc as usize * 2)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let name = String::from_utf16(&units).ok()?;
        if name.chars().any(|c| c.is_control()) {
            return None;
        }
        pos += nc as usize * 2;
        let len = usize::try_from(i32_at(pos)?).ok()?;
        pos += 4;
        files.push((name, data.get(pos..pos + len)?.to_vec()));
        pos += len;
    }
    if files.is_empty() {
        return None;
    }
    let names: Vec<String> = files.iter().map(|f| f.0.clone()).collect();
    let chosen = match ctx.opts.zip_entry.as_ref().filter(|n| names.contains(n)) {
        Some(n) => n.clone(),
        None => {
            let mut ranked: Vec<&(String, Vec<u8>)> = files.iter().collect();
            ranked.sort_by_key(|(n, _)| std::cmp::Reverse(save_like(n)));
            ranked
                .iter()
                .find(|(_, b)| !matches!(decode(b).content, Content::Binary(_)))
                .or_else(|| ranked.iter().max_by_key(|(_, b)| b.len()))?
                .0
                .clone()
        }
    };
    let bytes = files.iter().find(|f| f.0 == chosen)?.1.clone();
    ctx.zip_entries = names;
    Some((Layer::FileBundle { files: Arc::new(files), name: chosen }, bytes))
}

fn peel_utf16(data: &[u8]) -> Option<(Layer, Vec<u8>)> {
    let (big_endian, bom) = match data.get(..2)? {
        [0xFF, 0xFE] => (false, true),
        [0xFE, 0xFF] => (true, true),
        // No mark: only JSON written as UTF-16 LE ("{\0\"\0..."), checked over its first characters.
        [b'{' | b'[', 0] if data.len() >= 8 && data.iter().take(64).skip(1).step_by(2).all(|b| *b == 0) => (false, false),
        _ => return None,
    };
    let body = if bom { &data[2..] } else { data };
    if body.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = body
        .chunks(2)
        .map(|c| if big_endian { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
        .collect();
    let s = String::from_utf16(&units).ok()?;
    if !bom && serde_json::from_str::<serde_json::Value>(&s).is_err() {
        return None;
    }
    is_printable(&s).then(|| (Layer::Utf16 { big_endian, bom }, s.into_bytes()))
}

/// Single-byte XOR obfuscation: try the keys that would turn the first byte into
/// '{', '[' or '<', and accept only if the result is valid JSON/XML.
fn peel_xor(data: &[u8], json: &JsonOnce) -> Option<(u8, Vec<u8>)> {
    if data.len() < 8 {
        return None;
    }
    // XOR with a key below 0x80 keeps ASCII as ASCII, so the input may look like text;
    // but never "decode" data that already is JSON/XML.
    if let Ok(t) = std::str::from_utf8(data) {
        if t.trim_start().starts_with('<') || json.is_json() {
            return None;
        }
    }
    for target in [b'{', b'[', b'<'] {
        let k = data[0] ^ target;
        if k == 0 {
            continue;
        }
        // The start tells for most files, without going through all of a big one: neither JSON nor
        // XML has control characters, an object starts with a name and so does an XML tag.
        let start: Vec<u8> = data.iter().take(4096).map(|b| b ^ k).collect();
        let fits = match target {
            b'{' => start[1..].iter().find(|c| !c.is_ascii_whitespace()).is_none_or(|c| matches!(c, b'"' | b'}')),
            // Deeper than the JSON reader goes.
            b'[' => start.len() < 200 || start[..200].iter().any(|&c| c != b'['),
            _ => start[1] > b' ' && !b"</>=".contains(&start[1]),
        };
        if start.iter().any(|&c| c < b' ' && !(b'\t'..=b'\r').contains(&c))
            || !fits
            || std::str::from_utf8(&start).is_err_and(|e| e.error_len().is_some())
        {
            continue;
        }
        let plain: Vec<u8> = data.iter().map(|b| b ^ k).collect();
        let Ok(text) = std::str::from_utf8(&plain) else { continue };
        let t = text.trim();
        if parse_json(t).is_some() || (target == b'<' && fmt::xml::looks_like_xml(t)) {
            return Some((k, plain));
        }
    }
    None
}

fn peel_base64_lines(text: &str) -> Option<(Layer, Vec<u8>)> {
    let crlf = text.contains("\r\n");
    let sep = if crlf { "\r\n" } else { "\n" };
    // The first line settles most texts: it must be base64, at least 16 wide, with more after it.
    match text.trim_end().split_once(sep) {
        Some((first, _)) if first.len() >= 16 && is_base64_charset(first) => {}
        _ => return None,
    }
    let lines: Vec<&str> = text.trim_end().split(sep).collect();
    if lines.len() < 2 {
        return None;
    }
    let width = lines[0].len();
    let uniform = width >= 16
        && lines[..lines.len() - 1].iter().all(|l| l.len() == width)
        && lines.last().is_some_and(|l| !l.is_empty() && l.len() <= width)
        && lines.iter().all(|l| is_base64_charset(l));
    if !uniform || text.trim_end() != text.trim_end_matches(['\r', '\n']) {
        return None;
    }
    let joined: String = lines.concat();
    let bytes = STANDARD.decode(&joined).ok()?;
    // Must round-trip exactly (apart from a trailing newline, which we don't keep).
    let layer = Layer::Base64Lines { width, crlf };
    (is_recognisable(&bytes) && wrap(&layer, bytes.clone()).ok()?.as_slice() == text.trim_end().as_bytes())
        .then_some((layer, bytes))
}

/// JSON lines where every line is an object with a unique `path` and its keys in sorted order
/// (Godot's JSON printer): opened as `{ "<path>": { ...the rest... } }`. Only when closing it
/// again gives back exactly the same bytes.
fn json_by_path_open(data: &[u8]) -> Option<(Layer, Vec<u8>)> {
    if data.len() < 20 || data.len() > 64 << 20 || data[0] != b'{' || !data.contains(&b'\n') {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let ends_with_newline = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);
    let mut out = serde_json::Map::new();
    let mut lines = 0;
    for line in body.split('\n') {
        let Value::Object(mut o) = serde_json::from_str::<Value>(line).ok()? else { return None };
        let Some(Value::String(path)) = o.remove("path") else { return None };
        if out.insert(path, Value::Object(o)).is_some() {
            return None;
        }
        lines += 1;
    }
    if lines < 3 {
        return None;
    }
    let json = serde_json::to_vec_pretty(&Value::Object(out)).ok()?;
    let closed = json_by_path_close(&json, ends_with_newline).ok()?;
    (closed == data).then_some((Layer::JsonByPath { ends_with_newline }, json))
}

fn json_by_path_close(json: &[u8], ends_with_newline: bool) -> Result<Vec<u8>, String> {
    let Value::Object(top) = serde_json::from_slice::<Value>(json).map_err(|e| format!("not JSON: {e}"))? else {
        return Err("a JSON-lines save is an object of nodes".into());
    };
    let mut lines = vec![];
    for (path, node) in top {
        let Value::Object(mut o) = node else { return Err(format!("{path} must stay an object")) };
        o.insert("path".to_string(), Value::String(path));
        let mut entries: Vec<(String, Value)> = o.into_iter().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let sorted: serde_json::Map<String, Value> = entries.into_iter().collect();
        lines.push(serde_json::to_string(&Value::Object(sorted)).map_err(|e| e.to_string())?);
    }
    let mut out = lines.join("\n");
    if ends_with_newline {
        out.push('\n');
    }
    Ok(out.into_bytes())
}

/// Lines that are each the base64 of a short number or text: a JSON array of those. Only when
/// closing it gives back exactly the same text.
fn base64_values_open(text: &str) -> Option<(Layer, Vec<u8>)> {
    if text.len() > 8 << 20 || text.len() < 200 {
        return None;
    }
    let crlf = text.contains("\r\n");
    let nl = if crlf { "\r\n" } else { "\n" };
    let body = text.strip_suffix(nl)?;
    let mut out = vec![];
    for line in body.split(nl) {
        if line.is_empty() || line.len() > 64 || !is_base64_charset(line) {
            return None;
        }
        let raw = STANDARD.decode(line).ok()?;
        let t = std::str::from_utf8(&raw).ok()?;
        if t.is_empty() || !t.chars().all(|c| (' '..='~').contains(&c)) {
            return None;
        }
        out.push(match t.parse::<i64>() {
            Ok(n) if n.to_string() == t => Value::from(n),
            _ => Value::String(t.to_string()),
        });
    }
    let layer = Layer::Base64Values { crlf };
    let json = serde_json::to_vec(&Value::Array(out)).ok()?;
    (base64_values_close(&json, crlf).ok()?.as_slice() == text.as_bytes()).then_some((layer, json))
}

fn base64_values_close(json: &[u8], crlf: bool) -> Result<Vec<u8>, String> {
    let Value::Array(a) = serde_json::from_slice::<Value>(json).map_err(|e| format!("not JSON: {e}"))? else {
        return Err("a base64-values save is a list".into());
    };
    let nl = if crlf { "\r\n" } else { "\n" };
    let mut out = String::new();
    for v in &a {
        let t = match v {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            Value::Bool(b) => i32::from(*b).to_string(),
            _ => return Err("every line holds a number or text".into()),
        };
        out.push_str(&STANDARD.encode(t));
        out.push_str(nl);
    }
    Ok(out.into_bytes())
}

/// JavaScript `escape()`.
fn js_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || "@*_+-./".contains(c) {
            out.push(c);
        } else if (c as u32) < 256 {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                out.push_str(&format!("%u{:04X}", u));
            }
        }
    }
    out
}

/// JavaScript `encodeURIComponent()`.
fn uri_escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// JavaScript `decodeURIComponent()`.
fn uri_unescape(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok());
        out.push(match code {
            Some(c) => c?,
            None => b[i],
        });
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).ok()
}

/// JavaScript `unescape()`.
fn js_unescape(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut units: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if b.get(i + 1) == Some(&b'u') {
                units.push(u16::from_str_radix(s.get(i + 2..i + 6)?, 16).ok()?);
                i += 6;
            } else {
                units.push(u16::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?);
                i += 3;
            }
        } else {
            units.push(b[i] as u16);
            i += 1;
        }
    }
    String::from_utf16(&units).ok()
}

/// `json`: what the data reads as when taken as JSON, when that is already known.
/// Structured text in the code page of the PC it was made on: JSON, INI, XML and the like that
/// open once they are read as what they are.
fn code_page_text(data: &[u8], ext: &str) -> Option<(Layer, Content)> {
    let text_only = |b: &u8| *b >= 0x20 && *b != 0x7F || matches!(b, b'\t' | b'\n' | b'\r' | 0x0C);
    if data.len() > 32 << 20 || !data.iter().all(text_only) || std::str::from_utf8(data).is_ok() {
        return None;
    }
    let page = fmt::lcf::code_page(data);
    let text = page.decode_without_bom_handling_and_without_replacement(data)?;
    // A file with letters written in a way the page itself wouldn't write can't be given back.
    if page.encode(&text).0 != data {
        return None;
    }
    let content = match parse_json(text.trim()) {
        Some(value) => Content::Json { value: value.into(), layout: Layout::Like((*text).into()) },
        None => Content::Tree(Box::new(fmt::parse_text(&text, ext)?)),
    };
    Some((Layer::CodePage(page.name()), content))
}

fn classify(data: Vec<u8>, opts: &Options, json: Option<Option<Value>>) -> Content {
    if pickle::looks_like_pickle(&data) {
        if let Ok(doc) = pickle::parse(&data) {
            return Content::Tree(Box::new(doc));
        }
    }
    if let Some(doc) = fmt::parse_aurora(&data, opts.path.as_deref()) {
        return Content::Tree(Box::new(doc));
    }
    // Rogue Legacy's files have no header: the extension says where to look.
    if opts.ext == "rcdat" {
        if let Ok(doc) = fmt::rl1::parse_manor(&data).or_else(|_| fmt::rl1::parse_player(&data)) {
            return Content::Tree(Box::new(doc));
        }
    }
    if let Some(doc) = fmt::parse_binary(&data) {
        return Content::Tree(Box::new(doc));
    }
    match String::from_utf8(data) {
        Ok(text) => {
            let t = text.trim();
            if let Some(doc) = fmt::parse_json_game(&text) {
                Content::Tree(Box::new(doc))
            } else if let Some(value) = json.unwrap_or_else(|| parse_json(t)) {
                Content::Json { value: value.into(), layout: Layout::Like(text.into()) }
            } else if crate::progress::was_too_big(text.len()) {
                // JSON with too many values: the readers of nearly-JSON text would run out too.
                Content::Binary(text.into_bytes())
            } else if let Some(doc) = fmt::parse_text(&text, &opts.ext) {
                Content::Tree(Box::new(doc))
            } else if is_printable(&text) && !crate::progress::was_too_big(text.len()) {
                Content::Text(text)
            } else if let Some(doc) = fmt::parse_binary_late(text.as_bytes()) {
                // Small numbers and plain letters are valid text even in a binary file.
                Content::Tree(Box::new(doc))
            } else {
                Content::Binary(text.into_bytes())
            }
        }
        Err(e) => {
            let bytes = e.into_bytes();
            match fmt::parse_binary_late(&bytes) {
                Some(doc) => Content::Tree(Box::new(doc)),
                None => Content::Binary(bytes),
            }
        }
    }
}

/// True when `data` certainly isn't a JSON object or array, going by its first bytes: it isn't
/// UTF-8, or its first character that isn't white space is something else, so `parse_json` of
/// its trimmed text would say no. A cheap test to make before decrypting or parsing a whole
/// file.
pub fn not_json_start(data: &[u8]) -> bool {
    json_ruled_out_by_start(&data[..data.len().min(256)]) || data.iter().all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
}

/// `not_json_start` for the first bytes of some data: true when they already show it isn't a
/// JSON object or array. (White space alone settles nothing: the rest may follow; nor does a
/// character cut off at the end of `head`.)
pub fn json_ruled_out_by_start(head: &[u8]) -> bool {
    let text = match std::str::from_utf8(head) {
        Ok(t) => t,
        // Bytes that are never UTF-8: the whole text isn't either.
        Err(e) if e.error_len().is_some() => return true,
        Err(e) => std::str::from_utf8(&head[..e.valid_up_to()]).unwrap_or_default(),
    };
    // The same white space as `str::trim`.
    match text.chars().find(|c| !c.is_whitespace()) {
        Some('{' | '[') | None => false,
        Some(_) => true,
    }
}

pub fn parse_json(s: &str) -> Option<Value> {
    if !(s.starts_with('{') || s.starts_with('[')) {
        return None;
    }
    let count = |what: u8| s.bytes().filter(|&c| c == what).count() as u64;
    if !crate::memory::text_fits(s.len(), || count(b',') + count(b'[') + count(b'{')) {
        return None;
    }
    serde_json::from_str(s).ok()
}

fn is_recognisable(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1F, 0x8B]) || looks_zlib(bytes) {
        return true;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => parse_json(s.trim()).is_some() || (s.len() >= 4 && is_printable(s)),
        Err(_) => false,
    }
}

/// Is this what an Easy Save 3 file decrypts to? As `is_recognisable`, but compressed data must
/// also unpack, its checksum included: with any binary file whose size fits the cipher, one of
/// the known passwords now and then gives bytes that only start like a gzip or zlib stream,
/// and the file (a GTA San Andreas save, say) would open as Easy Save 3.
fn es3_plain(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1F, 0x8B]) {
        return std::io::copy(&mut GzDecoder::new(bytes), &mut std::io::sink()).is_ok();
    }
    if looks_zlib(bytes) {
        return std::io::copy(&mut ZlibDecoder::new(bytes), &mut std::io::sink()).is_ok();
    }
    is_recognisable(bytes)
}

fn is_printable(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

fn is_base64_charset(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

fn looks_zlib(d: &[u8]) -> bool {
    d.len() >= 2 && d[0] & 0x0F == 8 && d[0] >> 4 <= 7 && (u16::from(d[0]) * 256 + u16::from(d[1])) % 31 == 0
}

fn trailing_data() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "extra data after the compressed stream")
}

/// One zstd frame with the length in its header and the data in a single segment, up to 128 MB. Trails through Daybreak,
/// Trails in the Sky 1st Chapter and Trails to Azure read no other kind.
pub(crate) fn zstd_frame(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zstd::bulk::Compressor::new(3).map_err(|e| e.to_string())?;
    let window = data.len().max(1024).next_power_of_two().ilog2();
    if window <= 27 {
        z.set_parameter(zstd::zstd_safe::CParameter::WindowLog(window)).map_err(|e| e.to_string())?;
    }
    z.compress(data).map_err(|e| e.to_string())
}

/// Decompress gzip, but only if the stream covers the *whole* input. Extra bytes
/// (a second gzip member, a checksum, padding) would be lost on re-save, so in that
/// case we refuse and the file is treated as raw binary instead.
fn gunzip(d: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut dec = GzDecoder::new(d);
    dec.read_to_end(&mut out)?;
    if !dec.into_inner().is_empty() {
        return Err(trailing_data());
    }
    Ok(out)
}

/// Decompress gzip when nothing but zeros follow it.
fn gunzip_padded(d: &[u8]) -> Option<Vec<u8>> {
    if d.last() != Some(&0) {
        return None;
    }
    let mut out = Vec::new();
    let mut dec = flate2::bufread::GzDecoder::new(d);
    dec.read_to_end(&mut out).ok()?;
    dec.into_inner().iter().all(|&b| b == 0).then_some(out)
}

/// Decompress zlib, requiring the stream to cover the whole input (see `gunzip`).
fn inflate(d: &[u8]) -> std::io::Result<Vec<u8>> {
    match inflate_with_rest(d)? {
        (out, []) => Ok(out),
        _ => Err(trailing_data()),
    }
}

/// Decompress headerless deflate, requiring it to cover the whole input.
fn inflate_raw(d: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut dec = flate2::bufread::DeflateDecoder::new(d);
    dec.read_to_end(&mut out)?;
    if !dec.into_inner().is_empty() || out.is_empty() {
        return Err(trailing_data());
    }
    Ok(out)
}

/// Decompress a zlib stream that covers the whole input, into room for `hint` bytes (the size
/// a header says, taken only as far as saves unpack in practice: 32 times the input, with the
/// largest known world at 14 times; a stream that really does unpack further grows as it goes,
/// and a damaged header can't ask for gigabytes up front).
fn inflate_sized(d: &[u8], hint: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    // Room that can't be had now is left to grow as it goes.
    let _ = out.try_reserve_exact(hint.min(d.len().saturating_mul(32).saturating_add(1 << 20)).min(1 << 31));
    let mut dec = ZlibDecoder::new(d);
    dec.read_to_end(&mut out)?;
    match dec.into_inner() {
        [] => Ok(out),
        _ => Err(trailing_data()),
    }
}

/// Decompress a zlib stream, also returning any bytes that follow it.
fn inflate_with_rest(d: &[u8]) -> std::io::Result<(Vec<u8>, &[u8])> {
    let mut out = Vec::new();
    let mut dec = ZlibDecoder::new(d);
    dec.read_to_end(&mut out)?;
    Ok((out, dec.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_that_stops_being_special_after_an_edit_still_counts_as_the_same() {
        // The only `Infinity`, and the only comma too many, edited away with the value it's in.
        let d = decode(br#"{"buff": {"duration": Infinity, "level": 2}}"#);
        let Content::Json { mut value, layout } = d.content else { panic!() };
        assert_eq!(d.layers, [Layer::NonFinite]);
        value["buff"]["duration"] = 30.into();
        let c = Content::Json { value, layout };
        let back = decode(&encode(&d.layers, &c).unwrap());
        assert!(back.layers.is_empty() && same_layers(&back.layers, &d.layers) && verified(&back.content, &c));

        let mut d = decode(b"{\"name\": 'Ann', \"gold\": 5}");
        let Content::Tree(t) = &mut d.content else { panic!() };
        t.set("/gold", 7.into()).unwrap();
        let plain = decode(br#"{"name": "Ann", "gold": 7}"#);
        assert!(matches!(plain.content, Content::Json { .. }) && verified(&plain.content, &d.content));
        let other = decode(br#"{"name": "Ann", "gold": 5}"#);
        assert!(!verified(&other.content, &d.content));
    }

    #[test]
    fn whole_numbers_may_read_back_as_decimal_ones() {
        let v = |t: &str| serde_json::from_str::<Value>(t).unwrap();
        assert!(same_json(&v(r#"{"a":[1000000000000000000]}"#), &v(r#"{"a":[1e18]}"#)));
        assert!(same_json(&v("-5.0"), &v("-5")));
        assert!(!same_json(&v("5"), &v("5.5")));
        // The same 32-bit decimal, and another one.
        assert!(same_json(&v("47.813495"), &v("47.813496")));
        assert!(!same_json(&v("47.81349"), &v("47.813496")));
        assert!(!same_json(&v("468.325"), &v("468.33")));
        assert!(!same_json(&v("1700000000.5"), &v("1700000030.5")));
        assert!(!same_json(&v("9007199254740993"), &v("9007199254740992.0")));
        assert!(!same_json(&v(r#"{"a":1}"#), &v(r#"{"a":1.0,"b":2}"#)));
    }

    #[test]
    fn witcher3_chunks_follow_the_data_size() {
        // Two 1000-byte chunks and a short one, with room for eight in the header.
        let start = 16 + 12 * 8;
        let mut prefix = b"SNFHFZLC".to_vec();
        prefix.extend([0; 8 + 12 * 8]);
        prefix[8..12].copy_from_slice(&3u32.to_le_bytes());
        prefix[12..16].copy_from_slice(&(start as u32).to_le_bytes());
        let layer = |tagged| Layer::Cdpr { prefix: Arc::new(prefix.clone()), fzlc: 4, sizes: vec![1000, 1000, 10], footer: Arc::new(vec![]), tagged };
        let peel = |raw: &[u8]| cdpr_plain(raw).unwrap().1;
        for n in [2010usize, 1500, 3000, 7999] {
            let data: Vec<u8> = (0..n).map(|k| (k * k % 251) as u8).collect();
            let raw = encode(&[layer(false)], &Content::Binary(data.clone())).unwrap();
            assert_eq!(peel(&raw), data, "{n} bytes");
        }
        // More than the header has room for, and Cyberpunk's saves, which can't change size.
        assert!(encode(&[layer(false)], &Content::Binary(vec![1; 8001])).is_err());
        assert!(encode(&[layer(true)], &Content::Binary(vec![1; 2011])).is_err());
    }

    #[test]
    fn mgsv_save_is_not_taken_by_bioshock() {
        // A decrypted Metal Gear Solid V save starts with an MD5 of the rest, like a
        // BioShock Infinite save; the BioShock reader must leave it to the MGSV reader.
        let mut body = b"SVCS".to_vec();
        body.extend((0..300u32).map(|i| (i * 13) as u8));
        let mut plain = vec![0u8; 16];
        plain.extend(body);
        let raw = fmt::mgsv::encrypt("TPP_GAME_DATA", &plain);
        let d = decode(&raw);
        assert!(matches!(d.layers.first(), Some(Layer::Mgsv { key: "TPP_GAME_DATA" })), "{:?}", d.layers);
        assert!(!d.layers.iter().any(|l| matches!(l, Layer::Bioshock { .. })), "{:?}", d.layers);
    }

    /// Early Hogwarts Legacy saves keep the database uncompressed in `RawDatabaseImage`: it
    /// opens on the database screen, writes back unchanged and keeps an edit.
    #[test]
    fn hogwarts_uncompressed_database_opens_and_saves() {
        let dir = std::env::temp_dir().join(format!("hl_plain_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE MiscDataDynamic (DataOwner TEXT, DataName TEXT, DataValue TEXT, PRIMARY KEY (DataOwner, DataName));
                 CREATE TABLE InventoryDynamic (CharacterID TEXT, HolderID TEXT, ItemID TEXT, Count INTEGER, PRIMARY KEY (CharacterID, HolderID, ItemID));
                 CREATE TABLE PerkDynamic (PerkID TEXT PRIMARY KEY, Level INTEGER);
                 INSERT INTO MiscDataDynamic VALUES ('Player', 'PlayerFirstName', 'Ada'), ('Player', 'HouseID', 'Hufflepuff');
                 INSERT INTO InventoryDynamic VALUES ('Player0', 'ResourceInventory', 'Knuts', 100);",
            )
            .unwrap();
        }
        let db = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let mut raw = b"GVAS\x02\x00\x00\x00".to_vec();
        raw.extend(b"\x11\x00\x00\x00RawDatabaseImage\x00\x0e\x00\x00\x00ArrayProperty\x00");
        raw.extend(((db.len() + 4) as u64).to_le_bytes());
        raw.extend(b"\x0d\x00\x00\x00ByteProperty\x00\x00");
        raw.extend((db.len() as u32).to_le_bytes());
        raw.extend(&db);
        raw.extend(b"\x05\x00\x00\x00None\x00\x00\x00\x00\x00");
        let d = decode(&raw);
        assert!(matches!(d.layers.last(), Some(Layer::HogwartsDb { block: 0, .. })), "{:?}", d.layers);
        let Content::Tree(t) = &d.content else { panic!("expected the database, got {}", d.content.kind()) };
        assert_eq!(crate::game_ui::detect(&t.kind_name, &t.view), Some(crate::game_ui::Game::HogwartsDb));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "unchanged write-back");
        let mut t = t.clone();
        let p = (0..2).map(|i| format!("/InventoryDynamic/{i}/Count")).find(|p| t.view.pointer(p).is_some()).unwrap();
        t.set(&p, serde_json::json!(250)).unwrap();
        let out = encode(&d.layers, &Content::Tree(t)).unwrap();
        assert_eq!(&out[..12], &raw[..12]);
        let again = decode(&out);
        let Content::Tree(t2) = &again.content else { panic!("edited save no longer opens") };
        assert_eq!(t2.view.pointer(&p), Some(&serde_json::json!(250)));
    }

    fn roundtrip(layers: &[Layer]) {
        let content = Content::Json { value: serde_json::json!({"gold": 1500, "name": "Hero", "items": [1, 2.5, null]}).into(), layout: Layout::Compact };
        let bytes = encode(layers, &content).unwrap();
        let decoded = decode(&bytes);
        assert_eq!(decoded.layers, layers, "layers for {layers:?}");
        assert!(same_data(&decoded.content, &content), "save verification for {layers:?}");
        match decoded.content {
            Content::Json { value, .. } => assert_eq!(value["gold"], 1500),
            other => panic!("expected JSON, got {}", other.kind()),
        }
    }

    #[test]
    fn a_binary_truck_save_is_edited_inside_its_wrapper() {
        let raw = fmt::sii::encrypt(&fmt::bsii::sample(), [7; 16]).unwrap();
        let mut d = decode(&raw);
        assert_eq!(d.layers, vec![Layer::Scsc]);
        let Content::Tree(doc) = &mut d.content else { panic!("not read as values") };
        assert_eq!(doc.kind_name, fmt::sii::KIND);
        doc.set("/economy/experience_points", 100_000.into()).unwrap();
        let bytes = encode(&d.layers, &d.content).unwrap();
        assert!(bytes.starts_with(b"SiiNunit"));
        let again = decode(&bytes);
        assert!(same_layers(&again.layers, &d.layers) && verified(&again.content, &d.content));
        let Content::Tree(doc) = &again.content else { panic!("no longer read as values") };
        assert_eq!(doc.view.pointer("/economy/experience_points"), Some(&100_000.into()));
    }

    #[test]
    fn truck_simulator_scsc() {
        let text = "SiiNunit\n{\nbank : _nameless.1.2 {\n money_account: 1500\n}\n}\n";
        let decoded = decode(&fmt::sii::encrypt(text.as_bytes(), [3; 16]).unwrap());
        assert_eq!(decoded.layers, vec![Layer::Scsc]);
        assert_eq!(encode(&decoded.layers, &decoded.content).unwrap(), text.as_bytes());
        match decoded.content {
            Content::Tree(t) => assert_eq!(t.view.pointer("/bank/money_account"), Some(&1500.into())),
            other => panic!("expected a tree, got {}", other.kind()),
        }
    }

    /// Saving a file nobody edited writes it back byte for byte, read the way the app reads it
    /// (`decode_with` with the options for its path), for each kind of packing.
    #[test]
    fn untouched_files_save_back_byte_for_byte() {
        let stacks: Vec<(&str, Vec<Layer>)> = vec![
            ("save.json", vec![]),
            ("file1.rpgsave", vec![Layer::LzString]),
            ("file1.rmmzsave", vec![Layer::RpgMzZlib]),
            ("save.dat", vec![Layer::Gzip]),
            ("save.dat", vec![Layer::Zlib]),
            ("save.dat", vec![Layer::Base64, Layer::Gzip]),
            ("save.json", vec![Layer::Utf8Bom]),
            ("save.json", vec![Layer::NulPadded(1)]),
            ("vault1.sav", vec![Layer::FalloutShelter]),
            ("save.sav", vec![Layer::Es2Wrap { version: 2 }]),
        ];
        for pretty in [false, true] {
            let content = Content::Json { value: serde_json::json!({"gold": 1500, "name": "Héro ✓", "items": [1, 2.5, null, {"a": []}]}).into(), layout: if pretty { Layout::Pretty } else { Layout::Compact } };
            for (name, layers) in &stacks {
                let bytes = encode(layers, &content).unwrap();
                let opts = Options::for_path(std::path::Path::new(name));
                let d = decode_with(&bytes, &opts);
                assert_eq!(&d.layers, layers, "{name} {layers:?} pretty={pretty}");
                assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes, "{name} {layers:?} pretty={pretty}");
            }
        }
        // A real game's file kept in the tests, through the same path.
        let raw = std::fs::read("tests/fixtures/ffr_GameSaveData0.sav").unwrap();
        let opts = Options::for_path(std::path::Path::new("tests/fixtures/ffr_GameSaveData0.sav"));
        let d = decode_with(&raw, &opts);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "{:?}", d.layers);
    }

    #[test]
    fn text_in_an_older_code_page_opens_by_name() {
        let ini = "[Player]\r\nName=NAME\r\nGold=120\r\nLevel=3\r\nMap=2\r\n";
        for (page, name) in [("Shift_JIS", "\u{52C7}\u{8005}\u{30E6}\u{30A6}"), ("GBK", "\u{5C0F}\u{660E}\u{5F20}"), ("EUC-KR", "\u{AE40}\u{CCA0}\u{C218}"), ("windows-1251", "\u{0418}\u{0432}\u{0430}\u{043D}"), ("windows-1252", "Jos\u{E9}")] {
            let enc = encoding_rs::Encoding::for_label(page.as_bytes()).unwrap();
            for text in [ini.replace("NAME", name), format!("{{\"name\": \"{name}\", \"gold\": 120}}")] {
                let raw = enc.encode(&text).0.into_owned();
                let d = decode(&raw);
                assert_eq!(d.layers, vec![Layer::CodePage(enc.name())], "{text}");
                assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
                let (shown, ptr) = match &d.content {
                    Content::Json { value, .. } => ((**value).clone(), "/name"),
                    Content::Tree(t) => ((*t.view).clone(), "/Player/Name"),
                    other => panic!("{}", other.kind()),
                };
                assert_eq!(shown.pointer(ptr).unwrap(), name, "{page}");
            }
        }
        assert!(encode(&[Layer::CodePage("Shift_JIS")], &Content::Text("\u{0E01}".into())).is_err());
        assert!(decode(b"Jos\xE9 says hello.\nNothing here has a name.\n").layers.is_empty());
    }

    #[test]
    fn plain_json() { roundtrip(&[]); }
    #[test]
    fn rpg_maker_mv() { roundtrip(&[Layer::LzString]); }
    #[test]
    fn rpg_maker_mz() { roundtrip(&[Layer::RpgMzZlib]); }
    #[test]
    fn gzip() { roundtrip(&[Layer::Gzip]); }
    #[test]
    fn bloons() { roundtrip(&[Layer::Bloons]); }
    #[test]
    fn padded_gzip() {
        roundtrip(&[Layer::PaddedGzip(4096)]);
        let big = Content::Json { value: serde_json::json!({ "gold": 5 }).into(), layout: Layout::Compact };
        assert!(encode(&[Layer::PaddedGzip(8)], &big).is_err());
    }
    #[test]
    fn zlib() { roundtrip(&[Layer::Zlib]); }

    /// Crystal Dynamics saves (Tomb Raider 2013, Rise and Shadow of the Tomb Raider): the whole
    /// file is one zlib stream around a fixed-size binary blob that starts with a FILETIME.
    #[test]
    fn crystal_dynamics_blob_unpacks_and_packs_again() {
        let mut blob = vec![0u8; 1_310_760];
        blob[..8].copy_from_slice(&0x01D9_2537_B429_1300u64.to_le_bytes());
        blob[8..10].copy_from_slice(&2023u16.to_le_bytes());
        for (i, b) in blob.iter_mut().enumerate().skip(0x40).step_by(97) {
            *b = (i % 251) as u8;
        }
        let file = compress(ZlibEncoder::new(Vec::new(), Compression::new(6)), &blob).unwrap().finish().unwrap();
        let mut d = decode(&file);
        assert_eq!(d.layers, vec![Layer::Zlib]);
        assert!(same_data(&d.content, &Content::Binary(blob.clone())));
        let Content::Binary(b) = &mut d.content else { panic!("expected bytes") };
        b[0x1234] = 0x2A;
        let out = encode(&d.layers, &d.content).unwrap();
        let again = decode(&out);
        assert_eq!(again.layers, vec![Layer::Zlib]);
        let Content::Binary(b) = again.content else { panic!("expected bytes") };
        assert_eq!(b.len(), blob.len(), "the blob keeps its size");
        assert_eq!(b[0x1234], 0x2A);
        assert_eq!(b[..0x1234], blob[..0x1234]);
    }
    #[test]
    fn everspace_2_wrapper() { roundtrip(&[Layer::Es2Wrap { version: 2 }]); }
    #[test]
    fn base64_gzip() { roundtrip(&[Layer::Base64, Layer::Gzip]); }
    #[test]
    fn fallout_shelter_layer() { roundtrip(&[Layer::FalloutShelter]); }
    #[test]
    fn antimatter_layer() { roundtrip(&[Layer::Antimatter { kind: 0, version: "AAB".into() }]); }
    #[test]
    fn nested_json_layer() {
        let content = Content::Json { value: serde_json::json!({"Version": 2, "State": "{\"Hp\":12,\"Gold\":5}"}).into(), layout: Layout::Compact };
        let bytes = encode(&[], &content).unwrap();
        let d = decode(&bytes);
        assert!(matches!(d.layers.as_slice(), [Layer::NestedJson { .. }]), "{:?}", d.layers);
        match &d.content {
            Content::Json { value, .. } => assert_eq!(value["State"]["Gold"], 5),
            other => panic!("expected JSON, got {}", other.kind()),
        }
        assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes);
    }
    #[test]
    fn bom() { roundtrip(&[Layer::Utf8Bom]); }
    #[test]
    fn nul_padded_json() { roundtrip(&[Layer::NulPadded(1)]); }

    #[test]
    fn base64_value_lines_round_trip() {
        let lines: Vec<String> = (0..60).map(|i| STANDARD.encode(if i == 7 { "02:54 07/03/2019".to_string() } else { (i * 3).to_string() })).collect();
        let text = lines.join("\r\n") + "\r\n";
        let d = decode(text.as_bytes());
        assert!(matches!(d.layers.as_slice(), [Layer::Base64Values { crlf: true }]));
        let Content::Json { value, .. } = &d.content else { panic!("expected JSON") };
        assert_eq!(value[3], 9);
        assert_eq!(value[7], "02:54 07/03/2019");
        assert_eq!(encode(&d.layers, &d.content).unwrap(), text.as_bytes());
    }

    #[test]
    fn json_lines_by_path_round_trip() {
        let text = "{\"coins\":5,\"path\":\"/root/Main/Coins\"}\n{\"path\":\"/root/Main/Pop-up\",\"removal_tokens\":3,\"rent_values\":[10,6]}\n{\"a\":false,\"path\":\"/root/X\"}\n";
        let d = decode(text.as_bytes());
        assert!(matches!(d.layers.as_slice(), [Layer::JsonByPath { ends_with_newline: true }]));
        let Content::Json { value, .. } = &d.content else { panic!("expected JSON") };
        assert_eq!(value["/root/Main/Coins"]["coins"], 5);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), text.as_bytes());
        // Plain pretty-printed JSON is left alone.
        assert!(decode(b"{\n  \"path\": \"a\",\n  \"x\": 1\n}\n").layers.is_empty());
    }

    fn set(content: &mut Content, ptr: &str, v: Value) {
        let Content::Tree(p) = content else { panic!("expected a tree, got {}", content.kind()) };
        let (view, editable) = p.view_and_editable();
        assert!(editable.contains_key(ptr), "{ptr} should be editable");
        *view.pointer_mut(ptr).unwrap_or_else(|| panic!("missing {ptr}")) = v;
    }

    fn get(content: &Content, ptr: &str) -> Value {
        let Content::Tree(p) = content else { panic!() };
        p.view.pointer(ptr).cloned().unwrap_or(Value::Null)
    }

    fn renpy_edit(name: &str) {
        let raw = std::fs::read(format!("tests/fixtures/{name}")).unwrap();
        let mut d = decode(&raw);
        assert!(matches!(d.layers[0], Layer::RenpyZip { .. }));
        let Content::Tree(p) = &d.content else { panic!("not pickle") };
        assert_eq!(p.kind_name, "Ren'Py save");
        assert_eq!(get(&d.content, "/Variables/gold"), 1500);
        assert_eq!(get(&d.content, "/Variables/e/name"), "Eileen");
        assert!(get(&d.content, "/Ren'Py internals/_rollback").is_boolean());

        // Unchanged content must re-encode to an identical log.
        let same = encode(&d.layers, &d.content).unwrap();
        assert_eq!(decode(&same).content.to_bytes().unwrap(), d.content.to_bytes().unwrap());

        set(&mut d.content, "/Variables/gold", Value::from(99999));
        set(&mut d.content, "/Variables/player_name", Value::from("Robin Hood ★"));
        set(&mut d.content, "/Variables/speed", serde_json::json!(2.25));
        set(&mut d.content, "/Variables/flags/met_alice", Value::from(false));
        set(&mut d.content, "/Variables/inventory/money", Value::from(9000));
        set(&mut d.content, "/Variables/inventory/items/1", Value::from("elixir"));
        set(&mut d.content, "/Variables/big", Value::from(5));
        set(&mut d.content, "/Variables/neg", Value::from(-70000));

        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::create_dir_all("target/test-out").unwrap();
        std::fs::write(format!("target/test-out/{name}"), &out).unwrap();

        let again = decode(&out);
        // The exact check the app runs before writing a save.
        assert!(same_layers(&again.layers, &d.layers), "layer kinds must match");
        assert!(same_data(&again.content, &d.content), "re-read data must match what was edited");
        assert_eq!(get(&again.content, "/Variables/gold"), 99999);
        assert_eq!(get(&again.content, "/Variables/player_name"), "Robin Hood ★");
        assert_eq!(get(&again.content, "/Variables/inventory/items/1"), "elixir");
        assert_eq!(get(&again.content, "/Variables/neg"), -70000);
    }

    #[test]
    fn renpy_protocol2() { renpy_edit("renpy_p2-1-LT1.save"); }
    #[test]
    fn renpy_protocol5_signed() { renpy_edit("renpy_p5-1-LT1.save"); }

    /// Ren'Py 7 keeps the variables in a dictionary class of its own.
    #[test]
    fn renpy_own_dictionary_as_roots() {
        let raw = b"\x80\x02crenpy.python\nRevertableDict\nq\x00)\x81q\x01(X\n\x00\x00\x00store.goldq\x02K\x05X\t\x00\x00\x00store.bagq\x03crenpy.python\nRevertableList\nq\x04)\x81q\x05(X\x04\x00\x00\x00ropeq\x06K\x03euN\x86q\x07.";
        let mut doc = crate::pickle::parse(raw).unwrap();
        assert_eq!(doc.kind_name, "Ren'Py save");
        assert_eq!(doc.view.pointer("/Variables/bag/1").unwrap(), 3);
        doc.set("/Variables/gold", Value::from(900)).unwrap();
        doc.set("/Variables/bag/0", Value::from("lamp")).unwrap();
        let again = crate::pickle::parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn renpy_persistent() {
        let raw = std::fs::read("tests/fixtures/persistent").unwrap();
        let mut d = decode(&raw);
        assert_eq!(d.layers, vec![Layer::Zlib]);
        assert_eq!(get(&d.content, "/Variables/gallery_unlocked"), 3);
        set(&mut d.content, "/Variables/gallery_unlocked", Value::from(10));
        set(&mut d.content, "/Variables/ending_good", Value::from(true));
        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::create_dir_all("target/test-out").unwrap();
        std::fs::write("target/test-out/persistent", &out).unwrap();
        assert_eq!(get(&decode(&out).content, "/Variables/gallery_unlocked"), 10);
    }

    #[test]
    fn renpy_shared_values_stay_in_sync() {
        // One string and one list each referenced by two variables (pickle memo).
        let raw = std::fs::read("tests/fixtures/renpy_shared-1-LT1.save").unwrap();
        let mut d = decode(&raw);
        let Content::Tree(p) = &mut d.content else { panic!("not pickle") };
        assert_eq!(p.view.pointer("/Variables/hero_label").unwrap(), "Robin the Brave");

        let (_, aliases) = p.set("/Variables/player_name", Value::from("Robin")).unwrap().unwrap();
        assert_eq!(aliases, 1, "the shared name should be reported as shared");
        assert_eq!(p.view.pointer("/Variables/hero_label").unwrap(), "Robin");
        p.set("/Variables/inventory/0", Value::from("axe")).unwrap().unwrap();
        assert_eq!(p.view.pointer("/Variables/backpack/0").unwrap(), "axe");
        let (_, none) = p.set("/Variables/gold", Value::from(99)).unwrap().unwrap();
        assert_eq!(none, 0);

        // The save verification must pass — before the fix it aborted here.
        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::create_dir_all("target/test-out").unwrap();
        std::fs::write("target/test-out/shared.save", &out).unwrap();
        let again = decode(&out);
        assert!(same_layers(&again.layers, &d.layers));
        assert!(same_data(&again.content, &d.content), "screen and file must agree");
    }

    /// Point the signer at a throwaway key (never the real one) for tests.
    fn use_test_key() -> std::path::PathBuf {
        std::fs::create_dir_all("target/test-out").unwrap();
        let p = std::path::PathBuf::from("target/test-out/test_security_keys.txt");
        if !p.exists() {
            crate::renpy_sign::write_test_keys(&p);
        }
        std::env::set_var("SAVE_EDITOR_RENPY_KEYS", &p);
        p
    }

    #[test]
    fn edited_signed_save_is_resigned() {
        use_test_key();
        let raw = std::fs::read("tests/fixtures/renpy_p5-1-LT1.save").unwrap();
        let mut d = decode(&raw);
        assert!(matches!(d.layers[0], Layer::RenpyZip { signed: true, .. }));
        set(&mut d.content, "/Variables/gold", Value::from(4242));
        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::write("target/test-out/resigned.save", &out).unwrap();

        // The new signatures entry must be valid for the *edited* log.
        let mut zip = zip::ZipArchive::new(Cursor::new(&out)).unwrap();
        let mut log = Vec::new();
        zip.by_name("log").unwrap().read_to_end(&mut log).unwrap();
        let mut sigs = String::new();
        zip.by_name("signatures").unwrap().read_to_string(&mut sigs).unwrap();
        assert!(crate::renpy_sign::verify(&log, &sigs), "edited log must carry a valid signature");
        let names: Vec<_> = zip.file_names().map(String::from).collect();
        assert!(names.contains(&"screenshot.png".to_string()) && names.contains(&"json".to_string()));
    }

    #[test]
    fn edits_survive_renpy_load_rollback() {
        // Ren'Py rolls back to the last checkpoint on load, restoring old values from
        // the rollback log; those must carry the edit too or it's silently undone.
        let raw = std::fs::read("tests/fixtures/renpy_rollback-1-LT1.save").unwrap();
        let mut d = decode(&raw);
        let Content::Tree(p) = &d.content else { panic!() };
        assert_eq!(p.linked_count("/Variables/nScore"), 3, "three history entries hold nScore");
        assert_eq!(p.linked_count("/Variables/nPatience"), 0);
        set(&mut d.content, "/Variables/nScore", Value::from(25));
        set(&mut d.content, "/Variables/nPatience", Value::from(7));
        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::create_dir_all("target/test-out").unwrap();
        std::fs::write("target/test-out/rollback.save", &out).unwrap();
        let again = decode(&out);
        assert!(same_data(&again.content, &d.content));
    }

    #[test]
    fn renpy_persistent_with_signature() {
        use_test_key();
        // Ren'Py 8.1+ persistent: zlib(pickle) followed by signature lines.
        let pickle_bytes = {
            let plain = std::fs::read("tests/fixtures/persistent").unwrap();
            inflate(&plain).unwrap()
        };
        let mut raw = {
            let mut e = ZlibEncoder::new(Vec::new(), Compression::new(3));
            e.write_all(&pickle_bytes).unwrap();
            e.finish().unwrap()
        };
        raw.extend_from_slice(crate::renpy_sign::sign(&pickle_bytes).unwrap().as_bytes());

        let mut d = decode(&raw);
        assert_eq!(d.layers, vec![Layer::RenpyPersistent { signed: true }]);
        set(&mut d.content, "/Variables/gallery_unlocked", Value::from(42));
        let out = encode(&d.layers, &d.content).unwrap();

        let (new_pickle, sig) = inflate_with_rest(&out).unwrap();
        assert!(crate::renpy_sign::verify(&new_pickle, std::str::from_utf8(sig).unwrap()));
        assert_eq!(get(&decode(&out).content, "/Variables/gallery_unlocked"), 42);
    }

    /// Manual check against a sample Ren'Py save and the signing key Ren'Py keeps (read-only):
    ///   set SAVE_EDITOR_REAL_SAVE=<path>; cargo test --release real_renpy_save -- --ignored
    /// Writes the edited copy to target/test-out/real_edit.save; the original is never touched.
    #[test]
    #[ignore]
    fn real_renpy_save() {
        let src = std::env::var("SAVE_EDITOR_REAL_SAVE").expect("set SAVE_EDITOR_REAL_SAVE");
        let raw = std::fs::read(&src).unwrap();
        let mut d = decode(&raw);
        assert!(matches!(d.layers[0], Layer::RenpyZip { signed: true, .. }), "expected a signed Ren'Py save");
        // SAVE_EDITOR_REAL_VARS = "name=value,name=value" (variables of that game to change).
        let vars = std::env::var("SAVE_EDITOR_REAL_VARS").expect("set SAVE_EDITOR_REAL_VARS");
        for (var, v) in vars.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().parse::<i64>().unwrap())) {
            let ptr = format!("/Variables/{var}");
            if let Content::Tree(p) = &d.content {
                eprintln!("{var}: {} -> {v}  (history entries kept in step: {})", get(&d.content, &ptr), p.linked_count(&ptr));
            }
            set(&mut d.content, &ptr, Value::from(v));
        }
        let out = encode(&d.layers, &d.content).unwrap();
        let again = decode(&out);
        assert!(same_layers(&again.layers, &d.layers) && same_data(&again.content, &d.content));
        std::fs::create_dir_all("target/test-out").unwrap();
        std::fs::write("target/test-out/real_edit.save", &out).unwrap();
    }

    /// Manual harness for checking formats against external tools:
    ///   SAVE_EDITOR_TEST_IN=<file> SAVE_EDITOR_TEST_EDITS="<ptr>=<json>;…" SAVE_EDITOR_TEST_OUT=<file>
    ///   [SAVE_EDITOR_TEST_PASSWORD=…] cargo test --release cli_edit -- --ignored --nocapture
    #[test]
    #[ignore]
    fn cli_edit() {
        let input = std::env::var("SAVE_EDITOR_TEST_IN").expect("SAVE_EDITOR_TEST_IN");
        let raw = std::fs::read(&input).unwrap();
        let mut opts = Options::for_path(std::path::Path::new(&input));
        opts.password = std::env::var("SAVE_EDITOR_TEST_PASSWORD").ok();
        let mut d = decode_with(&raw, &opts);
        eprintln!("detected: {}", describe(&d.layers, &d.content));
        if let Some(h) = &d.hint {
            eprintln!("hint: {h}");
        }
        for edit in std::env::var("SAVE_EDITOR_TEST_EDITS").unwrap_or_default().split(';').filter(|s| !s.is_empty()) {
            let (ptr, json) = edit.split_once('=').expect("ptr=json");
            let v: Value = serde_json::from_str(json).expect("json value");
            match &mut d.content {
                Content::Tree(t) => {
                    eprintln!("{ptr}: {:?} -> {v}", t.view.pointer(ptr));
                    t.set(ptr, v).expect("valid value").expect("pointer exists");
                }
                Content::Json { value, .. } => {
                    eprintln!("{ptr}: {:?} -> {v}", value.pointer(ptr));
                    *value.pointer_mut(ptr).expect("pointer exists") = v;
                }
                other => panic!("not editable: {}", other.kind()),
            }
        }
        let out = encode(&d.layers, &d.content).unwrap();
        let check = decode_with(&out, &opts);
        assert!(same_layers(&check.layers, &d.layers) && same_data(&check.content, &d.content), "verification failed");
        if let Ok(p) = std::env::var("SAVE_EDITOR_TEST_OUT") {
            std::fs::write(p, &out).unwrap();
        }
    }

    /// Read-only survey of sample saves: SAVE_EDITOR_SCAN = file listing one path per line.
    /// For each file: detect, re-encode unchanged, and simulate one edit + the save
    /// verification — entirely in memory, nothing is written.
    #[test]
    #[ignore]
    fn scan_real_saves() {
        let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for path in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let Ok(raw) = std::fs::read(path) else { continue };
            let opts = Options::for_path(std::path::Path::new(path));
            let mut d = decode_with(&raw, &opts);
            let kind = describe(&d.layers, &d.content);
            let mut result = String::new();
            if let Content::Tree(t) = &mut d.content {
                // Unchanged save must be accepted by the verification.
                let same = encode(&d.layers, &Content::Tree(t.clone())).map(|b| {
                    let c = decode_with(&b, &opts);
                    same_layers(&c.layers, &d.layers) && same_data(&c.content, &Content::Tree(t.clone()))
                });
                result.push_str(&format!("unchanged-ok={} ", same.unwrap_or(false)));
                // Simulated edit: first editable number +1 (or first text).
                let target = t.editable.keys().filter_map(|p| t.view.pointer(p).map(|v| (p.clone(), v.clone()))).find(|(_, v)| v.is_i64());
                let leaves = t.editable.len();
                let edited = target.map(|(p, v)| t.set(&p, Value::from(v.as_i64().unwrap().saturating_add(1))));
                match edited {
                    Some(Ok(_)) => {
                        let reread = encode(&d.layers, &d.content).map(|b| decode_with(&b, &opts));
                        let ok = reread.as_ref().is_ok_and(|c| same_layers(&c.layers, &d.layers) && same_data(&c.content, &d.content));
                        result.push_str(&format!("edit-ok={ok} ({leaves} leaves)"));
                        if let Err(e) = &reread {
                            result.push_str(&format!(" ERROR {e}"));
                        }
                        if let (false, Ok(Decoded { content: Content::Tree(c), .. }), Content::Tree(t)) = (ok, &reread, &d.content) {
                            let first_diff = t.editable.keys().find(|p| t.view.pointer(p) != c.view.pointer(p));
                            if let Some(p) = first_diff {
                                result.push_str(&format!(" DIFF {p}: {:?} vs reread {:?}", t.view.pointer(p), c.view.pointer(p)));
                            }
                        }
                    }
                    Some(Err(e)) => result.push_str(&format!("edit-refused: {e}")),
                    None => {}
                }
            }
            *kinds.entry(kind.clone()).or_default() += 1;
            eprintln!("{kind:<45} {result:<40} {path}");
        }
        eprintln!("\nSUMMARY:");
        for (k, n) in kinds {
            eprintln!("  {n:>4}  {k}");
        }
    }

    /// A small Godot 3 save has only low bytes and plain letters, which makes it valid text.
    #[test]
    fn a_binary_save_that_is_valid_text_opens() {
        let raw = [&[18, 0, 0, 0, 1, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0][..], b"gold", &[2, 0, 0, 0, 90, 0, 0, 0]].concat();
        let d = decode(&raw);
        let Content::Tree(t) = &d.content else { panic!() };
        assert_eq!(*t.view, serde_json::json!({"gold": 90}));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    }

    #[test]
    fn js_escape_matches_javascript() {
        // Expected values from JavaScript's escape().
        assert_eq!(js_escape("A-z_0.9*@+/"), "A-z_0.9*@+/");
        assert_eq!(js_escape("é ü{}\""), "%E9%20%FC%7B%7D%22");
        assert_eq!(js_escape("日本"), "%u65E5%u672C");
        assert_eq!(js_escape("😀"), "%uD83D%uDE00");
        assert_eq!(js_unescape("%u65E5%u672C%20x").unwrap(), "日本 x");
        let json = r#"{"name":"Ren","gold":10}"#;
        let raw = js_escape(json);
        let d = decode(raw.as_bytes());
        assert_eq!(d.layers, vec![Layer::JsEscape]);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw.as_bytes());
        // And from encodeURIComponent().
        assert_eq!(uri_escape("A-z_0.9*'()~!/ \u{00E9}\u{65E5}"), "A-z_0.9*'()~!%2F%20%C3%A9%E6%97%A5");
        let raw = uri_escape("{\"name\":\"\u{65E5}\u{672C}\",\"gold\":10}");
        let d = decode(raw.as_bytes());
        assert_eq!((d.layers.as_slice(), get_json(&d.content, "/name")), (&[Layer::UriEscape][..], "\u{65E5}\u{672C}".into()));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw.as_bytes());
        assert!(uri_unescape("%E6%97").is_none() && uri_unescape("%u65E5").is_none() && uri_unescape("%4").is_none());
    }

    #[test]
    fn game_specific_wrappers() {
        // Slay the Spire: base64(XOR "key"(JSON)).
        let json = br#"{"gold":99,"name":"IRONCLAD"}"#;
        let sts = STANDARD.encode(super::xor_key(json, b"key"));
        let d = decode(sts.as_bytes());
        assert_eq!(d.layers, vec![Layer::Base64, Layer::XorKey("key".into())]);
        assert_eq!(get_json(&d.content, "/gold"), 99);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), sts.as_bytes());
        // Hollow Knight: .NET string of base64 AES-256-ECB JSON.
        let hk = fmt::crypto::hollow_knight_encrypt(br#"{"playerData":{"geo":1200}}"#);
        let d = decode(&hk);
        assert_eq!(d.layers, vec![Layer::HollowKnight]);
        assert_eq!(get_json(&d.content, "/playerData/geo"), 1200);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), hk);
        // Balatro: raw deflate around a Lua table.
        let lua = b"return {[\"dollars\"]=4,[\"name\"]=\"Red Deck\",}";
        let jkr = compress(flate2::write::DeflateEncoder::new(Vec::new(), Compression::default()), lua).unwrap().finish().unwrap();
        let mut opts = Options::default();
        opts.ext = "jkr".into();
        let d = decode_with(&jkr, &opts);
        assert_eq!(d.layers, vec![Layer::Deflate]);
        assert!(matches!(&d.content, Content::Tree(t) if t.view["dollars"] == 4));
    }

    #[test]
    fn evas_envelope_round_trip() {
        let body = b"GVAS\x03\x00\x00\x00 rest of the save".to_vec();
        let raw = wrap(&Layer::Evas, body.clone()).unwrap();
        assert_eq!(&raw[..8], b"EVAS\x01\x00\x00\x00");
        let opts = Options::default();
        let mut ctx = Ctx { opts: &opts, zip_entries: vec![], hint: None };
        let (layer, inner) = peel(&raw, &mut ctx, &JsonOnce::new(&raw)).unwrap();
        assert_eq!(layer, Layer::Evas);
        assert_eq!(inner, body);
        let mut bad = raw.clone();
        bad[12] ^= 1;
        assert!(!matches!(peel(&bad, &mut ctx, &JsonOnce::new(&bad)), Some((Layer::Evas, _))));
    }

    #[test]
    fn binary_that_decrypts_to_a_fake_stream_is_not_easy_save_3() {
        // Bytes that decrypt with the default password to something that only starts like a
        // zlib or gzip stream: an ordinary binary save that happens to fit the cipher.
        for head in [&[0x78u8, 0x9C][..], &[0x1F, 0x8B, 8, 0][..]] {
            let mut plain = head.to_vec();
            plain.extend((0..2000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
            assert!(!es3_plain(&plain));
            let file = fmt::crypto::es3_encrypt(&plain, fmt::crypto::ES3_DEFAULT_PASSWORD, &[7; 16]).unwrap();
            assert!(!decode(&file).layers.iter().any(|l| matches!(l, Layer::Es3 { .. })), "{head:?}");
        }
        // A real compressed Easy Save 3 file still opens.
        let gz = encode(&[Layer::Gzip], &Content::Json { value: serde_json::json!({"gold": 5}).into(), layout: Layout::Compact }).unwrap();
        assert!(es3_plain(&gz));
    }

    #[test]
    fn new_wrappers_round_trip() {
        let json = br#"{"gold":1500,"name":"Ash"}"#.to_vec();
        for layers in [
            vec![Layer::Zstd],
            vec![Layer::Lz4],
            vec![Layer::Snappy],
            vec![Layer::Xz],
            vec![Layer::Bzip2],
            vec![Layer::Utf16 { big_endian: false, bom: true }],
            vec![Layer::Utf16 { big_endian: true, bom: true }],
            vec![Layer::Utf16 { big_endian: false, bom: false }],
            vec![Layer::Xor(0x5A)],
            vec![Layer::Base64Lines { width: 16, crlf: true }],
            vec![Layer::Es3 { password: "password".into(), iv: vec![3; 16] }],
            vec![Layer::Es3 { password: "password".into(), iv: vec![3; 16] }, Layer::Gzip],
        ] {
            let content = Content::Json { value: serde_json::from_slice::<Value>(&json).unwrap().into(), layout: Layout::Compact };
            let bytes = encode(&layers, &content).unwrap();
            let d = decode(&bytes);
            assert!(same_layers(&d.layers, &layers), "{layers:?} detected as {:?}", d.layers);
            assert!(same_data(&d.content, &content), "{layers:?}");
        }
    }

    #[test]
    fn barotrauma_bundle_and_palworld() {
        // Bundle: a gzipped "submarine" plus an XML game session, inside gzip.
        let files = Arc::new(vec![
            ("Sub.sub".to_string(), gz(b"<Submarine/>")),
            ("gamesession.xml".to_string(), b"<Gamesession money=\"100\"/>".to_vec()),
        ]);
        let layers = vec![Layer::Gzip, Layer::FileBundle { files: files.clone(), name: "gamesession.xml".into() }];
        let raw = encode(&layers, &Content::Text("<Gamesession money=\"100\"/>".into())).unwrap();
        let mut d = decode(&raw);
        assert!(same_layers(&d.layers, &layers), "{:?}", d.layers);
        assert_eq!(d.zip_entries, vec!["Sub.sub".to_string(), "gamesession.xml".to_string()]);
        let Content::Tree(t) = &mut d.content else { panic!("expected XML, got {}", d.content.kind()) };
        t.set("/Gamesession/@money", Value::from(99999)).unwrap();
        let again = decode(&encode(&d.layers, &d.content).unwrap());
        let Content::Tree(t2) = &again.content else { panic!() };
        assert_eq!(t2.view.pointer("/Gamesession/@money").unwrap(), 99999);
        // The other file in the bundle is untouched.
        let Layer::FileBundle { files: f2, .. } = &again.layers[1] else { panic!() };
        assert_eq!(f2[0], files[0]);

        // Palworld PlZ (single and double zlib) around arbitrary data.
        for double in [false, true] {
            let content = Content::Binary(b"GVAS-ish payload bytes \x00\x01\x02".to_vec());
            let raw = encode(&[Layer::Palworld { double }], &content).unwrap();
            let d = decode(&raw);
            assert_eq!(d.layers, vec![Layer::Palworld { double }]);
            assert!(same_data(&d.content, &content));
        }
    }

    #[test]
    fn a_huge_size_in_a_palworld_header_does_not_reserve_gigabytes() {
        // Data that doesn't pack, so the old allowance (1032 times the input) is far over the bound.
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let noise: Vec<u8> = (0..64 << 10).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
        let content = Content::Binary(noise);
        for double in [false, true] {
            let mut raw = encode(&[Layer::Palworld { double }], &content).unwrap();
            for size in [[0xFE, 0xFF, 0xFF, 0xFF], [0, 0, 0, 0x80]] {
                raw[0..4].copy_from_slice(&size);
                let (d, peak) = crate::alloc_count::peak(|| decode(&raw));
                assert!(peak < 32 << 20, "{peak} bytes held for a {} byte file", raw.len());
                assert!(!matches!(d.layers.first(), Some(Layer::Palworld { .. })), "a wrong size is not accepted");
            }
        }
    }

    #[test]
    fn sized_zlib_round_trip() {
        let content = Content::Binary(b"GVAS some unreal save bytes".repeat(20));
        let raw = encode(&[Layer::SizedZlib], &content).unwrap();
        assert_eq!(&raw[..4], &[12, 0, 0, 0]);
        let d = decode(&raw);
        assert_eq!(d.layers, vec![Layer::SizedZlib]);
        assert!(same_data(&d.content, &content));
    }

    #[test]
    fn godot_encrypted_needs_password() {
        let info = crate::fmt::crypto::GodotEnc { password: "hunter2".into(), iv: Some(vec![1; 16]), mode: 1 };
        let bytes = encode(&[Layer::GodotEnc(info)], &Content::Json { value: serde_json::json!({"hp": 5}).into(), layout: Layout::Compact }).unwrap();
        let locked = decode(&bytes);
        assert!(matches!(locked.content, Content::Binary(_)));
        assert!(locked.hint.unwrap().contains("password"));
        let opts = Options { password: Some("hunter2".into()), ..Default::default() };
        let open = decode_with(&bytes, &opts);
        assert!(matches!(open.layers[0], Layer::GodotEnc(_)));
        assert_eq!(get_json(&open.content, "/hp"), 5);
    }

    fn get_json(c: &Content, ptr: &str) -> Value {
        match c {
            Content::Json { value, .. } => value.pointer(ptr).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    /// A Paradox `SAV…` archive: binary metadata after the header line, then a zip whose
    /// `gamestate` starts with the same metadata. An edit inside the metadata reaches both.
    #[test]
    fn pdx_sav_archive_round_trip() {
        use zip::write::SimpleFileOptions;
        let id = |n: u16| n.to_le_bytes().to_vec();
        let text = |t: &str| [id(0x000f), (t.len() as u16).to_le_bytes().to_vec(), t.as_bytes().to_vec()].concat();
        let meta = [id(0x3155), id(1), id(3), id(0x058f), id(1), id(0x000c), 9i32.to_le_bytes().to_vec(), id(0x001c), id(1), text("Ada"), id(4)].concat();
        let state = [meta.clone(), id(0x7000), id(1), id(0x0167), 250_000i64.to_le_bytes().to_vec()].concat();
        let mut file = format!("SAV0103aabbccdd{:08x}\n", meta.len()).into_bytes();
        file.extend(&meta);
        let zip_at = file.len();
        let mut start = Cursor::new(file);
        start.set_position(zip_at as u64);
        let mut w = zip::ZipWriter::new(start);
        w.start_file("gamestate", SimpleFileOptions::default()).unwrap();
        w.write_all(&state).unwrap();
        let raw = w.finish().unwrap().into_inner();

        let d = decode_with(&raw, &Options { ext: "ck3".into(), ..Options::default() });
        assert!(matches!(&d.layers[0], Layer::PdxSav { zip_at: z, .. } if *z == zip_at));
        let Content::Tree(mut doc) = d.content else { panic!("not a tree") };
        assert_eq!(doc.kind_name, "Crusader Kings III save (binary)");
        assert_eq!(doc.view["0x7000"], 2.5);
        assert_eq!(encode(&d.layers, &Content::Tree(doc.clone())).map(|b| decode(&b).content.to_bytes().unwrap()).unwrap(), state);
        doc.set("/0x7000", serde_json::json!(7.25)).unwrap();
        doc.set("/meta_data/0x001c", serde_json::json!("Adelaide")).unwrap();
        let out = encode(&d.layers, &Content::Tree(doc)).unwrap();
        let h = fmt::pdxbin::SavHeader::read(&out).unwrap();
        assert_eq!(h.meta_len, meta.len() + 5);
        let back = decode_with(&out, &Options { ext: "ck3".into(), ..Options::default() });
        let Content::Tree(doc) = back.content else { panic!("not a tree") };
        assert_eq!(doc.view["0x7000"], 7.25);
        assert_eq!(doc.view["meta_data"]["0x001c"], "Adelaide");
        // The copy after the header line is the start of the new game state.
        let state = doc.to_bytes().unwrap();
        assert_eq!(&out[h.len..h.len + h.meta_len], &state[..h.meta_len]);
        assert_eq!(&out[h.len + h.meta_len..h.len + h.meta_len + 4], b"PK\x03\x04");
    }

    #[test]
    fn the_fall_opens_the_area_the_party_is_in() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, len) in [("info", 9), ("preview.png", 9), ("act_mission", 50), ("old_mission", 90_000)] {
            w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(&vec![b'x'; len]).unwrap();
        }
        let zip = w.finish().unwrap().into_inner();
        assert_eq!(generic_unzip(&zip, &mut Ctx { opts: &Options::default(), zip_entries: vec![], hint: None }).unwrap().1.len(), 50);
    }

    #[test]
    fn generic_zip_picks_editable_entry() {
        use zip::write::SimpleFileOptions;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("thumb.png", SimpleFileOptions::default()).unwrap();
        w.write_all(&[0x89, b'P', b'N', b'G', 0, 1, 2, 3, 250, 251]).unwrap();
        w.start_file("save.json", SimpleFileOptions::default()).unwrap();
        w.write_all(br#"{"gold":5}"#).unwrap();
        let raw = w.finish().unwrap().into_inner();
        let mut d = decode(&raw);
        assert!(matches!(&d.layers[0], Layer::ZipEntry { name, .. } if name == "save.json"));
        assert_eq!(d.zip_entries.len(), 2);
        if let Content::Json { value, .. } = &mut d.content {
            value["gold"] = Value::from(77);
        }
        let out = encode(&d.layers, &d.content).unwrap();
        let again = decode(&out);
        assert_eq!(get_json(&again.content, "/gold"), 77);
        let mut z = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut png = Vec::new();
        z.by_name("thumb.png").unwrap().read_to_end(&mut png).unwrap();
        assert_eq!(png[..4], [0x89, b'P', b'N', b'G'], "other entries kept");
    }

    #[test]
    fn generic_zip_reads_back_from_the_opened_entry() {
        use zip::write::SimpleFileOptions;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("a.json", SimpleFileOptions::default()).unwrap();
        w.write_all(br#"{"gold":123456789,"name":"long enough"}"#).unwrap();
        w.start_file("b.json", SimpleFileOptions::default()).unwrap();
        w.write_all(br#"{"gold":5,"name":"short"}"#).unwrap();
        let raw = w.finish().unwrap().into_inner();
        let opts = Options::default();
        let mut d = decode_with(&raw, &opts);
        assert!(matches!(&d.layers[0], Layer::ZipEntry { name, .. } if name == "a.json"), "the bigger entry opens");
        if let Content::Json { value, .. } = &mut d.content {
            value["gold"] = Value::from(1);
            value["name"] = Value::from("");
        }
        let out = encode(&d.layers, &d.content).unwrap();
        // a.json is now the smaller entry: picked again by size, b.json would open.
        assert!(matches!(&decode_with(&out, &opts).layers[0], Layer::ZipEntry { name, .. } if name == "b.json"));
        let again = decode_with(&out, &opts.pinned(&d.layers));
        assert!(matches!(&again.layers[0], Layer::ZipEntry { name, .. } if name == "a.json"));
        assert!(verified(&again.content, &d.content));
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn gzip_with_trailing_data_is_not_unwrapped() {
        // Unwrapping would silently drop the trailing checksum on re-save.
        let mut raw = gz(br#"{"gold":1}"#);
        raw.extend_from_slice(b"CHECKSUM");
        let d = decode(&raw);
        assert!(d.layers.is_empty(), "got layers {:?}", d.layers);
        assert!(matches!(d.content, Content::Binary(ref b) if *b == raw));
    }

    #[test]
    fn multi_member_gzip_is_not_unwrapped() {
        let mut raw = gz(br#"{"a":1}"#);
        raw.extend(gz(br#"{"b":2}"#));
        let d = decode(&raw);
        assert!(d.layers.is_empty());
        assert!(matches!(d.content, Content::Binary(_)));
    }

    #[test]
    fn zlib_with_trailing_data_is_not_unwrapped() {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
        e.write_all(br#"{"gold":1}"#).unwrap();
        let mut raw = e.finish().unwrap();
        raw.extend_from_slice(&[0, 0, 0, 0]);
        assert!(decode(&raw).layers.is_empty());
    }

    #[test]
    fn verification_accepts_text_that_became_json() {
        // Editing a text file into valid JSON changes how it's detected; the bytes still match.
        let edited = Content::Text("{\"a\":1}".into());
        let reread = decode(&encode(&[], &edited).unwrap());
        assert!(matches!(reread.content, Content::Json { .. }));
        assert!(same_data(&reread.content, &edited));
    }

    #[test]
    fn binary_stays_binary() {
        let d = decode(&[0u8, 1, 2, 255, 0, 7]);
        assert!(d.layers.is_empty());
        assert!(matches!(d.content, Content::Binary(_)));
    }

    #[test]
    fn text_stays_text() {
        let d = decode(b"[Player]\ngold=100\n");
        assert!(matches!(d.content, Content::Text(_)));
    }

    #[test]
    fn empty_and_damaged_files_say_why() {
        crate::i18n::set(Some("en"));
        let opts = |name: &str| Options::for_path(std::path::Path::new(name));
        let empty = decode_with(&[], &opts("slot1.sav"));
        assert!(empty.hint.is_some_and(|h| h.contains("0 bytes")));
        let cut = decode_with(b"{\"gold\": 12,\n \"name\": \"x\"", &opts("save.json"));
        assert!(matches!(cut.content, Content::Text(_)));
        assert!(cut.hint.is_some_and(|h| h.contains("line 2")));
        // Plain text that was never meant to be JSON gets no such note.
        assert!(decode_with(b"[Player]\ngold=100\n", &opts("save.ini")).hint.is_none());
        assert!(decode_with(b"{\"gold\": 12}", &opts("save.json")).hint.is_none());
    }

    #[test]
    fn old_terraria_files_say_how_to_update_them() {
        crate::i18n::set(Some("en"));
        let file = |version: i32, kind: u8| {
            let mut d = version.to_le_bytes().to_vec();
            d.extend(b"relogic");
            d.push(kind);
            d.extend([0x5a; 120]);
            d
        };
        let opts = Options::for_path(std::path::Path::new("Builder.wld"));
        let world = decode_with(&file(192, 2), &opts);
        assert!(matches!(world.content, Content::Binary(_)));
        assert!(world.hint.is_some_and(|h| h.contains("world") && h.contains("192")));
        assert!(fmt::terraria::old_version_hint(&file(194, 3)).is_some_and(|h| h.contains("player") && h.contains("194")));
        assert!(fmt::terraria::old_version_hint(&file(279, 3)).is_none(), "1.4 files open on the screen");
        assert!(fmt::terraria::old_version_hint(&file(230, 2)).is_none());
        assert!(fmt::terraria::old_version_hint(&file(192, 7)).is_none());
    }
}

/// Other files a game checks against a save, rewritten to match `bytes` once the save has
/// been written: Persona 4 Golden keeps the save's MD5 in `dataNNNN.binslot` (0x18–0x27).
pub fn companion_files(path: &std::path::Path, bytes: &[u8]) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = vec![];
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bin")) {
        let found = ["binslot", "BINslot", "BINSLOT"].iter().map(|e| path.with_extension(e)).find(|p| p.exists());
        let slot = found.unwrap_or_else(|| path.with_extension("binslot"));
        if let Ok(mut s) = std::fs::read(&slot) {
            if s.len() >= 0x28 && s.starts_with(b"SAVE") {
                use md5::Digest;
                let sum = md5::Md5::digest(bytes);
                if s[0x18..0x28] != sum[..] {
                    s[0x18..0x28].copy_from_slice(&sum);
                    out.push((slot, s));
                }
            }
        }
    }
    // Hyperdimension Neptunia Re;Birth1: dataNNNN.savslot beside dataNNNN.sav holds the MD5.
    out.extend(fmt::neptunia::companions(path, bytes));
    // Neverwinter Nights: player.bic beside a module save holds the same player.
    out.extend(fmt::nwn::companions(path, bytes));
    // LEGO Star Wars (2005): CODE.BIN beside LSW.BIN holds the stud count.
    out.extend(fmt::lego_classic::companions(path, bytes));
    // Warhammer 40,000: Mechanicus: SaveState.sav holds the CRC-32 of Meta.sav.
    out.extend(fmt::mechanicus::companions(path, bytes));
    // Alien Shooter: Vengeance: NN_hashcmpgn.cfg beside NN.cfg holds its CRC-32.
    out.extend(fmt::alien_shooter::companions(path, bytes));
    // No Man's Sky: mf_saveN.hg beside saveN.hg holds the unpacked size.
    out.extend(fmt::nms::companions(path, bytes));
    // Fable III: *_checksumsave.bin beside the hero file holds the size of the whole save.
    out.extend(fmt::fable3::companions(path, bytes));
    // Stardew Valley: SaveGameInfo beside the farm save is the Load menu's summary.
    out.extend(fmt::xml::info::companions(path, bytes));
    out
}


#[cfg(test)]
mod copeck_tests {
    #[test]
    fn a_grown_file_moves_after_the_last() {
        let mut pack = vec![0u8; 0x60000];
        pack[..6].copy_from_slice(b"COPECK");
        let mut entry = |p: usize, at: u32, size: u32, name: &str, data: &[u8]| {
            pack[p..p + 4].copy_from_slice(&at.to_le_bytes());
            pack[p + 4..p + 8].copy_from_slice(&size.to_le_bytes());
            pack[p + 0x15..p + 0x15 + name.len()].copy_from_slice(name.as_bytes());
            pack[at as usize..at as usize + data.len()].copy_from_slice(data);
        };
        entry(0x10, 0x50000, 4, "A.SAV", b"abcd");
        entry(0xB0, 0x50010, 3, "B.BIN", b"xyz");
        let files = super::copeck_entries(&pack).unwrap();
        assert_eq!(files.len(), 2);
        let out = super::copeck_put(&pack, 0x10, b"longer data").unwrap();
        let again = super::copeck_entries(&out).unwrap();
        assert_eq!((again[0].2, again[0].3), (0x50020, 11));
        assert_eq!(&out[0x50020..0x5002B], b"longer data");
        assert_eq!(&out[0x50010..0x50013], b"xyz");
        let small = super::copeck_put(&pack, 0x10, b"ab").unwrap();
        assert_eq!(super::copeck_entries(&small).unwrap()[0].3, 2);
    }
}

#[cfg(test)]
mod civ5_tests {
    use super::*;

    /// A synthetic save whose game data packs to more than one 64 KiB chunk.
    #[test]
    fn chunked_game_data_round_trips() {
        let mut plain = Vec::new();
        let mut x = 12345u32;
        for i in 0..400_000u32 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            plain.push(if i % 3 == 0 { (x >> 24) as u8 } else { (i % 7) as u8 });
        }
        let mut header = b"CIV5\x08\x00\x00\x00".to_vec();
        header.extend(b"\x0B\x00\x00\x00HANDICAP_KING".iter());
        let layer = Layer::Civ5 { chunked: true, trailer: Arc::new(b"\x01\x00\x00\x00tail".to_vec()) };
        let both = fmt::civ5::join(&header, &plain);
        let file = wrap(&layer, both.clone()).unwrap();
        assert!(file.starts_with(&header));
        assert!(file.len() > header.len() + 2 * CIV5_CHUNK, "needs several chunks");
        let opts = Options::default();
        let mut ctx = Ctx { opts: &opts, zip_entries: vec![], hint: None };
        let (back, data) = peel_civ5(&file, &mut ctx).unwrap();
        assert_eq!(data, both);
        let Layer::Civ5 { chunked, trailer } = &back else { panic!() };
        assert!(*chunked);
        assert_eq!(trailer.as_slice(), b"\x01\x00\x00\x00tail");
        assert_eq!(wrap(&back, data).unwrap(), file);
    }

    #[test]
    fn cloverpit_key_is_the_derived_password() {
        let p = b"uoiyiuh_+=-5216gh;lj??!/345";
        let k: Vec<u8> = (0..p.len()).map(|i| p[(i + p[i] as usize % p.len()) % p.len()] ^ p[i]).collect();
        assert!(super::KNOWN_XOR_KEYS.iter().any(|(g, key)| *g == "CloverPit" && key.as_bytes() == k));
    }

}

#[cfg(test)]
mod gzip_name_tests {
    use super::*;

    #[test]
    fn ocs_gzip_json_opens_by_name() {
        use std::io::Write;
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(br#"{"Name":"Test","Level":5}"#).unwrap();
        let gz = z.finish().unwrap();
        let d = decode_with(&gz, &Options::for_path(std::path::Path::new("player.ocs")));
        assert!(matches!(d.content, Content::Json { .. }), "{}", describe(&d.layers, &d.content));
    }
}

#[cfg(test)]
mod speed_tests {
    use super::*;

    /// Unrelated data of a megabyte must be turned down quickly: a reader that does worse than
    /// linear work, or slow work on the whole file, before saying no makes every save slow to
    /// open. The bound is many times what a debug build takes (about a quarter of a second each
    /// when this was written), so only such a reader trips it.
    #[test]
    fn stellaris_meta_follows_the_save_name() {
        let meta = b"version=\"v4.6.0\"\nname=\"Old Empire\"\ndate=\"2200.01.01\"\n";
        let state = b"version=\"v4.6.0\"\nname=\"New Empire\"\ndate=\"2200.01.01\"\nplayer={ }\n";
        assert_eq!(pdx_meta_named(meta, state).unwrap(), b"version=\"v4.6.0\"\nname=\"New Empire\"\ndate=\"2200.01.01\"\n");
        assert!(pdx_meta_named(state, state).is_none());
        // Through the archive: the meta entry is rewritten with the game state.
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, d) in [("meta", &meta[..]), ("gamestate", &b"version=\"v4.6.0\"\nname=\"Old Empire\"\n"[..])] {
            w.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(d).unwrap();
        }
        let zip = w.finish().unwrap().into_inner();
        let out = zip_entry_close(&zip, "gamestate", state).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut m = Vec::new();
        z.by_name("meta").unwrap().read_to_end(&mut m).unwrap();
        assert!(m.windows(17).any(|w| w == b"name=\"New Empire\""));
    }

    #[test]
    fn unrelated_data_is_turned_down_quickly() {
        const LEN: usize = 1 << 20;
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let random: Vec<u8> = (0..LEN)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        let mut json = String::from("{\"items\":[");
        let mut text = String::new();
        for i in 0.. {
            if json.len() >= LEN && text.len() >= LEN {
                break;
            }
            json.push_str(&format!("{{\"id\":{i},\"name\":\"item {i}\",\"count\":{},\"ratio\":{}.25}},", i * 7 % 1000, i % 13));
            text.push_str(&format!("line {i}: a plain sentence with a number {} in it\n", i * 31));
        }
        json.push_str("null]}");
        let cases: [(&str, Vec<u8>); 5] = [
            ("random", random.clone()),
            ("random, odd length", random[..LEN - 7].to_vec()),
            ("zeros", vec![0u8; LEN]),
            ("JSON", json.into_bytes()),
            ("text", text.into_bytes()),
        ];
        for (name, data) in &cases {
            for file in ["slot1.sav", "data.json"] {
                let t = std::time::Instant::now();
                let d = decode_with(data, &Options::for_path(std::path::Path::new(file)));
                let took = t.elapsed();
                assert!(took.as_secs_f64() < 5.0, "{name} as {file}: {took:?} ({})", describe(&d.layers, &d.content));
            }
        }
    }
}

#[cfg(test)]
mod download_only_tests {
    use super::*;

    #[test]
    fn says_which_saves_need_the_download() {
        let note = |b: &[u8]| download_only(&Content::Binary(b.to_vec()));
        assert!(note(b"SQLite format 3\0rest").is_some());
        assert!(note(b"\0\xbf\0\0\0\x20TCSO\0\x04\0\0\0\0\0").is_some());
        assert!(note(&[1, 2, 3, 4]).is_none());
    }
}

#[cfg(test)]
mod second_look_tests {
    use super::*;

    fn data(n: u32) -> Vec<u8> {
        (0..n).flat_map(|i| (i.wrapping_mul(2_654_435_761) >> 9).to_le_bytes()).collect()
    }

    fn unchanged(raw: &[u8]) -> Decoded {
        let d = decode(raw);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
        d
    }

    #[test]
    fn checksums_over_checksums_are_kept_right() {
        // An MD5 of the data, and a CRC-32 over both.
        let make = |body: &[u8]| {
            let mut inner = <md5::Md5 as md5::Digest>::digest(body).to_vec();
            inner.extend(body);
            let mut out = flate2::Crc::new();
            out.update(&inner);
            [&out.sum().to_le_bytes()[..], &inner].concat()
        };
        let mut body = data(500);
        let d = unchanged(&make(&body));
        assert_eq!(d.layers.iter().filter(|l| matches!(l, Layer::Sum(_))).count(), 2);
        let Content::Binary(mut b) = d.content else { panic!("not binary") };
        b[20 + 100] ^= 0x11;
        body[100] ^= 0x11;
        assert_eq!(encode(&d.layers, &Content::Binary(b)).unwrap(), make(&body));
    }

    #[test]
    fn base64_text_is_unpacked_also_after_a_prefix() {
        let b64 = |d: &[u8]| base64::engine::general_purpose::STANDARD.encode(d);
        let d = unchanged(b64(&data(300)).as_bytes());
        assert!(matches!((&d.layers[..], &d.content), ([Layer::Base64Text { .. }], Content::Binary(b)) if *b == data(300)));
        let json = format!("{{\"gold\":250,\"note\":\"{}\"}}", "x".repeat(90));
        let d = unchanged(format!("v2|{}", b64(json.as_bytes())).as_bytes());
        assert!(matches!((&d.layers[..], &d.content), ([Layer::Base64Text { .. }], Content::Json { .. })));
    }

    #[test]
    fn exit_the_gungeon_keeps_its_bare_references() {
        let json = "{\r\n\"$id\": 9,\r\n\"m_metaCurrency\": 12,\r\n\"comparer\": $iref:9\r\n}";
        let make = |s: &str| [b"version: 0\n".to_vec(), xor_key(s.as_bytes(), GUNGEON_KEY.as_bytes())].concat();
        let d = unchanged(&make(json));
        let Content::Json { value, .. } = &d.content else { panic!("not JSON") };
        assert_eq!(value["comparer"], "$iref:9");
        let mut wrong = value.clone();
        wrong["comparer"] = "$iref:8".into();
        let mut inside = value.clone();
        inside["m_metaCurrency"] = "about $iref:9".into();
        let Content::Json { layout, .. } = &d.content else { panic!("not JSON") };
        for value in [wrong, inside] {
            assert!(encode(&d.layers, &Content::Json { value, layout: layout.clone() }).is_err());
        }
        // A text that already looks like a quoted reference can't be told apart afterwards.
        let odd = json.replace("12", "\"$iref:4\"");
        assert!(!matches!(decode(&make(&odd)).content, Content::Json { .. }));
    }

    #[test]
    fn json_behind_a_header_or_a_key_opens_by_name() {
        let json = format!("{{\"gold\":250,\"names\":[{}\"end\"]}}", "\"Harbor\",\"Lamp\",".repeat(40));
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(json.as_bytes()).unwrap();
        let z = z.finish().unwrap();
        let file = [b"SAV1", &(json.len() as u32).to_le_bytes()[..], &(z.len() as u32).to_le_bytes(), &z].concat();
        let d = unchanged(&file);
        assert!(matches!((&d.layers[..], &d.content), ([Layer::Packed(_)], Content::Json { .. })));
        let hidden: Vec<u8> = json.bytes().zip(b"lantern".iter().cycle()).map(|(b, k)| b ^ k).collect();
        let d = unchanged(&hidden);
        assert!(matches!((&d.layers[..], &d.content), ([Layer::XorFound(_)], Content::Json { .. })));
    }

    #[test]
    fn a_picture_is_named_as_one() {
        let d = decode(&[b"\x89PNG\r\n\x1a\n", &data(50)[..]].concat());
        assert!(d.hint.is_some_and(|h| h.contains("PNG")));
    }

    #[test]
    fn clicker_heroes_saves_keep_their_packing() {
        let json = br#"{"heroSouls":"12","rubies":3}"#;
        for zlib in [false, true] {
            let raw = wrap(&Layer::ClickerHeroes(zlib), json.to_vec()).unwrap();
            assert!(raw.starts_with(CLICKER_KEYS[usize::from(zlib)].as_bytes()));
            let d = decode(&raw);
            assert!(matches!((&d.layers[..], &d.content), ([Layer::ClickerHeroes(z)], Content::Json { .. }) if *z == zlib));
            assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
        }
    }
}
