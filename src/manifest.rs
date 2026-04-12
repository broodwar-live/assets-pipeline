/// Mapping of unit names to their GRP file paths inside the BW game data.

#[derive(Debug, Clone)]
pub struct UnitEntry {
    pub name: &'static str,
    pub race: Race,
    pub grp_path: &'static str,
    pub archive: MpqSource,
    pub image_id: u16,
    /// Optional turret/overlay GRP composited on top of the base sprite.
    pub turret_grp: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Race { Terran, Protoss, Zerg, Neutral }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpqSource { StarDat, BrooDat }

impl std::fmt::Display for Race {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Race::Terran => write!(f, "terran"),
            Race::Protoss => write!(f, "protoss"),
            Race::Zerg => write!(f, "zerg"),
            Race::Neutral => write!(f, "neutral"),
        }
    }
}

impl std::fmt::Display for MpqSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MpqSource::StarDat => write!(f, "stardat.mpq"),
            MpqSource::BrooDat => write!(f, "broodat.mpq"),
        }
    }
}

pub const UNIT_PALETTE_PATH: &str = r"unit\palette\Units.wpe";

pub const PALETTE_CANDIDATES: &[&str] = &[
    r"unit\palette\Units.wpe",
    r"unit\palette\units.wpe",
    r"game\tunit.pcx",
    r"tileset\platform.wpe",
    r"TileSet\Platform.wpe",
];

/// t=turret_grp shorthand for readability
const T: Option<&str> = None;

