//! Shooters and adventures on the first two Unreal engines, whose saves are the running map as an
//! Unreal package (see `unreal_package`): the player is an object with its values as properties,
//! and what the player carries are objects that name the player as their owner. A value at the
//! game's default is not in the file, so it isn't shown either.
//!
//! Clive Barker's Undying packs what follows the 64 bytes of the header in blocks, each after a
//! mark, its packed size and its unpacked size.

use crate::i18n::tx;
use super::fields::{Builder, Checksum, Kind, is_open, OPEN};
use super::unreal_package::{cidx, get, u32_at, Pkg, Prop, COMMANDO, MAGIC};
use crate::tree::TreeDoc;
use std::io::Read;
use std::ops::RangeInclusive;
use super::zlib::zlib;

/// The highest value: a number, or another property of the same object.
#[derive(Clone, Copy)]
enum Most {
    Is(i64),
    /// The number stands for the property when the save leaves it out.
    In(&'static str, i64),
    /// The number, or what the save holds when that is higher.
    OrHeld(i64),
}
use Most::{In, Is, OrHeld};

struct Game {
    kind: &'static str,
    versions: RangeInclusive<u16>,
    player: &'static [&'static str],
    /// Label, property, lowest and highest value.
    values: &'static [(&'static str, &'static str, i64, Most)],
    /// Group, label, class, property and highest value.
    carried: &'static [(&'static str, &'static str, &'static str, &'static str, Most)],
    /// Whether what is carried names its owner. Otherwise there is one of each class.
    owned: bool,
}

const AMMO: &str = "AmmoAmount";
/// The items beyond the first.
const COPIES: &str = "NumCopies";
/// How often a ter'angreal can still be used.
const CHARGES: &str = "CurCharges";

