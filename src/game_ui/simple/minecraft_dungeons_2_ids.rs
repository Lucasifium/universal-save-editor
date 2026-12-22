//! Minecraft Dungeons II: items, effects and enchantments, from IshiakiZ/mcd2-save-editor (MIT).

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Melee,
    Ranged,
    Helmet,
    Chest,
    Leggings,
    Boots,
    Artifact,
    Talisman,
    Book,
}

/// The item an ordinary weapon or armor piece becomes at Unique rarity.
pub struct Unique {
    pub id: &'static str,
    pub name: &'static str,
    pub archetypes: u8,
    /// The effect it always has: id, strength, template. None where no save shows it.
    pub own: Option<(&'static str, f64, &'static str)>,
}

pub enum Levels {
    None,
    /// A talisman's effect at each level: id, strength, template.
    Effects([(&'static str, f64, &'static str); 3]),
    /// A companion's talisman: the start of the mark each level has.
    Companion(&'static str),
}

pub struct Item {
    pub kind: Kind,
    pub id: &'static str,
    pub name: &'static str,
    /// Bits: Fighter, Ranger, Mage, Tank, Trickster, Summoner, Support.
    pub archetypes: u8,
    pub unique: Option<Unique>,
    pub levels: Levels,
}

const fn gear(kind: Kind, id: &'static str, name: &'static str, archetypes: u8, unique: Unique) -> Item {
    Item { kind, id, name, archetypes, unique: Some(unique), levels: Levels::None }
}

const fn plain(kind: Kind, id: &'static str, name: &'static str, archetypes: u8, levels: Levels) -> Item {
    Item { kind, id, name, archetypes, unique: None, levels }
}

const fn unique(id: &'static str, name: &'static str, archetypes: u8, own: Option<(&'static str, f64, &'static str)>) -> Unique {
    Unique { id, name, archetypes, own }
}

pub const ITEMS: &[Item] = &[
    gear(Kind::Boots, "SW.Item.HoneyBoots", "Beekeeper Boots", 64, unique("SW.Item.HoneyBoots_Unique", "Hivemind Stingers", 64, None)),
    gear(Kind::Leggings, "SW.Item.HoneyLeggings", "Beekeeper Leggings", 64, unique("SW.Item.HoneyLeggings_Unique", "Hivemind Trousers", 64, Some(("SW.Effect.Resilience", -0.5, "SW.EffectTemplate.Resilience.Unique")))),
    gear(Kind::Chest, "SW.Item.HoneyChest", "Beekeeper Suit", 64, unique("SW.Item.HoneyChest_Unique", "Hivemind Thorax", 64, Some(("SW.Effect.HealingFocus", 0.5, "SW.EffectTemplate.HealingFocus.Unique")))),
    gear(Kind::Helmet, "SW.Item.HoneyHelmet", "Beekeeper Veil", 64, unique("SW.Item.HoneyHelmet_Unique", "Hivemind Hardhat", 64, Some(("SW.Effect.Vivify", 0.7, "SW.EffectTemplate.Vivify.Unique")))),
    gear(Kind::Boots, "SW.Item.UndauntedBoots", "Bounty Hunter Boots", 8, unique("SW.Item.UndauntedBoots_Unique", "Dauntless Sabatons", 8, None)),
    gear(Kind::Chest, "SW.Item.UndauntedChest", "Bounty Hunter Chestplate", 8, unique("SW.Item.UndauntedChest_Unique", "Dauntless Pauldrons", 8, None)),
    gear(Kind::Helmet, "SW.Item.UndauntedHelmet", "Bounty Hunter Helmet", 8, unique("SW.Item.UndauntedHelmet_Unique", "Dauntless Horns", 8, Some(("SW.Effect.Knockback", 0.4, "SW.EffectTemplate.Knockback.Unique")))),
    gear(Kind::Leggings, "SW.Item.UndauntedLeggings", "Bounty Hunter Shinguards", 8, unique("SW.Item.UndauntedLeggings_Unique", "Dauntless Greaves", 8, Some(("SW.Effect.Vanguard", 0.6, "SW.EffectTemplate.Vanguard.Unique")))),
    gear(Kind::Leggings, "SW.Item.DiscipleLeggings", "Disciple Leggings", 17, unique("SW.Item.DiscipleLeggings_Unique", "Sage Belt", 17, Some(("SW.Effect.RollCooldown", 0.4, "SW.EffectTemplate.Acrobat.Unique")))),
    gear(Kind::Helmet, "SW.Item.DiscipleHelmet", "Disciple mask", 17, unique("SW.Item.DiscipleHelmet_Unique", "Sage Headband", 17, Some(("SW.Effect.ProjectileProtection", -0.25, "SW.EffectTemplate.ProjectileProtection.Unique")))),
    gear(Kind::Chest, "SW.Item.DiscipleChest", "Disciple Robe", 17, unique("SW.Item.DiscipleChest_Unique", "Sage Tunic", 17, Some(("SW.Effect.Committed", 0.4, "SW.EffectTemplate.Committed.Unique")))),
    gear(Kind::Boots, "SW.Item.DiscipleBoots", "Disciple Wraps", 17, unique("SW.Item.DiscipleBoots_Unique", "Sage Wraps", 17, Some(("SW.Effect.RapidStrike", 0.3, "SW.EffectTemplate.RapidStrike.Unique")))),
    gear(Kind::Boots, "SW.Item.MushroomBoots", "Mushroom Boots", 12, unique("SW.Item.MushroomBoots_Unique", "Fly Agaric Galoshes", 12, Some(("SW.Effect.Friendship", -0.2, "SW.EffectTemplate.Friendship.Unique")))),
    gear(Kind::Helmet, "SW.Item.MushroomHelmet", "Mushroom Cap", 12, unique("SW.Item.MushroomHelmet_Unique", "Fly Agaric Cap", 12, None)),
    gear(Kind::Leggings, "SW.Item.MushroomLeggings", "Mushroom Leggings", 12, unique("SW.Item.MushroomLeggings_Unique", "Fly Agaric Trousers", 12, Some(("SW.Effect.BeastBoss", 0.4, "SW.EffectTemplate.BeastBoss.Unique")))),
    gear(Kind::Chest, "SW.Item.MushroomChest", "Mushroom Robe", 12, unique("SW.Item.MushroomChest_Unique", "Fly Agaric Coat", 12, Some(("SW.Effect.Regeneration", 0.15, "SW.EffectTemplate.Regeneration.Unique")))),
    gear(Kind::Boots, "SW.Item.MysticBoots", "Mystic Boots", 4, unique("SW.Item.MysticBoots_Unique", "Oracle Sandals", 4, None)),
    gear(Kind::Helmet, "SW.Item.MysticHelmet", "Mystic Circlet", 4, unique("SW.Item.MysticHelmet_Unique", "Oracle Crown", 4, Some(("SW.Effect.LightningFocus", 0.25, "SW.EffectTemplate.LightningFocus.Unique")))),
    gear(Kind::Leggings, "SW.Item.MysticLeggings", "Mystic Leggings", 4, unique("SW.Item.MysticLeggings_Unique", "Oracle Tights", 4, Some(("SW.Effect.Cooldown", -0.3, "SW.EffectTemplate.Cooldown.Unique")))),
    gear(Kind::Chest, "SW.Item.MysticChest", "Mystic Robe", 4, unique("SW.Item.MysticChest_Unique", "Oracle Mantle", 4, Some(("SW.Effect.Saboteur", 1.0, "SW.EffectTemplate.Saboteur.Unique")))),
    gear(Kind::Boots, "SW.Item.VoyagerBoots", "Nomad Boots", 1, unique("SW.Item.VoyagerBoots_Unique", "Rover Sabatons", 1, Some(("SW.Effect.Desperation", 0.25, "SW.EffectTemplate.Desperation.Unique")))),
    gear(Kind::Chest, "SW.Item.VoyagerChest", "Nomad Chestplate", 1, unique("SW.Item.VoyagerChest_Unique", "Rover Pauldrons", 1, Some(("SW.Effect.Deflect", 0.25, "SW.EffectTemplate.Deflect.Unique")))),
    gear(Kind::Helmet, "SW.Item.VoyagerHelmet", "Nomad Hood", 1, unique("SW.Item.VoyagerHelmet_Unique", "Rover Visor", 1, Some(("SW.Effect.Precision", 0.25, "SW.EffectTemplate.Precision.Unique")))),
    gear(Kind::Leggings, "SW.Item.VoyagerLeggings", "Nomad Leggings", 1, unique("SW.Item.VoyagerLeggings_Unique", "Rover Gaiters", 1, Some(("SW.Effect.Reeling", 0.6, "SW.EffectTemplate.Reeling.Unique")))),
    gear(Kind::Boots, "SW.Item.PhantomBoots", "Phantom Boots", 18, unique("SW.Item.PhantomBoots_Unique", "Dreamruler Slippers", 18, None)),
    gear(Kind::Chest, "SW.Item.PhantomChest", "Phantom Chestplate", 18, unique("SW.Item.PhantomChest_Unique", "Dreamruler Cover", 18, Some(("SW.Effect.Duelist", 0.4, "SW.EffectTemplate.Duelist.Unique")))),
    gear(Kind::Helmet, "SW.Item.PhantomHelmet", "Phantom Helmet", 18, unique("SW.Item.PhantomHelmet_Unique", "Dreamruler Crown", 18, Some(("SW.Effect.SoulGatherMultiply", 0.6, "SW.EffectTemplate.SoulSiphon.Unique")))),
    gear(Kind::Leggings, "SW.Item.PhantomLeggings", "Phantom Pants", 18, unique("SW.Item.PhantomLeggings_Unique", "Dreamruler Pyjamas", 18, Some(("SW.Effect.SwiftSneak", 0.4, "SW.EffectTemplate.SwiftSneak.Unique")))),
    gear(Kind::Boots, "SW.Item.StalwartBoots", "Protector Boots", 8, unique("SW.Item.StalwartBoots_Unique", "Humbler Tarsi", 8, Some(("SW.Effect.Sidestep", 0.2, "SW.EffectTemplate.Sidestep.Unique")))),
    gear(Kind::Chest, "SW.Item.StalwartChest", "Protector Chestplate", 8, unique("SW.Item.StalwartChest_Unique", "Humbler Carapace", 8, Some(("SW.Effect.Constitution", 0.4, "SW.EffectTemplate.Constitution.Unique")))),
    gear(Kind::Helmet, "SW.Item.StalwartHelmet", "Protector Helmet", 8, unique("SW.Item.StalwartHelmet_Unique", "Humbler Antenna", 8, Some(("SW.Effect.Protection", -0.25, "SW.Effecttemplate.Protection.Unique")))),
    gear(Kind::Leggings, "SW.Item.StalwartLeggings", "Protector Shinguards", 8, unique("SW.Item.StalwartLeggings_Unique", "Humbler Greaves", 8, Some(("SW.Effect.SweepingEdge", 0.5, "SW.EffectTemplate.SweepingEdge.Unique")))),
    gear(Kind::Boots, "SW.Item.RealmreacherBoots", "Ranger Boots", 2, unique("SW.Item.RealmreacherBoots_Unique", "Sharpshooter Spurs", 2, Some(("SW.Effect.AmmoCapacity", 1.45, "SW.EffectTemplate.AmmoCapacity.Unique")))),
    gear(Kind::Helmet, "SW.Item.RealmreacherHelmet", "Ranger Cap", 2, unique("SW.Item.RealmreacherHelmet_Unique", "Sharpshooter Fedora", 2, None)),
    gear(Kind::Chest, "SW.Item.RealmreacherChest", "Ranger Jacket", 2, unique("SW.Item.RealmreacherChest_Unique", "Sharpshooter Duster", 2, Some(("SW.Effect.Power", 0.3, "SW.EffectTemplate.Power.Unique")))),
    gear(Kind::Leggings, "SW.Item.RealmreacherLeggings", "Ranger Leggings", 2, unique("SW.Item.RealmreacherLeggings_Unique", "Sharpshooter Chaps", 2, None)),
    gear(Kind::Boots, "SW.Item.TimewornBoots", "Realmreacher Boots", 6, unique("SW.Item.TimewornBoots_Unique", "Soul Corruptor Sandals", 6, Some(("SW.Effect.EagleEye", 0.25, "SW.EffectTemplate.EagleEye.Unique")))),
    gear(Kind::Helmet, "SW.Item.TimewornHelmet", "Realmreacher Hat", 6, unique("SW.Item.TimewornHelmet_Unique", "Soul Corruptor Mask", 6, Some(("SW.Effect.Supercharge", 0.6, "SW.EffectTemplate.Supercharge.Unique")))),
    gear(Kind::Leggings, "SW.Item.TimewornLeggings", "Realmreacher Leggings", 6, unique("SW.Item.TimewornLeggings_Unique", "Soul Corruptor Sash", 6, Some(("SW.Effect.MasterMarksman", 0.45, "SW.EffectTemplate.MasterMarksman.Unique")))),
    gear(Kind::Chest, "SW.Item.TimewornChest", "Realmreacher Robe", 6, unique("SW.Item.TimewornChest_Unique", "Soul Corruptor Duster", 6, Some(("SW.Effect.Expand", 0.55, "SW.EffectTemplate.Expand.Unique")))),
    gear(Kind::Boots, "SW.Item.RedstoneBoots", "Redstone Boots", 12, unique("SW.Item.RedstoneBoots_Unique", "Monstrosity Stompers", 12, Some(("SW.Effect.MasterStrike", 0.45, "SW.EffectTemplate.MasterStrike.Unique")))),
    gear(Kind::Chest, "SW.Item.RedstoneChest", "Redstone Chestplate", 12, unique("SW.Item.RedstoneChest_Unique", "Monstrosity Armor", 12, Some(("SW.Effect.ArtifactHealing", 0.06, "SW.EffectTemplate.ArtifactHealing.Unique")))),
    gear(Kind::Helmet, "SW.Item.RedstoneHelmet", "Redstone Helmet", 12, unique("SW.Item.RedstoneHelmet_Unique", "Monstrosity Horns", 12, None)),
    gear(Kind::Leggings, "SW.Item.RedstoneLeggings", "Redstone Shinguards", 12, unique("SW.Item.RedstoneLeggings_Unique", "Monstrosity Greaves", 12, Some(("SW.Effect.ElementalProtection", -0.25, "SW.EffectTemplate.ElementalProtection.Unique")))),
    gear(Kind::Helmet, "SW.Item.ScampHelmet", "Scamp Hood", 16, unique("SW.Item.ScampHelmet_Unique", "Scoundrel Cowl", 16, Some(("SW.Effect.Gambler", 0.25, "SW.EffectTemplate.Gambler.Unique")))),
    gear(Kind::Chest, "SW.Item.ScampChest", "Scamp Jacket", 16, unique("SW.Item.ScampChest_Unique", "Scoundrel Blazer", 16, None)),
    gear(Kind::Leggings, "SW.Item.ScampLeggings", "Scamp Leggings", 16, unique("SW.Item.ScampLeggings_Unique", "Scoundrel Chaps", 16, Some(("SW.Effect.Hairtrigger", 0.4, "SW.EffectTemplate.Hairtrigger.Unique")))),
    gear(Kind::Boots, "SW.Item.ScampBoots", "Scamp Sneakers", 16, unique("SW.Item.ScampBoots_Unique", "Scoundrel Sneakers", 16, None)),
    gear(Kind::Boots, "SW.Item.CaveCrawlerBoots", "Sculk Digger Boots", 24, unique("SW.Item.CaveCrawlerBoots_Unique", "Twisted Warden Sneakers", 24, None)),
    gear(Kind::Helmet, "SW.Item.CaveCrawlerHelmet", "Sculk Digger Hood", 24, unique("SW.Item.CaveCrawlerHelmet_Unique", "Twisted Warden Blindfold", 24, None)),
    gear(Kind::Leggings, "SW.Item.CaveCrawlerLeggings", "Sculk Digger Leggings", 24, unique("SW.Item.CaveCrawlerLeggings_Unique", "Twisted Warden Tights", 24, Some(("SW.Effect.ShadowWalk", 0.45, "SW.EffectTemplate.ShadowWalk.Unique")))),
    gear(Kind::Chest, "SW.Item.CaveCrawlerChest", "Sculk Digger Robe", 24, unique("SW.Item.CaveCrawlerChest_Unique", "Twisted Warden Vest", 24, Some(("SW.Effect.Sidestep", 0.2, "SW.EffectTemplate.Sidestep.Unique")))),
    gear(Kind::Boots, "SW.Item.ScavengerBoots", "Sculker Boots", 20, unique("SW.Item.ScavengerBoots_Unique", "Monarch Talons", 20, Some(("SW.Effect.Opportunist", 0.5, "SW.EffectTemplate.Opportunist.Unique")))),
    gear(Kind::Helmet, "SW.Item.ScavengerHelmet", "Sculker Mask", 20, unique("SW.Item.ScavengerHelmet_Unique", "Monarch Crown", 20, Some(("SW.Effect.Looting", 0.8, "SW.EffectTemplate.Looting.Unique")))),
    gear(Kind::Chest, "SW.Item.ScavengerChest", "Sculker Robe", 20, unique("SW.Item.ScavengerChest_Unique", "Monarch Mantle", 20, Some(("SW.Effect.Resilience", -0.5, "SW.EffectTemplate.Resilience.Unique")))),
    gear(Kind::Leggings, "SW.Item.ScavengerLeggings", "Sculker Slacks", 20, unique("SW.Item.ScavengerLeggings_Unique", "Monarch Sash", 20, Some(("SW.Effect.SoulMax", 1.5, "SW.EffectTemplate.BagOfSouls.Unique")))),
    gear(Kind::Boots, "SW.Item.WellspringBoots", "Sifter Boots", 68, unique("SW.Item.WellspringBoots_Unique", "Mad Sifter Paws", 68, None)),
    gear(Kind::Helmet, "SW.Item.WellspringHelmet", "Sifter Hood", 68, unique("SW.Item.WellspringHelmet_Unique", "Mad Sifter Mask", 68, Some(("SW.Effect.Saboteur", 1.0, "SW.EffectTemplate.Saboteur.Unique")))),
    gear(Kind::Leggings, "SW.Item.WellspringLeggings", "Sifter Leggings", 68, unique("SW.Item.WellspringLeggings_Unique", "Mad Sifter Slacks", 68, Some(("SW.Effect.StatusBuff", 1.2, "SW.EffectTemplate.StatusBuff.Unique")))),
    gear(Kind::Chest, "SW.Item.WellspringChest", "Sifter Robe", 68, unique("SW.Item.WellspringChest_Unique", "Mad Sifter Vest", 68, Some(("SW.Effect.Vestige", 0.25, "SW.EffectTemplate.Vestige.Unique")))),
    gear(Kind::Boots, "SW.Item.EvocationBoots", "Sorcerer Boots", 4, unique("SW.Item.EvocationBoots_Unique", "Alchemist Loafers", 4, Some(("SW.Effect.SoulMax", 1.5, "SW.EffectTemplate.BagOfSouls.Unique")))),
    gear(Kind::Helmet, "SW.Item.EvocationHelmet", "Sorcerer Hat", 4, unique("SW.Item.EvocationHelmet_Unique", "Alchemist Top Hat", 4, Some(("SW.Effect.Expand", 0.55, "SW.EffectTemplate.Expand.Unique")))),
    gear(Kind::Leggings, "SW.Item.EvocationLeggings", "Sorcerer Leggings", 4, unique("SW.Item.EvocationLeggings_Unique", "Alchemist Trousers", 4, Some(("SW.Effect.ArtifactHealing", 0.06, "SW.EffectTemplate.ArtifactHealing.Unique")))),
    gear(Kind::Chest, "SW.Item.EvocationChest", "Sorcerer Robe", 4, unique("SW.Item.EvocationChest_Unique", "Alchemist Overcoat", 4, Some(("SW.Effect.Vestige", 0.25, "SW.EffectTemplate.Vestige.Unique")))),
    gear(Kind::Boots, "SW.Item.FrostRimeBoots", "Steel Wool Boots", 12, unique("SW.Item.FrostRimeBoots_Unique", "Rimefrost Plodders", 12, Some(("SW.Effect.Saboteur", 1.0, "SW.EffectTemplate.Saboteur.Unique")))),
    gear(Kind::Helmet, "SW.Item.FrostRimeHelmet", "Steel Wool Cap", 12, unique("SW.Item.FrostRimeHelmet_Unique", "Rimefrost Icecap", 12, Some(("SW.Effect.FrostFocus", 0.3, "SW.EffectTemplate.FrostFocus.Unique")))),
    gear(Kind::Leggings, "SW.Item.FrostRimeLeggings", "Steel Wool Leggings", 12, unique("SW.Item.FrostRimeLeggings_Unique", "Rimefrost Longjohns", 12, Some(("SW.Effect.SweepingEdge", 0.5, "SW.EffectTemplate.SweepingEdge.Unique")))),
    gear(Kind::Chest, "SW.Item.FrostRimeChest", "Steel Wool Sweater", 12, unique("SW.Item.FrostRimeChest_Unique", "Rimefrost Armor", 12, None)),
    gear(Kind::Chest, "SW.Item.HewnBarkChest", "Treehugger Chestplate", 96, unique("SW.Item.HewnBarkChest_Unique", "Woodsprite Barkpiece", 96, Some(("SW.Effect.HealthBoost", 1.3, "SW.EffectTemplate.HealthBoost.Unique")))),
    gear(Kind::Boots, "SW.Item.HewnBarkBoots", "Treehugger Clogs", 96, unique("SW.Item.HewnBarkBoots_Unique", "Woodsprite Root Boots", 96, Some(("SW.Effect.Reconstruction", -0.35, "SW.EffectTemplate.Reconstruction.Unique")))),
    gear(Kind::Leggings, "SW.Item.HewnBarkLeggings", "Treehugger Leggings", 96, unique("SW.Item.HewnBarkLeggings_Unique", "Woodsprite Trunks", 96, Some(("SW.Effect.Thorns", 1.0, "SW.EffectTemplate.Thorns.Unique")))),
    gear(Kind::Helmet, "SW.Item.HewnBarkHelmet", "Treehugger Mask", 96, unique("SW.Item.HewnBarkHelmet_Unique", "Woodsprite Crown", 96, Some(("SW.Effect.Friendship", -0.2, "SW.EffectTemplate.Friendship.Unique")))),
    gear(Kind::Boots, "SW.Item.WolfclutchBoots", "Wolfpack Boots", 32, unique("SW.Item.WolfclutchBoots_Unique", "Packleader Paws", 32, Some(("SW.Effect.ArrowBurst", 0.5, "SW.EffectTemplate.ArrowBurst.Unique")))),
    gear(Kind::Helmet, "SW.Item.WolfclutchHelmet", "Wolfpack Hood", 32, unique("SW.Item.WolfclutchHelmet_Unique", "Packleader Muzzle", 32, None)),
    gear(Kind::Chest, "SW.Item.WolfclutchChest", "Wolfpack Jacket", 32, unique("SW.Item.WolfclutchChest_Unique", "Packleader Hide", 32, Some(("SW.Effect.BeastBoss", 0.4, "SW.EffectTemplate.BeastBoss.Unique")))),
    gear(Kind::Leggings, "SW.Item.WolfclutchLeggings", "Wolfpack Leggings", 32, unique("SW.Item.WolfclutchLeggings_Unique", "Packleader Fur Chaps", 32, Some(("SW.Effect.FriendsForever", -0.2, "SW.EffectTemplate.FriendsForever.Unique")))),
    plain(Kind::Artifact, "SW.Item.Artifact.WarBanner", "Battle Banner", 97, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FireBracelet", "Blaze Bangle", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.PoisonBracelet", "Blight Bangle", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FrostBracelet", "Blizzard Bangle", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FlameSceptre", "Cinder Scepter", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.LightningQuiver", "Conductive Quiver", 0, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.CorruptedBeacon", "Corrupted Beacon", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.CorruptedSeeds", "Corrupted Seeds", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.CreeperCandle", "Creeper Candle", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.DeathcapMushroom", "Death Cap Mushroom", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.CarapaceOcarina", "Echo Ocarina", 8, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.ConductiveBracelet", "Electric Bangle", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.SmokeBomb", "Ender Fog", 16, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FightersFife", "Fighter's Flute", 49, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.MaimingMushroom", "Fighting Fungus", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FireworkQuiver", "Firework Arrow", 0, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FlameQuiver", "Flaming Quiver", 0, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.FrostQuiver", "Freezing Quiver", 0, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Grindstone", "Grindstone", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Honeypot", "Honey Dipper", 36, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.RallyingHorn", "Humbling Horn", 104, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.LightningRod", "Lightning Rod", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.PicnicBlanket", "Picnic Basket", 64, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Satchel.Fire", "Pouch of Ember", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Satchel.Freezing", "Pouch of Frost", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Satchel.Poison", "Pouch of Poison", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Satchel.Conductive", "Pouch of Thunder", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.Powershaker", "Powershaker", 1, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.RedstoneMines", "Redstone Mine Launcher", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.SoulHarvester", "Soul Harvester", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.HasteMushroom", "Tempo Truffle", 16, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.TotemOfCasting", "Totem of Casting", 68, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.TotemOfRegeneration", "Totem of Regeneration", 96, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.TotemOfShielding", "Totem of Shielding", 72, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.IronHideLute", "Turtle Master's Mandolin", 8, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.PoisonQuiver", "Venomous Quiver", 0, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.WardingChimes", "Warding Chimes", 8, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.WarriorsDrums", "Warrior Drums", 17, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.BlizzardStaff", "Winter Staff", 4, Levels::None),
    plain(Kind::Artifact, "SW.Item.Artifact.WitchesBrew", "Witch Brew", 4, Levels::None),
    gear(Kind::Melee, "SW.Item.Axe", "Axe", 34, unique("SW.Item.Axe_Unique1", "Hunter's Hatchet", 34, None)),
    gear(Kind::Melee, "SW.Item.Hammer", "Battle Hammer", 72, unique("SW.Item.Hammer_Unique1", "Emerald Hammer", 72, Some(("SW.Effect.Opulence", 0.05, "SW.EffectTemplate.Opulence.Unique")))),
    gear(Kind::Melee, "SW.Item.Battlestaff", "Battlestaff", 4, unique("SW.Item.Battlestaff_Unique1", "Elemental Staff", 4, Some(("SW.Effect.ElementalHit", 1.0, "SW.EffectTemplate.ElementalHit.Unique")))),
    gear(Kind::Melee, "SW.Item.Claymore", "Claymore", 9, unique("SW.Item.Claymore_Unique1", "Slaymore", 9, None)),
    gear(Kind::Melee, "SW.Item.GiantClub", "Clobberer", 8, unique("SW.Item.GiantClub_Unique1", "Redstone Wrecker", 8, Some(("SW.Enchantment.FireAspect", 1.0, "SW.Enchantment.FlameBelch.Unique")))),
    gear(Kind::Melee, "SW.Item.CurvedGreatsword", "Cookiecutter", 17, unique("SW.Item.CurvedGreatsword_Unique1", "Lullaby Blade", 68, Some(("SW.Effect.SoulCurse", 1.0, "SW.EffectTemplate.SoulCurse")))),
    gear(Kind::Melee, "SW.Item.Daggers", "Double Daggers", 66, unique("SW.Item.Daggers_Unique1", "Venomous Fangs", 16, Some(("SW.Effect.PoisonFocus", 0.2, "SW.EffectTemplate.PoisonFocus.Unique")))),
    gear(Kind::Melee, "SW.Item.Sickles", "Double Sickles", 48, unique("SW.Item.Sickles_Unique1", "Sift Sickles", 48, Some(("SW.Effect.HealingFocus", 0.5, "SW.EffectTemplate.HealingFocus.Unique")))),
    gear(Kind::Melee, "SW.Item.Gauntlet", "Gauntlets", 1, unique("SW.Item.Gauntlet_Unique1", "Prime Enchanter's Gauntlets", 1, Some(("SW.Enchantment.MaulerDive", 1.0, "SW.Enchantment.MaulerDive")))),
    gear(Kind::Melee, "SW.Item.Glaive", "Glaive", 8, unique("SW.Item.Glaive_Unique1", "Golden Glaive", 8, Some(("SW.Effect.Vanguard", 0.6, "SW.EffectTemplate.Vanguard.Unique")))),
    gear(Kind::Melee, "SW.Item.GreatAxe", "Greataxe", 65, unique("SW.Item.GreatAxe_Unique1", "Awesomeaxe", 65, Some(("SW.Effect.StatusOnHit.Strength", 0.06, "SW.EffectTemplate.StrenghteningStrike.Unique")))),
    gear(Kind::Melee, "SW.Item.Greatsword", "Greatsword", 9, unique("SW.Item.Greatsword_Unique1", "The Darkshard", 9, Some(("SW.Enchantment.GravityPulse", 0.0, "SW.Enchantment.GravityPulse.Unique")))),
    gear(Kind::Melee, "SW.Item.StraightSword", "Longsword", 4, unique("SW.Item.StraightSword_Unique1", "Frostbiter", 4, None)),
    gear(Kind::Melee, "SW.Item.Mace", "Mace", 40, unique("SW.Item.Mace_Unique1", "Carapace Mace", 40, Some(("SW.Effect.Finesse", 0.35, "SW.EffectTemplate.Finesse.Unique")))),
    gear(Kind::Melee, "SW.Item.Cleaver", "Meat Cleaver", 96, unique("SW.Item.Cleaver_Unique1", "Cacaphonous Cleaver", 96, Some(("SW.Effect.AnimaConduit", 0.07, "SW.EffectTemplate.AnimaConduit.Unique")))),
    gear(Kind::Melee, "SW.Item.GiantMallet", "Mob Mallet", 8, unique("SW.Item.GiantMallet_Unique1", "Monster Masher", 8, Some(("SW.Effect.Protection", -0.25, "SW.Effecttemplate.Protection.Unique")))),
    gear(Kind::Melee, "SW.Item.Pickaxe", "Pickaxe", 64, unique("SW.Item.Pickaxe_Unique1", "The Prospector's Pick", 64, Some(("SW.Effect.EmeraldsIncrease", 0.2, "SW.EffectTemplate.Prospector.Unique")))),
    gear(Kind::Melee, "SW.Item.Pike", "Pike", 34, unique("SW.Item.Pike_Unique1", "Stormcaller", 4, Some(("SW.Effect.LightningFocus", 0.25, "SW.EffectTemplate.LightningFocus.Unique")))),
    gear(Kind::Melee, "SW.Item.Rapier", "Rapier", 80, unique("SW.Item.Rapier_Unique1", "The Thousand Cuts", 16, Some(("SW.Effect.RapidStrike", 0.3, "SW.EffectTemplate.RapidStrike.Unique")))),
    gear(Kind::Melee, "SW.Item.CurvedLongsword", "Riftslasher", 1, unique("SW.Item.CurvedLongsword_Unique1", "Pride of the Plains", 1, Some(("SW.Effect.Duelist", 0.4, "SW.EffectTemplate.Duelist.Unique")))),
    gear(Kind::Melee, "SW.Item.Sabre", "Sabre", 65, unique("SW.Item.Sabre_Unique1", "Rascal's Razor", 17, Some(("SW.Effect.RollCooldown", 0.4, "SW.EffectTemplate.Acrobat.Unique")))),
    gear(Kind::Melee, "SW.Item.Scythe", "Scythe", 4, unique("SW.Item.Scythe_Unique1", "Soul Reaper", 4, Some(("SW.Effect.SoulGatherMultiply", 0.6, "SW.EffectTemplate.SoulSiphon.Unique")))),
    gear(Kind::Melee, "SW.Item.ShortSpear", "Short Spear", 34, unique("SW.Item.ShortSpear_Unique1", "Spectral Spear", 34, Some(("SW.Enchantment.PhantomLance", 1.0, "SW.Enchantment.PhantomLance")))),
    gear(Kind::Melee, "SW.Item.Shovel", "Shovel", 72, unique("SW.Item.Shovel_Unique1", "Diamond Shovel", 72, Some(("SW.Enchantment.Shockwave", 1.0, "SW.Enchantment.Shockwave.Unique")))),
    gear(Kind::Melee, "SW.Item.Sword", "Sword", 1, unique("SW.Item.Sword_Unique1", "The Burning Blade", 1, Some(("SW.Effect.FireFocus", 0.2, "SW.EffectTemplate.FireFocus.Unique")))),
    gear(Kind::Melee, "SW.Item.MoonSword", "Tidal Sickle", 4, unique("SW.Item.MoonSword_Unique1", "Lunar Sickle", 4, Some(("SW.Effect.Reeling", 0.6, "SW.EffectTemplate.Reeling.Unique")))),
    gear(Kind::Melee, "SW.Item.Dagger", "Twilight Dagger", 4, unique("SW.Item.Dagger_Unique1", "Sculker's Bane", 20, Some(("SW.Effect.SoulFocus", 0.2, "SW.EffectTemplate.SoulFocus.Unique")))),
    gear(Kind::Melee, "SW.Item.WarHammer", "War Hammer", 8, unique("SW.Item.WarHammer_Unique1", "Heartbreaker", 8, Some(("SW.Effect.ExplosiveStrike", 1.0, "SW.EffectTemplate.ExplosiveStrike.Unique")))),
    gear(Kind::Melee, "SW.Item.Claws", "Wolf Claws", 48, unique("SW.Item.Claws_Unique1", "Sculker Claws", 48, Some(("SW.Enchantment.ClawingShadow.Unique", 0.08, "SW.Enchantment.ClawingShadow.Unique")))),
    gear(Kind::Ranged, "SW.Item.Bow", "Bow", 0, unique("SW.Item.Bow_Unique1", "Ranger's Promise", 0, Some(("SW.Effect.EagleEye", 0.25, "SW.EffectTemplate.EagleEye.Unique")))),
    gear(Kind::Ranged, "SW.Item.Crossbow", "Crossbow", 1, unique("SW.Item.Crossbow_Unique1", "The Shackler", 1, Some(("SW.Effect.Chains", 0.3, "SW.EffectTemplate.Chains.Unique")))),
    gear(Kind::Ranged, "SW.Item.DualCrossbow", "Dual Crossbows", 20, unique("SW.Item.DualCrossbow_Unique1", "Double Crossers", 20, Some(("SW.Enchantment.Dynamo", 0.5, "SW.Enchantment.Dynamo.Unique")))),
    gear(Kind::Ranged, "SW.Item.Greatbow", "Greatbow", 3, unique("SW.Item.Greatbow_Unique1", "Humbler Heartstring", 11, Some(("SW.Enchantment.Piercing", 10.0, "SW.Enchantment.Piercing.Unique")))),
    gear(Kind::Ranged, "SW.Item.HeavyCrossbow", "Heavy Crossbow", 9, unique("SW.Item.HeavyCrossbow_Unique1", "The Close Ranger", 9, Some(("SW.Effect.PointBlank", 1.0, "SW.EffectTemplate.PointBlank.Unique")))),
    gear(Kind::Ranged, "SW.Item.Longbow", "Longbow", 2, unique("SW.Item.Longbow_Unique1", "Creaking's Reach", 2, Some(("SW.Effect.Sniper", 1.0, "SW.EffectTemplate.Sniper.Unique")))),
    gear(Kind::Ranged, "SW.Item.Powerbow", "Powerbow", 3, unique("SW.Item.Powerbow_Unique1", "Paragon", 3, Some(("SW.Effect.Power", 0.3, "SW.EffectTemplate.Power.Unique")))),
    gear(Kind::Ranged, "SW.Item.RapidCrossbow", "Rapid Crossbow", 18, unique("SW.Item.RapidCrossbow_Unique1", "The Cross Pollinator", 18, Some(("SW.Effect.Hairtrigger", 0.4, "SW.EffectTemplate.Hairtrigger.Unique")))),
    gear(Kind::Ranged, "SW.Item.ScatterCrossbow", "Scatter Crossbow", 96, unique("SW.Item.ScatterCrossbow_Unique1", "Harp Crossbow", 96, Some(("SW.Effect.MultiShot", 0.6, "SW.EffectTemplate.MultiShot.Unique")))),
    gear(Kind::Ranged, "SW.Item.Shortbow", "Shortbow", 18, unique("SW.Item.Shortbow_Unique1", "Shooting Star", 18, Some(("SW.Effect.Sidestep", 0.2, "SW.EffectTemplate.Sidestep.Unique")))),
    gear(Kind::Ranged, "SW.Item.Trickbow", "Trickbow", 16, unique("SW.Item.Trickbow_Unique1", "Phantom Wing", 16, Some(("SW.Effect.Jumpshot", 0.06, "SW.EffectTemplate.Jumpshot.Unique")))),
    plain(Kind::Talisman, "SW.Item.Talisman.RangedBuff", "Amethyst Lens", 0, Levels::Effects([("SW.Effect.Power", 0.1, "SW.EffectTemplate.RangedBuff.I"), ("SW.Effect.Power", 0.15, "SW.EffectTemplate.RangedBuff.II"), ("SW.Effect.Power", 0.25, "SW.EffectTemplate.RangedBuff.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.RollingCooldown", "Armadillo Amulet", 0, Levels::Effects([("SW.Effect.RollCooldown", 0.2, "SW.EffectTemplate.RollingCooldown.I"), ("SW.Effect.RollCooldown", 0.25, "SW.EffectTemplate.RollingCooldown.II"), ("SW.Effect.RollCooldown", 0.45, "SW.EffectTemplate.RollingCooldown.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.EmeraldIncrease", "Emerald of Good Fortune", 0, Levels::Effects([("SW.Effect.EmeraldsIncrease", 0.1, "SW.EffectTemplate.EmeraldIncrease.I"), ("SW.Effect.EmeraldsIncrease", 0.2, "SW.EffectTemplate.EmeraldIncrease.II"), ("SW.Effect.EmeraldsIncrease", 0.25, "SW.EffectTemplate.EmeraldIncrease.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.ArtifactCooldown", "Essence of Efficiency", 0, Levels::Effects([("SW.Effect.Cooldown", -0.04, "SW.EffectTemplate.ArtifactCooldown.I"), ("SW.Effect.Cooldown", -0.08, "SW.EffectTemplate.ArtifactCooldown.II"), ("SW.Effect.Cooldown", -0.14, "SW.EffectTemplate.ArtifactCooldown.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.Brawling", "Fist of Iron", 0, Levels::Effects([("SW.Effect.Sharpness", 0.1, "SW.EffectTemplate.Brawling.I"), ("SW.Effect.Sharpness", 0.2, "SW.EffectTemplate.Brawling.II"), ("SW.Effect.Sharpness", 0.35, "SW.EffectTemplate.Brawling.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.PotionCooldown", "Glowstone Flask", 0, Levels::Effects([("SW.Effect.PotionCooldown", -0.1, "SW.EffectTemplate.PotionCooldown.I"), ("SW.Effect.PotionCooldown", -0.15, "SW.EffectTemplate.PotionCooldown.II"), ("SW.Effect.PotionCooldown", -0.25, "SW.EffectTemplate.PotionCooldown.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.IronGolem", "Golem Kit", 0, Levels::Companion("SW.Talisman.IronGolem.Level.")),
    plain(Kind::Talisman, "SW.Item.Talisman.Healing", "Healing Heart", 0, Levels::Effects([("SW.Effect.Regeneration", 0.01, "SW.EffectTemplate.Healing.I"), ("SW.Effect.Regeneration", 0.03, "SW.EffectTemplate.Healing.II"), ("SW.Effect.Regeneration", 0.05, "SW.EffectTemplate.Healing.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.DropChance", "Looter's Charm", 0, Levels::Effects([("SW.Effect.DropChance", 0.01, "SW.EffectTemplate.DropChance.I"), ("SW.Effect.DropChance", 0.02, "SW.EffectTemplate.DropChance.II"), ("SW.Effect.DropChance", 0.04, "SW.EffectTemplate.DropChance.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.DoubleDrop", "Lucky Clover", 0, Levels::Effects([("SW.Effect.Looting", 0.02, "SW.EffectTemplate.DoubleDrop.I"), ("SW.Effect.Looting", 0.04, "SW.EffectTemplate.DoubleDrop.II"), ("SW.Effect.Looting", 0.07, "SW.EffectTemplate.DoubleDrop.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.SpeedIncrement", "Medallion of Momentum", 0, Levels::Effects([("SW.Effect.SpeedIncrement", 1.0, "SW.EffectTemplate.SpeedIncrement.I"), ("SW.Effect.SpeedIncrement", 2.0, "SW.EffectTemplate.SpeedIncrement.II"), ("SW.Effect.SpeedIncrement", 3.0, "SW.EffectTemplate.SpeedIncrement.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.Plummeting", "Ocelot's Paw", 0, Levels::Effects([("SW.Effect.Plummeting", 1.1, "SW.EffectTemplate.Plummeting.I"), ("SW.Effect.Plummeting", 1.2, "SW.EffectTemplate.Plummeting.II"), ("SW.Effect.Plummeting", 1.35, "SW.EffectTemplate.Plummeting.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.Prickle", "Prickle's Mark", 0, Levels::Companion("SW.Talisman.Prickle.Level.")),
    plain(Kind::Talisman, "SW.Item.Talisman.StatusBuff", "Sculk Badge", 0, Levels::Effects([("SW.Effect.StatusBuff", 1.1, "SW.EffectTemplate.StatusBuff.I"), ("SW.Effect.StatusBuff", 1.15, "SW.EffectTemplate.StatusBuff.II"), ("SW.Effect.StatusBuff", 1.25, "SW.EffectTemplate.StatusBuff.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.HealthBoost", "Sigil of Beeswax", 0, Levels::Effects([("SW.Effect.HealthBoost", 1.2, "SW.EffectTemplate.HealthBoost.I"), ("SW.Effect.HealthBoost", 1.25, "SW.EffectTemplate.HealthBoost.II"), ("SW.Effect.HealthBoost", 1.35, "SW.EffectTemplate.HealthBoost.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.SoulCapacity", "Soul Chip", 0, Levels::Effects([("SW.Effect.SoulMax", 1.15, "SW.EffectTemplate.SoulCapacity.I"), ("SW.Effect.SoulMax", 1.2, "SW.EffectTemplate.SoulCapacity.II"), ("SW.Effect.SoulMax", 1.35, "SW.EffectTemplate.SoulCapacity.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.Wolf", "Tasty Bone", 0, Levels::Companion("SW.Talisman.Wolf.Level.")),
    plain(Kind::Talisman, "SW.Item.Talisman.HealthyStrike", "Tendrils of the Sprout", 0, Levels::Effects([("SW.Effect.HealthyStrike", 1.0, "SW.EffectTemplate.HealthyStrike.I"), ("SW.Effect.HealthyStrike", 2.0, "SW.EffectTemplate.HealthyStrike.II"), ("SW.Effect.HealthyStrike", 3.0, "SW.EffectTemplate.HealthyStrike.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.ExperienceIncrease", "The Eye of Experience", 0, Levels::Effects([("SW.Effect.ExperienceIncrease", 1.04, "SW.EffectTemplate.ExperienceIncrease.I"), ("SW.Effect.ExperienceIncrease", 1.06, "SW.EffectTemplate.ExperienceIncrease.II"), ("SW.Effect.ExperienceIncrease", 1.1, "SW.EffectTemplate.ExperienceIncrease.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.FiringEmeralds", "Thrifty Pendant", 0, Levels::Effects([("SW.Effect.FiringEmerald", 1.0, "SW.EffectTemplate.FiringEmerald.I"), ("SW.Effect.FiringEmerald", 1.75, "SW.EffectTemplate.FiringEmerald.II"), ("SW.Effect.FiringEmerald", 2.0, "SW.EffectTemplate.FiringEmerald.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.AmmoCapacity", "Twig of Dark Oak", 0, Levels::Effects([("SW.Effect.AmmoCapacity", 1.2, "SW.EffectTemplate.AmmoCapacity.I"), ("SW.Effect.AmmoCapacity", 1.4, "SW.EffectTemplate.AmmoCapacity.II"), ("SW.Effect.AmmoCapacity", 1.6, "SW.EffectTemplate.AmmoCapacity.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.SoulGather", "Twisted Tooth", 0, Levels::Effects([("SW.Effect.SoulGather", 0.4, "SW.EffectTemplate.SoulGather.I"), ("SW.Effect.SoulGather", 0.8, "SW.EffectTemplate.SoulGather.II"), ("SW.Effect.SoulGather", 1.4, "SW.EffectTemplate.SoulGather.III")])),
    plain(Kind::Talisman, "SW.Item.Talisman.Wobble", "Wobblestone", 0, Levels::Companion("SW.Talisman.Wobble.Level.")),
    plain(Kind::Talisman, "sw.Item.Talisman.Llama", "Wonderful Wheat", 0, Levels::Companion("SW.Talisman.Llama.Level.")),
    plain(Kind::Book, "SW.Item.EnchantmentBook.SoulInfusedPotion", "Ancient Alchemy", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Arcane", "Artifact Amplifier", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.PotionBarrier", "Barrier Brew", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.MultiPotion", "Bottomless Brew", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.PotionSharing", "Buddy Brew", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.ChainReaction", "Chain Reaction", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Unstoppable", "Cow Stampede", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Blowback", "Crash Landing", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.CriticalQuiver", "Critical Quiver", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Dynamo", "Dynamo", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Borealis", "Ender Mines", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.ExpandedQuiver", "Ender Quiver", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.FireAspect", "Fire Aspect", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.FrostCrescent", "Frost Crescent", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.GravityPulse", "Gravity Pulse", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Radiance", "Healing Smite", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.HealthSynergy", "Health Synergy", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Channeling", "Lightning Surge", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Piercing", "Piercing", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.PoisonFog", "Poison Fog", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.LingeringPower", "Power Amplifier", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Ricochet", "Ricochet", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.ShadowStrike", "Shadowcloak", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.GuardingStrike", "Shielding Smite", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Shockwave", "Shockwave", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.MultiRoll", "Somersault", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.SoulAspect", "Soul Blast", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.SpringLoaded", "Springload", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Swirling", "Swirling", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.TempoTheft", "Tempo Theft", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.Thundering", "Thundering", 0, Levels::None),
    plain(Kind::Book, "SW.Item.EnchantmentBook.BurstBowstring", "Tumbleshot", 0, Levels::None),
];

/// What an effect is rolled on besides gear of its archetypes.
pub const WEAPONS: u8 = 1;
pub const ARTIFACTS: u8 = 2;
pub const ANY: u8 = 4;

/// Rolled effects: id, template without its tier, name, `WEAPONS`/`ARTIFACTS`/`ANY`, archetypes,
/// and the strength at tiers I to III.
pub type Effect = (&'static str, &'static str, &'static str, u8, u8, [f64; 3]);
pub const EFFECTS: &[Effect] = &[
    ("SW.Effect.ArrowBurst", "SW.EffectTemplate.ArrowBurst", "Bowyer", 0, 2, [0.2, 0.25, 0.3]),
    ("SW.Effect.BeastBoss", "SW.EffectTemplate.BeastBoss", "Pack Leader", 0, 32, [0.2, 0.25, 0.3]),
    ("SW.Effect.Chains", "SW.EffectTemplate.Chains", "Shackler", 0, 64, [0.1, 0.15, 0.25]),
    ("SW.Effect.Committed", "SW.EffectTemplate.Committed", "Bounty Hunter", 0, 17, [0.2, 0.25, 0.3]),
    ("SW.Effect.Constitution", "SW.EffectTemplate.Constitution", "Recovery", 0, 8, [0.1, 0.2, 0.3]),
    ("SW.Effect.Cooldown", "SW.EffectTemplate.Cooldown", "Cooldown", 2, 4, [-0.1, -0.15, -0.2]),
    ("SW.Effect.CriticalEdge", "SW.EffectTemplate.CriticalEdge", "Critical Edge", 1, 0, [0.1, 0.2, 0.3]),
    ("SW.Effect.CriticalHit", "SW.EffectTemplate.CriticalHit", "Critical Hit", 1, 0, [0.05, 0.1, 0.15]),
    ("SW.Effect.Deflect", "SW.EffectTemplate.Deflect", "Deflection", 0, 16, [0.1, 0.15, 0.2]),
    ("SW.Effect.Desperation", "SW.EffectTemplate.Desperation", "Persistence", 1, 0, [0.1, 0.15, 0.2]),
    ("SW.Effect.Duelist", "SW.EffectTemplate.Duelist", "Duelist", 0, 1, [0.2, 0.25, 0.3]),
    ("SW.Effect.EagleEye", "SW.EffectTemplate.EagleEye", "Aim", 0, 2, [0.1, 0.15, 0.2]),
    ("SW.Effect.ElementalProtection", "SW.EffectTemplate.ElementalProtection", "Elemental Protection", 0, 4, [-0.1, -0.15, -0.2]),
    ("SW.Effect.EmeraldsIncrease", "SW.EffectTemplate.Prospector", "Prospector", 4, 0, [0.05, 0.1, 0.15]),
    ("SW.Effect.Expand", "SW.EffectTemplate.Expand", "Totem Radius", 0, 64, [0.2, 0.3, 0.4]),
    ("SW.Effect.Finesse", "SW.EffectTemplate.Finesse", "Finesse", 0, 17, [0.15, 0.25, 0.35]),
    ("SW.Effect.FireFocus", "SW.EffectTemplate.FireFocus", "Pyromancer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.FriendsForever", "SW.EffectTemplate.FriendsForever", "Veterinarian", 0, 32, [-0.05, -0.1, -0.15]),
    ("SW.Effect.Friendship", "SW.EffectTemplate.Friendship", "Shepherd", 0, 32, [-0.05, -0.1, -0.15]),
    ("SW.Effect.FrostFocus", "SW.EffectTemplate.FrostFocus", "Cryomancer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.Gambler", "SW.EffectTemplate.Gambler", "Assassin", 0, 16, [0.1, 0.15, 0.2]),
    ("SW.Effect.HealingFocus", "SW.EffectTemplate.HealingFocus", "Healer", 0, 96, [0.25, 0.35, 0.5]),
    ("SW.Effect.Knockback", "SW.EffectTemplate.Knockback", "Knockback", 1, 0, [0.15, 0.2, 0.3]),
    ("SW.Effect.LightningFocus", "SW.EffectTemplate.LightningFocus", "Electromancer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.Looting", "SW.EffectTemplate.Looting", "Looter", 4, 0, [0.2, 0.4, 0.6]),
    ("SW.Effect.Lucky", "SW.EffectTemplate.Lucky", "Luck", 4, 0, [0.1, 0.15, 0.2]),
    ("SW.Effect.MasterMarksman", "SW.EffectTemplate.MasterMarksman", "Marksman", 0, 18, [0.15, 0.2, 0.25]),
    ("SW.Effect.MasterStrike", "SW.EffectTemplate.MasterStrike", "Strength", 0, 17, [0.15, 0.2, 0.25]),
    ("SW.Effect.MultiShot", "SW.EffectTemplate.MultiShot", "Ranger", 0, 2, [0.2, 0.3, 0.4]),
    ("SW.Effect.Opportunist", "SW.EffectTemplate.Opportunist", "Bully", 0, 64, [0.25, 0.35, 0.5]),
    ("SW.Effect.Opulence", "SW.EffectTemplate.Opulence", "Raider", 4, 0, [0.01, 0.02, 0.03]),
    ("SW.Effect.PointBlank", "SW.EffectTemplate.PointBlank", "Point Blank", 0, 8, [0.25, 0.5, 0.75]),
    ("SW.Effect.PoisonFocus", "SW.EffectTemplate.PoisonFocus", "Venomancer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.PotionCooldown", "SW.EffectTemplate.PotionMaster", "Potion Maker", 0, 72, [-0.05, -0.1, -0.2]),
    ("SW.Effect.Power", "SW.EffectTemplate.Power", "Impact", 1, 0, [0.1, 0.2, 0.3]),
    ("SW.Effect.Precision", "SW.EffectTemplate.Precision", "Precision", 0, 1, [0.1, 0.15, 0.2]),
    ("SW.Effect.ProjectileProtection", "SW.EffectTemplate.ProjectileProtection", "Projectile Protection", 0, 11, [-0.1, -0.15, -0.2]),
    ("SW.Effect.Protection", "SW.EffectTemplate.Protection", "Protection", 0, 9, [-0.1, -0.15, -0.2]),
    ("SW.Effect.RapidStrike", "SW.EffectTemplate.RapidStrike", "Swiftness", 0, 1, [0.1, 0.15, 0.2]),
    ("SW.Effect.Reconstruction", "SW.EffectTemplate.Reconstruction", "Fletcher", 0, 2, [-0.15, -0.2, -0.25]),
    ("SW.Effect.Reeling", "SW.EffectTemplate.Reeling", "Momentum", 0, 8, [0.2, 0.3, 0.4]),
    ("SW.Effect.Regeneration", "SW.EffectTemplate.Regeneration", "Regeneration", 0, 8, [0.05, 0.075, 0.1]),
    ("SW.Effect.Resilience", "SW.EffectTemplate.Resilience", "Resilience", 0, 8, [-0.2, -0.25, -0.3]),
    ("SW.Effect.RollCooldown", "SW.EffectTemplate.Acrobat", "Acrobat", 0, 16, [0.1, 0.15, 0.25]),
    ("SW.Effect.Saboteur", "SW.EffectTemplate.Saboteur", "Tainted", 0, 64, [0.4, 0.6, 0.8]),
    ("SW.Effect.ShadowWalk", "SW.EffectTemplate.ShadowWalk", "Stealth", 0, 16, [0.2, 0.25, 0.35]),
    ("SW.Effect.Sharpness", "SW.EffectTemplate.Sharpness", "Sharpness", 1, 0, [0.1, 0.2, 0.3]),
    ("SW.Effect.Sidestep", "SW.EffectTemplate.Sidestep", "Evasion", 0, 18, [0.1, 0.15, 0.2]),
    ("SW.Effect.Sniper", "SW.EffectTemplate.Sniper", "Sniper", 0, 2, [0.25, 0.5, 0.75]),
    ("SW.Effect.SoulFocus", "SW.EffectTemplate.SoulFocus", "Soulmancer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.SoulGatherMultiply", "SW.EffectTemplate.SoulSiphon", "Reaper", 0, 100, [0.25, 0.35, 0.45]),
    ("SW.Effect.SoulMax", "SW.EffectTemplate.BagOfSouls", "Spiritual", 2, 4, [1.25, 1.3, 1.35]),
    ("SW.Effect.SpeedBoost", "SW.EffectTemplate.SpeedBoost", "Speed", 0, 2, [0.05, 0.1, 0.15]),
    ("SW.Effect.Supercharge", "SW.EffectTemplate.Supercharge", "Sharpshooter", 0, 2, [0.3, 0.35, 0.4]),
    ("SW.Effect.SweepingEdge", "SW.EffectTemplate.SweepingEdge", "Brawler", 0, 8, [0.2, 0.3, 0.4]),
    ("SW.Effect.SwiftSneak", "SW.EffectTemplate.SwiftSneak", "Prowler", 0, 16, [0.15, 0.2, 0.3]),
    ("SW.Effect.Thorns", "SW.EffectTemplate.Thorns", "Prickly", 0, 8, [0.5, 0.65, 0.8]),
    ("SW.Effect.Vanguard", "SW.EffectTemplate.Vanguard", "Vanguard", 0, 1, [0.2, 0.35, 0.5]),
    ("SW.Effect.Vestige", "SW.EffectTemplate.Vestige", "Sorcerer", 2, 4, [0.1, 0.15, 0.2]),
    ("SW.Effect.Vivify", "SW.EffectTemplate.Vivify", "Ally", 0, 96, [0.15, 0.3, 0.5]),
];

/// Where an enchantment goes.
pub const ON_MELEE: u8 = 1;
pub const ON_RANGED: u8 = 2;
pub const ON_ARMOR: u8 = 4;
pub const ON_CHEST: u8 = 8;

/// Enchantments: id, template without its tier, name, where they go, and the strength at each
/// tier (1 to 3) a save has shown.
pub type Enchantment = (&'static str, &'static str, &'static str, u8, &'static [(u8, f64)]);
pub const ENCHANTMENTS: &[Enchantment] = &[
    ("SW.Enchantment.Arcane", "SW.Enchantment.Arcane", "Artifact Amplifier", 4, &[(3, 9.0)]),
    ("SW.Enchantment.Blowback", "SW.Enchantment.Blowback", "Crash Landing", 1, &[(3, 0.5)]),
    ("SW.Enchantment.Borealis", "SW.Enchantment.Borealis", "Ender Mines", 3, &[(3, 0.287547)]),
    ("SW.Enchantment.BurstBowstring", "SW.Enchantment.BurstBowstring", "Tumbleshot", 4, &[(3, 1.5)]),
    ("SW.Enchantment.ChainReaction", "SW.Enchantment.ChainReaction", "Chain Reaction", 2, &[(3, 5.0)]),
    ("SW.Enchantment.Channeling", "SW.Enchantment.Channeling", "Lightning Surge", 1, &[(3, 3.0)]),
    ("SW.Enchantment.CriticalQuiver", "SW.Enchantment.CriticalQuiver", "Critical Quiver", 4, &[(3, 5.0)]),
    ("SW.Enchantment.Dynamo", "SW.Enchantment.Dynamo", "Dynamo", 4, &[(3, 0.4)]),
    ("SW.Enchantment.ExpandedQuiver", "SW.Enchantment.ExpandedQuiver", "Ender Quiver", 4, &[(2, 3.0), (3, 4.0)]),
    ("SW.Enchantment.FireAspect", "SW.Enchantment.FireAspect", "Fire Aspect", 1, &[(3, 1.0)]),
    ("SW.Enchantment.FrostCrescent", "SW.Enchantment.FrostCrescent", "Frost Crescent", 1, &[(3, 3.0)]),
    ("SW.Enchantment.GravityPulse", "SW.Enchantment.GravityPulse", "Gravity Pulse", 4, &[(3, 0.0)]),
    ("SW.Enchantment.HealthSynergy", "SW.Enchantment.HealthSynergy", "Health Synergy", 4, &[(1, 0.15), (3, 0.35)]),
    ("SW.Enchantment.LingeringPower", "SW.Enchantment.LingeringPower", "Power Amplifier", 4, &[(3, 0.244871)]),
    ("SW.Enchantment.MultiPotion", "SW.Enchantment.MultiPotion", "Bottomless Brew", 8, &[(3, 3.0)]),
    ("SW.Enchantment.MultiRoll", "SW.Enchantment.MultiRoll", "Somersault", 4, &[(2, 2.0), (3, 3.0)]),
    ("SW.Enchantment.Piercing", "SW.Enchantment.Piercing", "Piercing", 2, &[(1, 1.0), (3, 5.0)]),
    ("SW.Enchantment.PoisonFog", "SW.Enchantment.PoisonFog", "Poison Fog", 1, &[(3, 1.0)]),
    ("SW.Enchantment.PotionBarrier", "SW.Enchantment.PotionBarrier", "Barrier Brew", 4, &[(3, 6.0)]),
    ("SW.Enchantment.PotionSharing", "SW.Enchantment.PotionSharing", "Buddy Brew", 4, &[(3, 6.0)]),
    ("SW.Enchantment.Radiance", "SW.Enchantment.Radiance", "Healing Smite", 3, &[(1, 0.3), (3, 0.5)]),
    ("SW.Enchantment.Ricochet", "SW.Enchantment.Ricochet", "Ricochet", 2, &[(3, 3.0)]),
    ("SW.Enchantment.Shockwave", "SW.Enchantment.Shockwave", "Shockwave", 1, &[(3, 1.0)]),
    ("SW.Enchantment.SoulFireAspect", "SW.Enchantment.SoulFireAspect", "Soul Blast", 1, &[(3, 3.0)]),
    ("SW.Enchantment.SoulInfusedPotion", "SW.Enchantment.SoulInfusedPotion", "Ancient Alchemy", 4, &[(1, 0.5), (2, 0.6), (3, 0.85)]),
    ("SW.Enchantment.SpringLoaded", "SW.Enchantment.Springloaded", "Springload", 4, &[(3, 6.0)]),
    ("SW.Enchantment.Swirling", "SW.Enchantment.Swirling", "Swirling", 3, &[(3, 1.0)]),
    ("SW.Enchantment.TempoTheft", "SW.Enchantment.TempoTheft", "Tempo Theft", 3, &[(3, 0.5)]),
    ("SW.Enchantment.Thundering", "SW.Enchantment.Thundering", "Thundering", 3, &[(3, 0.5)]),
    ("SW.Enchantment.Unstoppable", "SW.Enchantment.Unstoppable", "Cow Stampede", 4, &[(3, 0.3)]),
];

/// The minecart stations: the save's mark, then region and place.
pub const STATIONS: &[(&str, &str)] = &[
    ("SW.MinecartStation.CarapaceA1.Border", "Carapace 1: Border"),
    ("SW.MinecartStation.CarapaceA1.Centre", "Carapace 1: Centre"),
    ("SW.MinecartStation.CarapaceA1.North", "Carapace 1: North"),
    ("SW.MinecartStation.DesertA1.Cliffs", "Desert 1: Cliffs"),
    ("SW.MinecartStation.DesertA1.Fortress", "Desert 1: Fortress"),
    ("SW.MinecartStation.DesertA1.Fortress2", "Desert 1: Fortress 2"),
    ("SW.MinecartStation.DesertA1.IceLagoon", "Desert 1: Ice Lagoon"),
    ("SW.MinecartStation.DesertA1.MountainX", "Desert 1: Mountain X"),
    ("SW.MinecartStation.DesertA1.TaigaBeach", "Desert 1: Taiga Beach"),
    ("SW.MinecartStation.Forest.A1.DangerZone", "Forest 1: Danger Zone"),
    ("SW.MinecartStation.ForestA1.NWPass", "Forest 1: NW Pass"),
    ("SW.MinecartStation.ForestA1.Outpost", "Forest 1: Outpost"),
    ("SW.MinecartStation.ForestA1.SpiderCaveExit", "Forest 1: Spider Cave Exit"),
    ("SW.MinecartStation.MeadowA1.BehindPortal", "Meadow 1: Behind Portal"),
    ("SW.MinecartStation.MeadowA1.SingersHaven", "Meadow 1: Singers Haven"),
    ("SW.MinecartStation.MeadowA1.SouthEast", "Meadow 1: South East"),
    ("SW.MinecartStation.MeadowA1.SouthWest", "Meadow 1: South West"),
    ("SW.MinecartStation.MeadowA2.Fortress", "Meadow 2: Fortress"),
    ("SW.MinecartStation.MeadowA2.Hilltop", "Meadow 2: Hilltop"),
    ("SW.MinecartStation.PlainsA1.Barn", "Plains 1: Barn"),
    ("SW.MinecartStation.PlainsA1.Border", "Plains 1: Border"),
    ("SW.MinecartStation.PlainsA2.Central", "Plains 2: Central"),
    ("SW.MinecartStation.PlainsA2.IllagerCamp", "Plains 2: Illager Camp"),
    ("SW.MinecartStation.PlainsA2.NorthWestBridge", "Plains 2: North West Bridge"),
    ("SW.MinecartStation.PlainsA2.SouthEastBridge", "Plains 2: South East Bridge"),
    ("SW.MinecartStation.PlainsA2.VillagerOasis", "Plains 2: Villager Oasis"),
    ("SW.MinecartStation.Town", "Town"),
];

pub const TIERS: [&str; 3] = ["I", "II", "III"];

pub const STATIC: &str = "SW.Item.Effect.Static";
pub const ROLLED: &str = "SW.Item.Effect.Rerollable";
pub const ENCHANTED: &str = "SW.Item.Effect.Enchantment";
pub const LEVELED: &str = "SW.Item.Effect.Upgradable";

pub fn effect(id: &str, strength: f64, template: &str, points: i64) -> Value {
    json!({
        "TypeTag": id,
        "Intensity": number(strength),
        "Quality": 0,
        "EnchantmentPointsInvested": points,
        "GeneratorData": { "GeneratorParentTemplate": template, "Locked": false },
    })
}

/// Whole numbers are saved without a decimal point.
pub fn number(x: f64) -> Value {
    if x.fract() == 0.0 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

pub fn batch(kind: &str, effects: Vec<Value>) -> Value {
    json!({ "TypeTag": kind, "EffectsInThisBatch": effects })
}

/// The levels a talisman carries with it.
pub fn levels(item: &Item) -> Vec<Value> {
    match &item.levels {
        Levels::None => vec![],
        Levels::Effects(e) => e.iter().map(|&(id, s, t)| json!({ "LevelEffects": [effect(id, s, t, 0)], "LevelTags": [] })).collect(),
        Levels::Companion(mark) => (1..=3).map(|n| json!({ "LevelEffects": [], "LevelTags": [format!("{mark}{n}")] })).collect(),
    }
}

/// A new item for the bag. Gear starts without rolled effects or an enchantment.
pub fn new_item(item: &Item, unique: Option<&Unique>, power: i64, level: i64, nanos: u128) -> Value {
    let gear = !matches!(item.kind, Kind::Talisman | Kind::Book);
    let levels = levels(item);
    let effects = match (unique.and_then(|u| u.own), levels.first()) {
        (Some((id, s, t)), _) => vec![batch(STATIC, vec![effect(id, s, t, 0)])],
        (None, Some(first)) => vec![batch(LEVELED, first["LevelEffects"].as_array().cloned().unwrap_or_default())],
        (None, None) => vec![],
    };
    // Any number does: it only tells two items of a kind apart.
    let seed = (nanos as u64 ^ (nanos >> 17) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    json!({
        "ItemData": {
            "TypeTag": unique.map_or(item.id, |u| u.id),
            "RarityTag": if !gear { "SW.Rarity.None" } else if unique.is_some() { "SW.Rarity.Unique" } else { "SW.Rarity.Common" },
            "Effects": effects,
            "ItemProgression": { "CurrentLevel": 0, "CurrentXP": 0, "ItemLevels": levels },
            "GeneratorData": {
                "GenesisRandomSeed": seed.max(1),
                "PowerGeneratorValues": {
                    "PlayerLevel": if gear { level } else { 1 },
                    "AreaThreatLevel": 1,
                    "RecommendedThreatLevel": 1,
                    "ThreatSliderOffset": 0,
                    "ItemPowerMin": if gear { power } else { 1 },
                    "ItemPowerMax": if gear { power } else { 11 },
                    "RNGRoll": 0,
                    "ItemPower": if gear { power } else { -1 },
                    "ItemPowerOriginal": if gear { power } else { 0 },
                },
            },
            "DynamicPropertyTags": ["SW.Item.Property.Dynamic.Unseen"],
            "TargetSlotOverride": "None",
            "PickupTimestamp": (nanos / 1_000_000_000) as u64,
            "EffectRerolls": 0,
        },
        "StackCount": 1,
        "EquippedSlot": "None",
        "MerchantItemSold": false,
        "MerchantDiscount": 0,
    })
}


/// The gear slots: the save's name, what fits, and the level that opens it.
pub const SLOTS: [(&str, Kind, i64); 12] = [
    ("SW.ItemSlot.Equipment.MeleeWeapon", Kind::Melee, 1),
    ("SW.ItemSlot.Equipment.RangedWeapon", Kind::Ranged, 1),
    ("SW.ItemSlot.Equipment.Armor.Helmet", Kind::Helmet, 1),
    ("SW.ItemSlot.Equipment.Armor.Chest", Kind::Chest, 1),
    ("SW.ItemSlot.Equipment.Armor.Leggings", Kind::Leggings, 1),
    ("SW.ItemSlot.Equipment.Armor.Boots", Kind::Boots, 1),
    ("SW.ItemSlot.Equipment.Artifact.Slot1", Kind::Artifact, 1),
    ("SW.ItemSlot.Equipment.Artifact.Slot2", Kind::Artifact, 5),
    ("SW.ItemSlot.Equipment.Artifact.Slot3", Kind::Artifact, 10),
    ("SW.ItemSlot.Equipment.Talisman.Slot1", Kind::Talisman, 1),
    ("SW.ItemSlot.Equipment.Talisman.Slot2", Kind::Talisman, 1),
    ("SW.ItemSlot.Equipment.Talisman.Slot3", Kind::Talisman, 1),
];

/// How the rarities start in a save.
pub const RARITY: &str = "SW.Rarity.";