pub const UNITS: &[UnitEntry] = &[
    // ── Terran ──────────────────────────────────────────────
    UnitEntry { name: "marine",          race: Race::Terran,  grp_path: r"unit\terran\marine.grp",      archive: MpqSource::StarDat, image_id: 233, turret_grp: T },
    UnitEntry { name: "firebat",         race: Race::Terran,  grp_path: r"unit\terran\firebat.grp",     archive: MpqSource::StarDat, image_id: 245, turret_grp: T },
    UnitEntry { name: "ghost",           race: Race::Terran,  grp_path: r"unit\terran\ghost.grp",       archive: MpqSource::StarDat, image_id: 17,  turret_grp: T },
    UnitEntry { name: "vulture",         race: Race::Terran,  grp_path: r"unit\terran\vulture.grp",     archive: MpqSource::StarDat, image_id: 1,   turret_grp: T },
    UnitEntry { name: "siege_tank",      race: Race::Terran,  grp_path: r"unit\terran\tank.grp",        archive: MpqSource::StarDat, image_id: 5,   turret_grp: Some(r"unit\terran\tankt.grp") },
    UnitEntry { name: "goliath",         race: Race::Terran,  grp_path: r"unit\terran\goliath.grp",     archive: MpqSource::StarDat, image_id: 3,   turret_grp: Some(r"unit\terran\goliatht.grp") },
    UnitEntry { name: "wraith",          race: Race::Terran,  grp_path: r"unit\terran\phoenix.grp",     archive: MpqSource::StarDat, image_id: 247, turret_grp: T },
    UnitEntry { name: "dropship",        race: Race::Terran,  grp_path: r"unit\terran\dropship.grp",    archive: MpqSource::StarDat, image_id: 11,  turret_grp: T },
    UnitEntry { name: "battlecruiser",   race: Race::Terran,  grp_path: r"unit\terran\battlecr.grp",    archive: MpqSource::StarDat, image_id: 251, turret_grp: T },
    UnitEntry { name: "science_vessel",  race: Race::Terran,  grp_path: r"unit\terran\wessel.grp",      archive: MpqSource::StarDat, image_id: 9,   turret_grp: T },
    UnitEntry { name: "scv",             race: Race::Terran,  grp_path: r"unit\terran\scv.grp",         archive: MpqSource::StarDat, image_id: 239, turret_grp: T },
    UnitEntry { name: "medic",           race: Race::Terran,  grp_path: r"unit\terran\medic.grp",       archive: MpqSource::BrooDat, image_id: 755, turret_grp: T },
    UnitEntry { name: "valkyrie",        race: Race::Terran,  grp_path: r"unit\terran\bomber.grp",      archive: MpqSource::BrooDat, image_id: 757, turret_grp: T },
    // ── Protoss ─────────────────────────────────────────────
    UnitEntry { name: "zealot",          race: Race::Protoss, grp_path: r"unit\protoss\zealot.grp",     archive: MpqSource::StarDat, image_id: 257, turret_grp: T },
    UnitEntry { name: "dragoon",         race: Race::Protoss, grp_path: r"unit\protoss\dragoon.grp",    archive: MpqSource::StarDat, image_id: 27,  turret_grp: T },
    UnitEntry { name: "high_templar",    race: Race::Protoss, grp_path: r"unit\protoss\templar.grp",    archive: MpqSource::StarDat, image_id: 259, turret_grp: T },
    UnitEntry { name: "dark_templar",    race: Race::Protoss, grp_path: r"unit\protoss\dtemplar.grp",   archive: MpqSource::BrooDat, image_id: 769, turret_grp: T },
    UnitEntry { name: "archon",          race: Race::Protoss, grp_path: r"unit\protoss\archon.grp",     archive: MpqSource::StarDat, image_id: 261, turret_grp: T },
    UnitEntry { name: "reaver",          race: Race::Protoss, grp_path: r"unit\protoss\trilob.grp",     archive: MpqSource::StarDat, image_id: 29,  turret_grp: T },
    UnitEntry { name: "observer",        race: Race::Protoss, grp_path: r"unit\protoss\witness.grp",    archive: MpqSource::StarDat, image_id: 31,  turret_grp: T },
    UnitEntry { name: "shuttle",         race: Race::Protoss, grp_path: r"unit\protoss\shuttle.grp",    archive: MpqSource::StarDat, image_id: 33,  turret_grp: T },
    UnitEntry { name: "scout",           race: Race::Protoss, grp_path: r"unit\protoss\scout.grp",      archive: MpqSource::StarDat, image_id: 263, turret_grp: T },
    UnitEntry { name: "carrier",         race: Race::Protoss, grp_path: r"unit\protoss\carrier.grp",    archive: MpqSource::StarDat, image_id: 35,  turret_grp: T },
    UnitEntry { name: "interceptor",     race: Race::Protoss, grp_path: r"unit\protoss\intercep.grp",   archive: MpqSource::StarDat, image_id: 37,  turret_grp: T },
    UnitEntry { name: "arbiter",         race: Race::Protoss, grp_path: r"unit\protoss\arbiter.grp",    archive: MpqSource::StarDat, image_id: 265, turret_grp: T },
    UnitEntry { name: "corsair",         race: Race::Protoss, grp_path: r"unit\protoss\corsair.grp",    archive: MpqSource::BrooDat, image_id: 771, turret_grp: T },
    UnitEntry { name: "probe",           race: Race::Protoss, grp_path: r"unit\protoss\probe.grp",      archive: MpqSource::StarDat, image_id: 269, turret_grp: T },
    // ── Zerg ────────────────────────────────────────────────
    UnitEntry { name: "zergling",        race: Race::Zerg,    grp_path: r"unit\zerg\zergling.grp",      archive: MpqSource::StarDat, image_id: 289, turret_grp: T },
    UnitEntry { name: "hydralisk",       race: Race::Zerg,    grp_path: r"unit\zerg\hydra.grp",         archive: MpqSource::StarDat, image_id: 291, turret_grp: T },
    UnitEntry { name: "mutalisk",        race: Race::Zerg,    grp_path: r"unit\zerg\mutalid.grp",       archive: MpqSource::StarDat, image_id: 43,  turret_grp: T },
    UnitEntry { name: "scourge",         race: Race::Zerg,    grp_path: r"unit\zerg\avenger.grp",       archive: MpqSource::StarDat, image_id: 295, turret_grp: T },
    UnitEntry { name: "queen",           race: Race::Zerg,    grp_path: r"unit\zerg\queen.grp",         archive: MpqSource::StarDat, image_id: 45,  turret_grp: T },
    UnitEntry { name: "defiler",         race: Race::Zerg,    grp_path: r"unit\zerg\defiler.grp",       archive: MpqSource::StarDat, image_id: 49,  turret_grp: T },
    UnitEntry { name: "ultralisk",       race: Race::Zerg,    grp_path: r"unit\zerg\ultra.grp",         archive: MpqSource::StarDat, image_id: 293, turret_grp: T },
    UnitEntry { name: "guardian",        race: Race::Zerg,    grp_path: r"unit\zerg\guardian.grp",       archive: MpqSource::StarDat, image_id: 47,  turret_grp: T },
    UnitEntry { name: "devourer",        race: Race::Zerg,    grp_path: r"unit\zerg\devour.grp",        archive: MpqSource::BrooDat, image_id: 787, turret_grp: T },
    UnitEntry { name: "lurker",          race: Race::Zerg,    grp_path: r"unit\zerg\lurknorm.grp",      archive: MpqSource::BrooDat, image_id: 791, turret_grp: T },
    UnitEntry { name: "overlord",        race: Race::Zerg,    grp_path: r"unit\zerg\overlord.grp",      archive: MpqSource::StarDat, image_id: 41,  turret_grp: T },
    UnitEntry { name: "drone",           race: Race::Zerg,    grp_path: r"unit\zerg\drone.grp",         archive: MpqSource::StarDat, image_id: 287, turret_grp: T },
    UnitEntry { name: "larva",           race: Race::Zerg,    grp_path: r"unit\zerg\larva.grp",         archive: MpqSource::StarDat, image_id: 285, turret_grp: T },
    UnitEntry { name: "egg",             race: Race::Zerg,    grp_path: r"unit\zerg\egg.grp",           archive: MpqSource::StarDat, image_id: 53,  turret_grp: T },
    UnitEntry { name: "infested_terran", race: Race::Zerg,    grp_path: r"unit\zerg\bugguy.grp",        archive: MpqSource::StarDat, image_id: 51,  turret_grp: T },
];

pub fn find_unit(query: &str) -> Option<&'static UnitEntry> {
    let normalized = query.to_lowercase().replace(['-', ' '], "_");
    UNITS.iter().find(|u| u.name == normalized)
}

pub fn units_by_race(race: Race) -> Vec<&'static UnitEntry> {
    UNITS.iter().filter(|u| u.race == race).collect()
}