const GAMES: [Game; 15] = [
    Game {
        kind: "Deep Space Nine: The Fallen save",
        versions: 73..=73,
        player: &[
            "DS9_Sisko", "DS9_SiskoES", "DS9_SiskoEVA", "DS9_Kira", "DS9_KiraES", "DS9_KiraEVA", "DS9_KiraCard", "DS9_KiraBeaten",
            "DS9_Worf", "DS9_WorfES", "DS9_WorfEVA", "DS9_WorfBeaten",
        ],
        values: &[("Health", "Health", 1, Is(100))],
        carried: &[
            ("Ammo", tx("Phaser rifle"), "DS9_FederationPhaserRifleAmmo", AMMO, Is(OPEN)),
            ("Ammo", tx("Cardassian disruptor"), "DS9_CardDisruptorAmmo", AMMO, Is(OPEN)),
            ("Ammo", tx("EM pulse rifle"), "DS9_EMPulseRifleAmmo", AMMO, Is(OPEN)),
            ("Ammo", tx("Plasma thrower"), "DS9_PlasmaThrowerAmmo", AMMO, Is(OPEN)),
            ("Ammo", tx("Photon grenades"), "DS9_FederationPhotonGrenadeAmmo", AMMO, Is(OPEN)),
            ("Ammo", tx("Phaser mines"), "DS9_FederationPhaserMineDummyAmmo", AMMO, Is(OPEN)),
            ("Items", tx("Red hyposprays"), "DS9_HypoSprayRed", COPIES, Is(3)),
            ("Items", tx("Yellow hyposprays"), "DS9_HypoSprayYellow", COPIES, Is(3)),
            ("Items", tx("Bajoran hyposprays"), "DS9_BajoranHypoSpray", COPIES, Is(3)),
            ("Items", tx("Cardassian hyposprays"), "DS9_CardassianHypoSpray", COPIES, Is(3)),
            ("Items", tx("Jem'Hadar hyposprays"), "DS9_JemHadarHypoSpray", COPIES, Is(3)),
        ],
        owned: true,
    },
    Game {
        kind: "The Wheel of Time save",
        versions: 61..=69,
        player: &["AesSedai"],
        values: &[("Health", "Health", 1, Is(100))],
        carried: &[
            ("Items", tx("Dart"), "AngrealInvDart", CHARGES, Is(100)),
            ("Items", "Fireball", "AngrealInvFireball", CHARGES, Is(35)),
            ("Items", tx("Seeker"), "AngrealInvSeeker", CHARGES, Is(20)),
            ("Items", tx("Lightning"), "AngrealInvLightning", CHARGES, Is(30)),
            ("Items", "Decay", "AngrealInvDecay", CHARGES, Is(10)),
            ("Items", tx("Balefire"), "AngrealInvBalefire", CHARGES, Is(10)),
            ("Items", tx("Explosive ward"), "AngrealInvExpWard", CHARGES, Is(25)),
            ("Items", tx("Earth tremor"), "AngrealInvEarthTremor", CHARGES, Is(10)),
            ("Items", tx("Whirlwind"), "AngrealInvWhirlwind", CHARGES, Is(40)),
            ("Items", tx("Ice"), "AngrealInvIce", CHARGES, Is(10)),
            ("Items", tx("Heal"), "AngrealInvHeal", CHARGES, Is(10)),
            ("Items", "Shield", "AngrealInvShield", CHARGES, Is(10)),
            ("Items", tx("Fire shield"), "AngrealInvFireShield", CHARGES, Is(10)),
            ("Items", "Reflect", "AngrealInvReflect", CHARGES, Is(5)),
            ("Items", tx("Remove curse"), "AngrealInvRemoveCurse", CHARGES, Is(10)),
            ("Items", tx("Swap places"), "AngrealInvSwapPlaces", CHARGES, Is(10)),
            ("Items", tx("Levitate"), "AngrealInvLevitate", CHARGES, Is(50)),
        ],
        owned: true,
    },
    Game {
        kind: "Land of the Dead: Road to Fiddler's Green save",
        versions: 126..=126,
        player: &["JackSlade"],
        values: &[],
        carried: &[
            ("Ammo", tx("Glock"), "GlockAmmunition", AMMO, Is(36)),
            ("Ammo", "Revolver", "RevolverAmmunition", AMMO, Is(30)),
            ("Ammo", "Shotgun", "ShotGunAmmunition", AMMO, Is(30)),
            ("Ammo", "Hunting rifle", "RifleAmmunition", AMMO, Is(60)),
            ("Ammo", "Sniper rifle", "SniperAmmunition", AMMO, Is(100)),
            ("Ammo", "M16", "M16Ammunition", AMMO, Is(77)),
            ("Ammo", "Grenades", "GrenadeAmmunition", AMMO, Is(4)),
            ("Ammo", "Molotov cocktails", "MolotovAmmunition", AMMO, Is(10)),
        ],
        owned: true,
    },
    Game {
        kind: "Unreal save",
        versions: 61..=69,
        player: &["MaleOne", "MaleTwo", "MaleThree", "FemaleOne", "FemaleTwo"],
        values: &[("Health", "Health", 1, Is(200))],
        carried: &[
            ("Ammo", tx("Dispersion Pistol"), "DefaultAmmo", AMMO, In("MaxAmmo", 50)),
            ("Ammo", tx("Automag and minigun"), "ShellBox", AMMO, Is(200)),
            ("Ammo", tx("Stinger"), "StingerAmmo", AMMO, Is(200)),
            ("Ammo", "ASMD", "ASMDAmmo", AMMO, Is(50)),
            ("Ammo", tx("Eightball Gun"), "RocketCan", AMMO, Is(48)),
            ("Ammo", tx("Flak Cannon"), "FlakBox", AMMO, Is(50)),
            ("Ammo", tx("Razorjack"), "RazorAmmo", AMMO, Is(75)),
            ("Ammo", tx("GES Bio Rifle"), "Sludge", AMMO, Is(100)),
            ("Ammo", "Rifle", "RifleAmmo", AMMO, Is(50)),
            ("Items", "Flares", "Flare", COPIES, Is(40)),
            ("Items", tx("Nali seeds"), "Seeds", COPIES, Is(5)),
        ],
        owned: true,
    },
    Game {
        kind: "Unreal II save",
        versions: 100..=119,
        player: &["U2PlayerSP"],
        values: &[("Health", "Health", 1, In("InitialHealth", 100))],
        carried: &[
            ("Player", "Shield", "PowerSuitMedium", "Power", In("MaxPower", 0)),
            ("Ammo", "Assault rifle", "ammoInvAssaultRifle", AMMO, Is(500)),
            ("Ammo", "Shotgun", "ammoInvShotgun", AMMO, Is(64)),
            ("Ammo", tx("Magnum pistol"), "AmmoInvPistol", AMMO, Is(45)),
            ("Ammo", tx("Energy rifle"), "ammoInvEnergyRifle", AMMO, Is(320)),
            ("Ammo", tx("Flamethrower"), "ammoInvFlamethrower", AMMO, Is(OPEN)),
            ("Ammo", tx("Laser rifle"), "ammoInvLaserRifle", AMMO, Is(250)),
            ("Ammo", tx("Leech gun"), "ammoInvLeechGun", AMMO, Is(90)),
            ("Ammo", "Rocket launcher", "ammoInvRocketLauncher", AMMO, Is(25)),
            ("Ammo", "Sniper rifle", "ammoInvSniperRifle", AMMO, Is(50)),
            ("Ammo", tx("Fragmentation grenades"), "AmmoInvGrenadeFragment", AMMO, Is(25)),
            ("Ammo", tx("Incendiary grenades"), "AmmoInvGrenadeIncendiary", AMMO, Is(25)),
            ("Ammo", tx("EMP grenades"), "AmmoInvGrenadeEMP", AMMO, Is(25)),
            ("Ammo", tx("Concussion grenades"), "AmmoInvGrenadeConcussion", AMMO, Is(20)),
            ("Ammo", tx("Smoke grenades"), "AmmoInvGrenadeSmoke", AMMO, Is(20)),
            ("Ammo", tx("Toxic grenades"), "AmmoInvGrenadeToxic", AMMO, Is(15)),
        ],
        owned: true,
    },
    Game {
        kind: "Rune save",
        versions: 61..=69,
        player: &["Ragnar", "SarkRagnar"],
        values: &[("Health", "Health", 1, In("MaxHealth", 100)), ("Rune power", "RunePower", 0, In("MaxPower", 100))],
        carried: &[],
        owned: true,
    },
    Game {
        kind: "Postal 2 save",
        versions: 118..=118,
        player: &["PostalDude", "AWPostalDude", "PLPostalDude"],
        // A full bar is 300, and a health pipe takes it to 375.
        values: &[("Health", "Health", 1, Is(375)), ("Armor", "Armor", 0, Is(150))],
        carried: &[
            ("Items", "Money", "MoneyInv", "Amount", Is(OPEN)),
            ("Items", tx("Health pipes"), "CrackInv", "Amount", Is(100)),
            ("Items", tx("Dog treats"), "DogTreatInv", "Amount", Is(100)),
            ("Items", tx("Fast food"), "FastFoodInv", "Amount", Is(100)),
            ("Items", tx("Pizza"), "PizzaInv", "Amount", Is(100)),
            ("Items", tx("Donuts"), "DonutInv", "Amount", Is(100)),
            ("Items", tx("Catnip"), "CatnipInv", "Amount", Is(20)),
            ("Ammo", "Pistol", "PistolBulletAmmoInv", AMMO, In("MaxAmmo", 500)),
            ("Ammo", "Shotgun", "ShotGunBulletAmmoInv", AMMO, In("MaxAmmo", 100)),
            ("Ammo", "Machine gun", "MachineGunBulletAmmoInv", AMMO, In("MaxAmmo", 500)),
            ("Ammo", "MP5", "MP5AmmoInv", AMMO, In("MaxAmmo", 320)),
            ("Ammo", tx("Hunting rifle"), "RifleAmmoInv", AMMO, In("MaxAmmo", 40)),
            ("Ammo", "Rocket launcher", "LauncherAmmoInv", AMMO, In("MaxAmmo", 300)),
            ("Ammo", tx("Napalm launcher"), "NapalmAmmoInv", AMMO, In("MaxAmmo", 6)),
            ("Ammo", "Grenades", "GrenadeAmmoInv", AMMO, In("MaxAmmo", 50)),
            ("Ammo", tx("Molotov cocktails"), "MolotovAmmoInv", AMMO, In("MaxAmmo", 20)),
            ("Ammo", tx("Scissors"), "ScissorsAmmoInv", AMMO, In("MaxAmmo", 144)),
            ("Ammo", tx("Gasoline"), "GasCanBulletAmmoInv", AMMO, In("MaxAmmo", 100)),
        ],
        owned: true,
    },
    Game {
        kind: "Clive Barker's Undying save",
        versions: 85..=85,
        player: &["Patrick"],
        values: &[("Health", "Health", 1, Is(100)), ("Mana", "Mana", 0, In("ManaCapacity", 100))],
        carried: &[
            ("Ammo", "Bullets", "BulletAmmo", AMMO, Is(120)),
            ("Ammo", tx("Silver bullets"), "SilverBulletAmmo", AMMO, Is(60)),
            ("Ammo", tx("Shotgun shells"), "ShotgunAmmo", AMMO, Is(60)),
            ("Ammo", tx("Phosphorus shells"), "PhosphorusShellAmmo", AMMO, Is(20)),
            ("Ammo", tx("Molotov cocktails"), "MolotovAmmo", AMMO, Is(4)),
            ("Ammo", tx("Phoenix eggs"), "PhoenixAmmo", AMMO, Is(6)),
            ("Items", tx("Health vials"), "Health", COPIES, Is(7)),
            ("Items", tx("Amplifiers"), "Amplifier", COPIES, Is(18)),
            ("Items", "Dynamite", "Dynamite", COPIES, Is(25)),
            ("Items", tx("Ether traps"), "EtherTrap", COPIES, Is(8)),
        ],
        owned: true,
    },
    Game {
        kind: "Star Wars Republic Commando save",
        versions: COMMANDO..=COMMANDO,
        player: &["PlayerCommando"],
        values: &[("Health", "Health", 1, Is(200))],
        carried: &[
            ("Ammo", tx("DC-17m blaster"), "DC17mBlasterAmmo", AMMO, Is(300)),
            ("Ammo", tx("DC-17m sniper"), "DC17mSniperAmmo", AMMO, Is(20)),
            ("Ammo", tx("DC-17m anti-armor"), "DC17mAntiArmorAmmo", AMMO, Is(4)),
            ("Ammo", tx("Trandoshan shotgun"), "ShotgunAmmo", AMMO, Is(24)),
            ("Ammo", tx("Trandoshan submachine gun"), "SMGAmmo", AMMO, Is(160)),
            ("Ammo", tx("Thermal detonators"), "ThermalDetonatorAmmo", AMMO, Is(5)),
            ("Ammo", tx("Sonic detonators"), "SonicDetonatorAmmo", AMMO, Is(5)),
            ("Ammo", tx("EC detonators"), "EMPGrenadeAmmo", AMMO, Is(5)),
            ("Ammo", tx("Flash bangs"), "FlashBangAmmo", AMMO, Is(5)),
        ],
        owned: true,
    },
    Game {
        kind: "Harry Potter and the Philosopher's Stone save",
        versions: 70..=79,
        player: &["Harry", "InvisibleHarry"],
        values: &[
            ("Bertie Bott's Beans", "numBeans", 0, Is(OPEN)),
            ("Points Harry earned", "numHousePointsHarry", 0, Is(OPEN)),
            ("Gryffindor", "numHousePointsGryffindor", 0, Is(OPEN)),
            ("Slytherin", "numHousePointsSlytherin", 0, Is(OPEN)),
            ("Hufflepuff", "numHousePointsHufflepuff", 0, Is(OPEN)),
            ("Ravenclaw", "numHousePointsRavenclaw", 0, Is(OPEN)),
        ],
        carried: &[],
        owned: true,
    },
    Game {
        kind: "Harry Potter and the Chamber of Secrets save",
        versions: 70..=79,
        player: &["harry"],
        values: &[],
        carried: &[
            ("Player", "Health", "StatusItemHealth", "nCount", In("nCurrCountPotential", 200)),
            ("Player", "Bertie Bott's Beans", "StatusItemJellybeans", "nCount", Is(OPEN)),
            ("Player", "Wiggenweld potions", "StatusItemWiggenwell", "nCount", Is(OPEN)),
            ("Player", "Wiggentree bark", "StatusItemWiggenBark", "nCount", Is(OPEN)),
            ("Player", "Flobberworm mucus", "StatusItemFlobberMucus", "nCount", Is(OPEN)),
            ("House points", "Gryffindor", "StatusItemGryffindorPts", "nCount", Is(OPEN)),
            ("House points", "Slytherin", "StatusItemSlytherinPts", "nCount", Is(OPEN)),
            ("House points", "Hufflepuff", "StatusItemHufflePuffPts", "nCount", Is(OPEN)),
            ("House points", "Ravenclaw", "StatusItemRavenclawPts", "nCount", Is(OPEN)),
        ],
        owned: false,
    },
    Game {
        kind: "Harry Potter and the Prisoner of Azkaban save",
        versions: 120..=129,
        player: &["harry"],
        values: &[],
        carried: &[
            ("Player", "Bertie Bott's Beans", "JellybeanCollection", "iNumItems", OrHeld(OPEN)),
            ("Player", "Pumpkin Pasties", "PumpkinPastyCollection", "iNumItems", OrHeld(OPEN)),
            ("Player", "Cauldron Cakes", "CauldronCakeCollection", "iNumItems", OrHeld(OPEN)),
        ],
        owned: false,
    },
    Game {
        kind: "Shrek 2 save",
        versions: 120..=129,
        player: &["Shrek"],
        values: &[],
        carried: &[("Player", "Coins", "CoinCollection", "iNumItems", Is(999))],
        owned: false,
    },
    // The profile of the single-player tournament.
    Game {
        kind: "Unreal Tournament 2004 save",
        versions: 126..=128,
        player: &["UT2K4GameProfile"],
        values: &[
            ("Credits", "Balance", 0, Is(999_999)),
            (tx("Kills"), "Kills", 0, Is(OPEN)),
            (tx("Deaths"), "Deaths", 0, Is(OPEN)),
            (tx("Goals"), "Goals", 0, Is(OPEN)),
            (tx("Wins"), "Wins", 0, Is(OPEN)),
            (tx("Matches"), "Matches", 0, Is(OPEN)),
        ],
        carried: &[],
        owned: false,
    },
    Game {
        kind: "Unreal Tournament 2003 save",
        versions: 118..=122,
        player: &["UT2003GameProfile"],
        values: &[
            (tx("Kills"), "Kills", 0, Is(OPEN)),
            (tx("Deaths"), "Deaths", 0, Is(OPEN)),
            (tx("Goals"), "Goals", 0, Is(OPEN)),
            (tx("Wins"), "Wins", 0, Is(OPEN)),
            (tx("Matches"), "Matches", 0, Is(OPEN)),
        ],
        carried: &[],
        owned: false,
    },
];

const HEADER: usize = 64;
const BLOCK: [u8; 4] = [0x67, 0x45, 0x23, 0x01];

/// Unpacked saves are a few megabytes.
const LARGEST: usize = 256 << 20;

/// The packed and the unpacked size of the block at `at`.
fn block(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let sizes = (u32_at(d, at + 4)? as usize, u32_at(d, at + 8)? as usize);
    (d[at..at + 4] == BLOCK && sizes.1 <= 0x10000 && sizes.0 <= d.len() - at - 12).then_some(sizes)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut at) = (d.get(..HEADER)?.to_vec(), HEADER);
    while at < d.len() {
        let (packed, size) = block(d, at)?;
        let before = out.len();
        if before > LARGEST {
            return None;
        }
        flate2::read::ZlibDecoder::new(&d[at + 12..at + 12 + packed]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() != before + size {
            return None;
        }
        at += 12 + packed;
    }
    Some(out)
}

/// Packs the blocks with a change again and keeps the others as they are.
fn put(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let old = unpack(file).expect("it was read from here");
    let mut out = inner[..HEADER].to_vec();
    let (mut at, mut from) = (HEADER, HEADER);
    while at < file.len() {
        let (packed, size) = block(file, at).expect("it was read from here");
        let (new, end) = (&inner[from..from + size], at + 12 + packed);
        if new == &old[from..from + size] {
            out.extend(&file[at..end]);
        } else {
            let z = zlib(new, 6);
            out.extend(BLOCK);
            out.extend((z.len() as u32).to_le_bytes());
            out.extend((size as u32).to_le_bytes());
            out.extend(z);
        }
        (at, from) = (end, from + size);
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0) == Some(MAGIC) && d.len() > HEADER
}

/// A property that is one number, as the kind it is stored in.
fn number<'p>(props: &'p [Prop], name: &str) -> Option<(&'p Prop, Kind)> {
    let p = get(props, name).filter(|p| p.size == 4)?;
    match p.ty {
        2 => Some((p, Kind::I32)),
        4 => Some((p, Kind::F32)),
        _ => None,
    }
}

/// The Chamber of Secrets player keeps each status item's count a second time, in the
/// `StatusSave` list: the classes of the group and the item, then the limit, the count and the
/// most, 16 bytes in all.
fn status_save(pkg: &Pkg, player: &[Prop], item: &str) -> Option<usize> {
    player.iter().filter(|p| p.name == "StatusSave" && p.ty == 10 && p.size == 16).find_map(|p| {
        let (_, q) = cidx(pkg.d, p.at)?;
        let (class, q) = cidx(pkg.d, q)?;
        (q + 12 == p.at + p.size && pkg.object_name(class) == item).then_some(q + 4)
    })
}

fn show(b: &mut Builder, d: &[u8], path: &[&str], props: &[Prop], name: &str, low: i64, most: Most) {
    let Some((p, kind)) = number(props, name) else { return };
    let held = |name: &str| number(props, name).and_then(|(p, kind)| super::fields::read(d, p.at, kind, false)?.as_f64()).map(|v| v as i64);
    let most = match most {
        Is(most) => most,
        In(name, or) => held(name).unwrap_or(or),
        OrHeld(most) => held(name).map_or(most, |v| v.max(most)),
    };
    if !is_open(most) && !(1..=999_999).contains(&most) {
        return;
    }
    if name == COPIES {
        b.bits(path, p.at, Kind::U32, 0, 32, 1, 1, most);
    } else {
        b.ranged(path, p.at, kind, low, most);
    }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let refused = "This is not a save from one of the Unreal engine games this program knows.";
    if !looks(file) {
        return Err(refused.into());
    }
    let unpacked = if file[HEADER..].starts_with(&BLOCK) { Some(unpack(file).ok_or(problem!(Damaged, "A packed part of this save is damaged"))?) } else { None };
    let d = unpacked.as_deref().unwrap_or(file);
    let pkg = Pkg::open(d).ok_or(refused)?;
    let class = |i: usize| pkg.class(&pkg.exports[i]);
    let all = 0..pkg.exports.len();
    let (game, player) = GAMES
        .iter()
        .filter(|g| g.versions.contains(&pkg.version))
        .find_map(|g| all.clone().find(|i| g.player.contains(&class(*i)) && pkg.exports[*i].size > 0).map(|i| (g, i)))
        .ok_or(problem!(NoPlayer, "The player is missing from this save"))?;
    let mut b = Builder::new(d);
    let title = all.clone().find(|i| class(*i) == "LevelInfo").and_then(|i| pkg.props(i)).and_then(|p| pkg.string(get(&p, "Title")?));
    b.info(&["Save", "Level"], title.filter(|t| !t.is_empty()).map_or_else(|| "-".into(), |t| if t.contains(' ') { t } else { crate::fmt::uprops::spaced(&t) }));
    let own = pkg.props(player).ok_or(problem!(Damaged, "The player in this save can't be read"))?;
    // The Philosopher's Stone sets Gryffindor's points to Harry's at every award, so while the
    // two agree they are one value.
    let points = |name| number(&own, name).and_then(|(p, kind)| Some((p.at, super::fields::read(d, p.at, kind, false)?)));
    let harry = points("numHousePointsHarry").filter(|h| points("numHousePointsGryffindor").is_some_and(|g| g.1 == h.1));
    for (label, name, low, most) in game.values {
        if harry.is_some() && *name == "numHousePointsHarry" {
            continue;
        }
        show(&mut b, d, &["Player", label], &own, name, *low, *most);
        if let Some((at, _)) = harry.as_ref().filter(|_| *name == "numHousePointsGryffindor") {
            b.mirror(&["Player", label], *at);
        }
    }
    let mut found = vec![None; game.carried.len()];
    for i in all {
        let Some(at) = game.carried.iter().position(|c| c.2 == class(i)).filter(|at| found[*at].is_none()) else { continue };
        let Some(props) = pkg.props(i) else { continue };
        if !game.owned || get(&props, "Owner").and_then(|p| pkg.target(p)) == Some(player) {
            found[at] = Some(props);
        }
    }
    for ((group, label, class, name, most), props) in game.carried.iter().zip(&found) {
        if let Some(props) = props {
            show(&mut b, d, &[group, label], props, name, 0, *most);
            if let Some(at) = status_save(&pkg, &own, class) {
                b.mirror(&[group, label], at);
            }
        }
    }
    if unpacked.is_some() {
        b.inside(file, put);
    }
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names, then the two objects: the player and one box of ammo.
    fn save(version: u16, player: &str, item: &str, amount: &str) -> Vec<u8> {
        let names = ["None", player, "Health", item, amount, "Owner"];
        let mut d = MAGIC.to_le_bytes().to_vec();
        d.extend(version.to_le_bytes());
        d.resize(HEADER, 0);
        for n in names {
            d.push(n.len() as u8 + 1);
            d.extend(n.bytes().chain([0, 0, 0, 0, 0]));
        }
        let imports = d.len();
        for n in [1, 3] {
            d.extend([0, 0, 0, 0, 0, 0, n]);
        }
        let objects = d.len();
        // Name, an integer of four bytes, the value, and the owner as an object of one byte.
        d.extend([2, 0x22, 12, 0, 0, 0, 0]);
        d.extend([4, 0x22, 7, 0, 0, 0, 5, 0x05, 1, 0]);
        let exports = d.len();
        for (class, name, size, at) in [(0x81u8, 1, 7, objects), (0x82, 3, 10, objects + 7)] {
            d.extend([class, 0, 0, 0, 0, 0, name, 0, 0, 0, 0, size]);
            d.extend([0x40 | (at & 0x3f) as u8, (at >> 6) as u8]);
        }
        for (i, v) in [names.len(), HEADER, 2, exports, 2, imports].into_iter().enumerate() {
            d[12 + 4 * i..16 + 4 * i].copy_from_slice(&(v as u32).to_le_bytes());
        }
        d
    }

    #[test]
    fn health_and_ammo_change() {
        let d = save(68, "MaleThree", "RocketCan", AMMO);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Unreal save");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Ammo/Eightball Gun", 49.into()).is_err());
        doc.set("/Ammo/Eightball Gun", 48.into()).unwrap();
        doc.set("/Player/Health", 200.into()).unwrap();
        let new = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((new.view.pointer("/Ammo/Eightball Gun").unwrap(), new.view.pointer("/Player/Health").unwrap()), (&48.into(), &200.into()));
        assert!(parse(&save(68, "Nali", "RocketCan", AMMO)).is_err());
        assert!(parse(&d[..d.len() - 5]).is_err());
    }

    /// The game's own maximum stands in when the save leaves `MaxAmmo` out.
    #[test]
    fn postal_2_ammo_goes_up_to_the_games_maximum() {
        for (item, label, most) in [("ScissorsAmmoInv", "/Ammo/Scissors", 144), ("MolotovAmmoInv", "/Ammo/Molotov cocktails", 20)] {
            let mut doc = parse(&save(118, "PostalDude", item, AMMO)).unwrap();
            assert!(doc.set(label, (most + 1).into()).is_err());
            doc.set(label, most.into()).unwrap();
        }
    }

    #[test]
    fn azkaban_counts_have_no_known_limit() {
        let count = "/Player/Pumpkin Pasties";
        let mut doc = parse(&save(120, "harry", "PumpkinPastyCollection", "iNumItems")).unwrap();
        assert!(doc.set(count, 5_000_000_000i64.into()).is_err());
        doc.set(count, 300.into()).unwrap();
        let mut d = doc.to_bytes().unwrap();
        let at = d.windows(4).rposition(|w| w == 300i32.to_le_bytes()).unwrap();
        d[at..at + 4].copy_from_slice(&387i32.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert!(doc.set(count, 5_000_000_000i64.into()).is_err());
        doc.set(count, 300.into()).unwrap();
        doc.set(count, 387.into()).unwrap();
    }

    #[test]
    fn the_status_list_takes_the_count_too() {
        // The player holds one entry of its own list: the two classes, then limit, count, most.
        let names = ["None", "harry", "StatusSave", "StatusItemJellybeans", "nCount", "StatusSaveData"];
        let mut d = MAGIC.to_le_bytes().to_vec();
        d.extend(79u16.to_le_bytes());
        d.resize(HEADER, 0);
        for n in names {
            d.push(n.len() as u8 + 1);
            d.extend(n.bytes().chain([0, 0, 0, 0, 0]));
        }
        let imports = d.len();
        for n in [1, 3] {
            d.extend([0, 0, 0, 0, 0, 0, n]);
        }
        let objects = d.len();
        d.extend([2, 0x5A, 5, 16, 0xC2, 0, 0xC2, 0]);
        let copy = d.len() + 4;
        for v in [0i32, 7, 0] {
            d.extend(v.to_le_bytes());
        }
        d.push(0);
        let items = d.len();
        d.extend([4, 0x22, 7, 0, 0, 0, 0]);
        let exports = d.len();
        for (class, name, size, at) in [(0x81u8, 1, items - objects, objects), (0x82, 3, 7, items)] {
            d.extend([class, 0, 0, 0, 0, 0, name, 0, 0, 0, 0, size as u8]);
            d.extend([0x40 | (at & 0x3f) as u8, (at >> 6) as u8]);
        }
        for (i, v) in [names.len(), HEADER, 2, exports, 2, imports].into_iter().enumerate() {
            d[12 + 4 * i..16 + 4 * i].copy_from_slice(&(v as u32).to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Bertie Bott's Beans", 99.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[copy..copy + 4], 99i32.to_le_bytes());
    }

    #[test]
    fn gryffindor_takes_harrys_points_along() {
        let names = ["None", "Harry", "numHousePointsHarry", "numHousePointsGryffindor"];
        let mut d = MAGIC.to_le_bytes().to_vec();
        d.extend(79u16.to_le_bytes());
        d.resize(HEADER, 0);
        for n in names {
            d.push(n.len() as u8 + 1);
            d.extend(n.bytes().chain([0, 0, 0, 0, 0]));
        }
        let imports = d.len();
        d.extend([0, 0, 0, 0, 0, 0, 1]);
        let object = d.len();
        d.extend([2, 0x22, 50, 0, 0, 0, 3, 0x22, 50, 0, 0, 0, 0]);
        let exports = d.len();
        d.extend([0x81, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 13]);
        d.extend([0x40 | (object & 0x3f) as u8, (object >> 6) as u8]);
        for (i, v) in [names.len(), HEADER, 1, exports, 1, imports].into_iter().enumerate() {
            d[12 + 4 * i..16 + 4 * i].copy_from_slice(&(v as u32).to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Player/Points Harry earned").is_none());
        doc.set("/Player/Gryffindor", 120.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((&new[object + 2..object + 6], &new[object + 8..object + 12]), (&120i32.to_le_bytes()[..], &120i32.to_le_bytes()[..]));
    }

    #[test]
    fn packed_blocks_and_copies_are_put_back() {
        let plain = save(85, "Patrick", "Health", COPIES);
        let mut file = plain[..HEADER].to_vec();
        for part in plain[HEADER..].chunks(70) {
            let z = zlib(part, 9);
            file.extend(BLOCK);
            file.extend((z.len() as u32).to_le_bytes());
            file.extend((part.len() as u32).to_le_bytes());
            file.extend(z);
        }
        assert_eq!(put(&file, &plain), file);
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), file);
        assert_eq!(doc.view.pointer("/Items/Health vials").unwrap(), 8);
        assert!(doc.set("/Items/Health vials", 9.into()).is_err());
        doc.set("/Items/Health vials", 7.into()).unwrap();
        let new = unpack(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(new.iter().zip(&plain).filter(|(a, b)| a != b).count(), 1);
        assert!(parse(&file[..file.len() - 3]).is_err());
    }
}
