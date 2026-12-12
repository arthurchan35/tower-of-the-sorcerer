//! The board is also the journal for this short episode: a live event tile is
//! consumed or replaced on confirmation, unless it is a repeatable offer.
use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::captain::CaptainBeat;
use super::{Blocker, Floor, Location, PlayerStats, Tile, TilePos, Tower};

pub(super) const STONE_MAN_GUIDE: Location = Location {
    floor: 18,
    at: TilePos { col: 2, row: 9 },
};

pub(super) const EARLY_BLUE_MERCHANT: Location = Location {
    floor: 6,
    at: TilePos { col: 7, row: 7 },
};
const EARLY_BLUE_PRICE: i32 = 50;

pub(super) const EARLY_YELLOW_MERCHANT: Location = Location {
    floor: 7,
    at: TilePos { col: 5, row: 10 },
};
pub(super) const EARLY_YELLOWS: u32 = 5;
const EARLY_YELLOW_PRICE: i32 = 50;

pub(super) const RED_KEY_MERCHANT: Location = Location {
    floor: 12,
    at: TilePos { col: 0, row: 10 },
};

// Once the merchant leaves, the board no longer records whether this key was
// available to open F20. Remember that fact at the moment of payment.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RedKeyPurchase {
    BeforeVampireDoor,
    AfterVampireDoor,
}

pub(super) const BLUE_KEY_MERCHANT: Location = Location {
    floor: 15,
    at: TilePos { col: 10, row: 0 },
};

pub(super) const BUNDLE_MERCHANT: Location = Location {
    floor: 31,
    at: TilePos { col: 0, row: 0 },
};

pub(super) const YELLOW_KEY_MERCHANT: Location = Location {
    floor: 38,
    at: TilePos { col: 4, row: 9 },
};

pub(super) const HEALING_MERCHANT: Location = Location {
    floor: 45,
    at: TilePos { col: 8, row: 8 },
};
const HEALING_PRICE: i32 = 1000;
const HEALING_HP: i32 = 2000;

pub(super) const LATE_BLUE_MERCHANT: Location = Location {
    floor: 39,
    at: TilePos { col: 8, row: 9 },
};

pub(super) const LETTER_GUIDE: Location = Location {
    floor: 23,
    at: TilePos { col: 10, row: 0 },
};

pub(super) const SWORDSMAN_GUIDE: Location = Location {
    floor: 31,
    at: TilePos { col: 10, row: 10 },
};

pub(super) const MOVEMENT_GUIDE: Location = Location {
    floor: 36,
    at: TilePos { col: 0, row: 10 },
};

pub(super) const CLOCK_GUIDE: Location = Location {
    floor: 39,
    at: TilePos { col: 0, row: 0 },
};

pub(super) const EARTHQUAKE_GUIDE: Location = Location {
    floor: 37,
    at: TilePos { col: 0, row: 0 },
};

pub(super) const READINESS_GUIDE: Location = Location {
    floor: 27,
    at: TilePos { col: 5, row: 10 },
};

// Both the ordinary board and a restored checkpoint use these same two cells.
pub(super) const LETTER_PASSAGE: ThiefPassage = ThiefPassage {
    thief: Location {
        floor: 29,
        at: TilePos { col: 5, row: 9 },
    },
    wall: TilePos { col: 5, row: 8 },
};
pub(super) const LETTER_EXIT: Location = Location {
    floor: 29,
    at: TilePos { col: 5, row: 0 },
};

const RED_KEY_PRICE: i32 = 800;
const BLUE_KEY_PRICE: i32 = 200;
const YELLOW_KEY_PRICE: i32 = 200;
pub(super) const YELLOW_KEYS: u32 = 3;
const LATE_BLUE_PRICE: i32 = 2000;
pub(super) const LATE_BLUE_KEYS: u32 = 3;
const BUNDLE_PRICE: i32 = 1000;
pub(super) const BUNDLE_YELLOWS: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StoryBeat {
    Ambush,
    AmbushLine(super::AmbushCue),
    Handbook(super::HandbookCue),
    NotepadClue(super::NotepadElder),
    Tunnel,
    TunnelLine(super::TunnelCue),
    Farewell,
    UpperPassage(super::UpperThiefCue),
    JailedAgain,
    DragonFarewell,
    StoneManHint,
    VampireIntro,
    VampireVictory(super::VampireVictoryCue),
    ArchmageHint,
    ArchmageWarning,
    Puppet(super::PuppetCue),
    Finale(super::FinaleCue),
    LetterHint,
    ReadinessHint,
    SwordsmanHint,
    MovementHint,
    EarthquakeHint,
    ClockHint,
    WizardHint,
    Demon(super::DemonCue),
    Execution(super::ExecutionCue),
    Gauntlet(super::GauntletCue),
    KnightCharge,
    KnightRetreat,
    FindLetters,
    LetterPassage(super::LetterThiefCue),
    ClayJarOffer,
    FireJarOffer,
    WaterJarOffer,
    GoldenJarOffer,
    MysteriousTrade,
    HolyWaterGift,
    CaptiveGold,
    CaptiveBoon,
    EarlyBlueKeyOffer,
    EarlyBlueKeyTip,
    EarlyYellowKeyOffer,
    EarlyYellowKeyTip,
    RedKeyOffer,
    RedKeyTip,
    BlueKeyOffer,
    BlueKeyTip,
    KeyBundleOffer,
    KeyBundleTip,
    YellowKeyOffer,
    YellowKeyTip,
    EarthquakeOffer,
    EarthquakeTip,
    HealingOffer,
    HealingTip,
    LateBlueKeyOffer,
    LateBlueKeyTip,
    Captain(CaptainBeat),
}

impl StoryBeat {
    pub fn enters_tile(self) -> bool {
        matches!(
            self,
            Self::Ambush
                | Self::ArchmageWarning
                | Self::Execution(super::ExecutionCue::Flight)
                | Self::VampireIntro
                | Self::Gauntlet(super::GauntletCue::Ghosts)
                | Self::KnightCharge
                | Self::Captain(CaptainBeat::Muster)
        )
    }

    pub fn is_offer(self) -> bool {
        matches!(
            self,
            Self::EarlyBlueKeyOffer
                | Self::EarlyYellowKeyOffer
                | Self::RedKeyOffer
                | Self::CaptiveBoon
                | Self::BlueKeyOffer
                | Self::KeyBundleOffer
                | Self::EarthquakeOffer
                | Self::HealingOffer
                | Self::YellowKeyOffer
                | Self::LateBlueKeyOffer
                | Self::ClayJarOffer
                | Self::FireJarOffer
                | Self::WaterJarOffer
                | Self::GoldenJarOffer
                | Self::MysteriousTrade
        )
    }

    pub fn dialogue(self) -> &'static str {
        match self {
            Self::Handbook(cue) => cue.line(),
            Self::NotepadClue(elder) => elder.line(),
            Self::Finale(cue) => cue.line(),
            Self::Demon(cue) => cue.line(),
            Self::Execution(cue) => cue.line(),
            Self::WizardHint => {
                "OLD MAN\nWizards strike nearby tiles. Step between two facing Magic Guards and you lose half your health."
            }
            Self::Gauntlet(cue) => cue.line(),
            Self::Captain(beat) => beat.dialogue(),
            Self::KnightCharge => {
                "KNIGHT CAPTAIN\nSo you've made it this far. Let's see what you can do!"
            }
            Self::KnightRetreat => {
                "KNIGHT CAPTAIN\nI was only warming up. Meet me on floor 40 for the real fight!"
            }
            Self::ClockHint => "OLD MAN\nThey say a teleporting treasure appears at three o'clock.",
            Self::EarthquakeHint => {
                "OLD MAN\nThe walls of this treasury hide a fortune. With the Earthquake scroll, you could bring them down."
            }
            Self::MovementHint => {
                "OLD MAN\nFour artifacts can change how you travel. With them, you can climb past enemies too strong to fight."
            }
            Self::SwordsmanHint => {
                "OLD MAN\nA Two-Handed Swordsman hits hard. Wait until you can defeat one in a single blow."
            }
            Self::VampireIntro => {
                "VAMPIRE\nThose wings were mine. Now the doors are shut. Let us see how long you last."
            }
            Self::VampireVictory(super::VampireVictoryCue::Disbelief) => {
                "VAMPIRE\nI never dreamed a human could defeat me."
            }
            Self::VampireVictory(super::VampireVictoryCue::Warning) => {
                "VAMPIRE\nYour victory won't last. You're still too weak to face the Archmage."
            }
            Self::LetterHint => "OLD MAN\nThere is a secret on this floor. I wonder what it means.",
            Self::FindLetters => {
                "THIEF
There's writing hidden in the walls of floor 23. Find every stroke, then come back."
            }
            Self::LetterPassage(cue) => cue.line(),
            Self::ReadinessHint => {
                "OLD MAN\nA traveler who reaches this floor with 1500 HP, 80 attack, 98 defense, one blue key and five yellow keys is well prepared for the climb."
            }
            Self::Puppet(super::PuppetCue::Challenge) => {
                "PRINCESS\nChosen child, this is your destiny. If you do not fear death, cross time and space to reach me!"
            }
            Self::Puppet(super::PuppetCue::Recognition) => "HERO\nWhat? It's a doll?",
            Self::ArchmageWarning => "MYSTERIOUS STRANGER\nKill! The! Intruder!",
            Self::ArchmageHint => {
                "OLD MAN\nThis tower belongs to the Archmage on floor 25. Find stronger equipment before you face him."
            }
            Self::Ambush => "AMBUSH", // Map landmark, never a dialogue.
            Self::AmbushLine(cue) => cue.line(),
            Self::CaptiveGold => "OLD MAN\nYou freed us! Please take these 1000 gold coins.",
            Self::CaptiveBoon => {
                "MERCHANT\nFor freeing me, I can increase your current attack and defense by 3%, free of charge. Accept now?"
            }
            Self::HolyWaterGift => {
                "OLD MAN\nTake this Holy Water. When you drink it, it restores HP equal to your attack plus your defense."
            }
            Self::ClayJarOffer => {
                "CLAY JAR\nSpend 25 gold for one random gift: health, attack, defense, or gold?"
            }
            Self::FireJarOffer => {
                "FIRE JAR\nSpend 50 gold for one random gift: health, attack, defense, or gold?"
            }
            Self::WaterJarOffer => {
                "WATER JAR\nSpend 100 gold for one random gift: health, attack, defense, or gold?"
            }
            Self::GoldenJarOffer => {
                "GOLDEN JAR\nSpend 200 gold for one random gift: health, attack, defense, or gold?"
            }
            Self::MysteriousTrade => {
                "MYSTERIOUS MERCHANT\nRandom stat loss and stat gain. No gold fee. Try?"
            }
            Self::KeyBundleOffer => {
                "KEY MERCHANT\nFour yellow keys and one blue key. Buy the whole set for 1000 gold?"
            }
            Self::KeyBundleTip => {
                "KEY MERCHANT\nThere are 50 floors in the tower. You can't reach the top directly."
            }
            Self::EarthquakeOffer => {
                "MERCHANT\nAn Earthquake scroll for 4000 gold. It will bring down the walls of the F37 treasury. Buy it?"
            }
            Self::EarthquakeTip => {
                "MERCHANT\nTo defeat the dragon, you need the Sacred Sword, Sacred Shield and Dragon Dagger, or better equipment."
            }
            Self::HealingOffer => "MERCHANT\nI can add 2000 HP for 1000 gold. Interested?",
            Self::HealingTip => {
                "MERCHANT\nThe Sacred Shield protects you from magic. It's hidden in another world."
            }
            Self::YellowKeyOffer => "KEY MERCHANT\nThree yellow keys for 200 gold. Want them?",
            Self::YellowKeyTip => {
                "KEY MERCHANT\nThe magic door to the Jade Sword room is broken. Use a Pickaxe to break through the wall instead."
            }
            Self::LateBlueKeyOffer => "KEY MERCHANT\nThree blue keys for 2000 gold. Want them?",
            Self::LateBlueKeyTip => {
                "KEY MERCHANT\nFind the Lucky Coin and every battle you win will earn twice the gold."
            }
            Self::EarlyBlueKeyOffer => "KEY MERCHANT\nOne blue key for 50 gold. Interested?",
            Self::EarlyBlueKeyTip => super::notepad::Note::F6MerchantBosses.line(),
            Self::EarlyYellowKeyOffer => "KEY MERCHANT\nFive yellow keys for 50 gold. Want them?",
            Self::EarlyYellowKeyTip => super::notepad::Note::F7MerchantDefense.line(),
            Self::RedKeyOffer => "MERCHANT\nOne red key for 800 gold. Want to buy it?",
            Self::RedKeyTip => "MERCHANT\nLook for unusual walls on floors 5, 9, 14, 16, and 18.",
            Self::BlueKeyOffer => "MERCHANT\nI have one blue key for sale. Buy it for 200 gold?",
            Self::BlueKeyTip => {
                "MERCHANT\nThere's a Cross hidden higher in the tower. Against Orcs and the Vampire, it doubles the damage you deal."
            }
            Self::StoneManHint => {
                "OLD MAN\nA Stone Man's armor turns aside weak blows. Strengthen your attack before you try to fight one."
            }
            Self::JailedAgain => {
                "THIEF\nYou found me again! I'll dig a way around the Dragon. Meet me back on floor 35."
            }
            Self::DragonFarewell => {
                "THIEF\nThe tunnel is ready. Follow the loose stones around the Dragon. I'm off!"
            }
            Self::UpperPassage(cue) => cue.line(),
            Self::Tunnel => "TUNNEL", // Map landmark, not a dialogue.
            Self::TunnelLine(cue) => cue.line(),
            Self::Farewell => {
                "THIEF\nA sword waits on floor 5 and a shield on floor 9. You'll want both. From here, we go our own ways."
            }
        }
    }

    pub(super) fn aftermath(self) -> &'static str {
        match self {
            Self::Handbook(_) => "The old man speaks.",
            Self::NotepadClue(_) => "The elder leaves.",
            Self::Demon(_) => "The Demon King speaks.",
            Self::Execution(_) => "The Demon King leaves.",
            Self::Gauntlet(_) => "The formation advances.",
            Self::Captain(beat) => beat.aftermath(),
            Self::KnightCharge => "The Knight Captain charges.",
            Self::KnightRetreat => "The Knight Captain leaves for floor 40.",
            Self::SwordsmanHint => "The old man leaves after his warning.",
            Self::MovementHint | Self::EarthquakeHint | Self::ClockHint | Self::WizardHint => {
                "The old man leaves after his advice."
            }
            Self::VampireIntro => "The bats have become a Vampire. Both gates are sealed.",
            Self::VampireVictory(super::VampireVictoryCue::Disbelief) => "Press Enter to continue.",
            Self::VampireVictory(super::VampireVictoryCue::Warning) => {
                "The gates open. The Vampire leaves twelve treasures."
            }
            Self::LetterHint => "The old man leaves the mystery to you.",
            Self::FindLetters => {
                "The thief waits for you to finish revealing the walls on floor 23."
            }
            Self::LetterPassage(_) => "The thief heads down the passage.",
            Self::ReadinessHint => "The old man leaves you to choose your own path.",
            Self::Finale(_) => "Press Enter to continue.",
            Self::Puppet(super::PuppetCue::Challenge) => "Press Enter to continue.",
            Self::Puppet(super::PuppetCue::Recognition) => "The doll stays put.",
            Self::ArchmageWarning => "The Archmage waits. You can still turn back.",
            Self::ArchmageHint => "The old man leaves. The path back remains open.",
            Self::AmbushLine(_) | Self::TunnelLine(_) => "Press Enter to continue.",
            Self::Ambush => "Floor 2 prison. A thief is in the cell with you.",
            Self::Tunnel => "The thief slips through a gap in the west wall.",
            Self::Farewell => "The thief leaves. The passage is clear.",
            Self::JailedAgain => "The thief leaves for floor 35. You stay at the prison.",
            Self::DragonFarewell => "The thief takes his leave. The tunnel stays open.",
            Self::UpperPassage(_) => "The thief heads for the stair.",
            Self::StoneManHint => "The old man leaves you to prepare.",
            Self::CaptiveGold => "Received 1000 gold.",
            Self::CaptiveBoon => "Your attack and defense increased by 3%.",
            Self::HolyWaterGift => "Received Holy Water. Press H when you want to drink it.",
            Self::ClayJarOffer
            | Self::FireJarOffer
            | Self::WaterJarOffer
            | Self::GoldenJarOffer => {
                unreachable!("the jar reports its rolled reward")
            }
            Self::MysteriousTrade => unreachable!("the merchant reports both sides of the trade"),
            Self::EarlyBlueKeyOffer => "Bought one blue key for 50 gold.",
            Self::EarlyYellowKeyOffer => "Bought five yellow keys for 50 gold.",
            Self::RedKeyOffer => "Bought one red key for 800 gold.",
            Self::BlueKeyOffer => "Bought one blue key for 200 gold.",
            Self::KeyBundleOffer => "Bought four yellow keys and one blue key for 1000 gold.",
            Self::EarthquakeOffer => "Bought the Earthquake scroll for 4000 gold.",
            Self::EarthquakeTip => "The merchant takes his leave.",
            Self::HealingOffer => "Gained 2000 HP for 1000 gold.",
            Self::YellowKeyOffer => "Bought three yellow keys for 200 gold.",
            Self::LateBlueKeyOffer => "Bought three blue keys for 2000 gold.",
            Self::EarlyBlueKeyTip
            | Self::EarlyYellowKeyTip
            | Self::RedKeyTip
            | Self::BlueKeyTip
            | Self::KeyBundleTip
            | Self::HealingTip
            | Self::YellowKeyTip
            | Self::LateBlueKeyTip => "The merchant takes his leave.",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
pub(super) struct PrisonBreak {
    pub(super) ambush: Location,
    cell: Location,
    thief: TilePos,
    tunnel_wall: TilePos,
    thief_exit: TilePos,
    weakened: Weakened,
}

#[derive(Clone, Copy, Deserialize)]
struct Weakened {
    health: i32,
    attack: i32,
    defense: i32,
}

impl PrisonBreak {
    pub(super) fn bundled() -> Result<Self> {
        Ok(serde_json::from_str(include_str!(
            "../../assets/data/prison_break.json"
        ))?)
    }

    pub(super) fn validate(self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let approach = floors
            .get(&self.ambush.floor)
            .context("missing ambush floor")?;
        let prison = floors
            .get(&self.cell.floor)
            .context("missing prison floor")?;
        ensure!(
            self.ambush.floor != self.cell.floor
                && matches!(
                    approach.get(self.ambush.at),
                    Some(Tile::Story(StoryBeat::Ambush))
                ),
            "invalid ambush marker"
        );
        ensure!(
            matches!(prison.get(self.thief), Some(Tile::Blocker(Blocker::Thief)))
                && matches!(prison.get(self.tunnel_wall), Some(Tile::Wall)),
            "invalid prison layout"
        );
        ensure!(
            self.thief_exit != self.cell.at
                && [self.cell.at, self.thief_exit]
                    .into_iter()
                    .all(|at| at.in_bounds() && prison.get(at).is_none()),
            "invalid prison landing or thief exit"
        );
        Ok(())
    }

    fn in_prison(self, at: TilePos) -> Location {
        Location {
            floor: self.cell.floor,
            at,
        }
    }
    // The one capture transaction, independent of dialogue and presentation.
    pub(super) fn capture(
        self,
        tower: &mut Tower,
        hero: &mut Location,
        stats: &mut PlayerStats,
    ) -> Option<Vec<Location>> {
        if *hero != self.ambush
            || tower.floor(hero.floor).get(hero.at) != Some(&Tile::Story(StoryBeat::Ambush))
        {
            return None;
        }
        stats.health = self.weakened.health;
        stats.attack = self.weakened.attack;
        stats.weapon = None;
        stats.defense = self.weakened.defense;
        stats.shield = None;
        *hero = self.cell;
        Some(self.change_board(tower, StoryBeat::Ambush))
    }

    pub(super) fn tunnel_sites(self) -> [Location; 3] {
        [self.thief, self.tunnel_wall, self.thief_exit].map(|at| self.in_prison(at))
    }

    // Both gameplay and checkpoint staging use the same authored board edits.
    pub(super) fn change_board(self, tower: &mut Tower, beat: StoryBeat) -> Vec<Location> {
        let [thief, wall, exit] = self.tunnel_sites();
        match beat {
            StoryBeat::Ambush => {
                tower.clear(self.ambush);
                tower.set(thief, Tile::Story(StoryBeat::Tunnel));
                vec![self.ambush, thief]
            }
            StoryBeat::Tunnel => {
                tower.clear(thief);
                tower.clear(wall);
                tower.set(exit, Tile::Story(StoryBeat::Farewell));
                vec![thief, wall, exit]
            }
            StoryBeat::Farewell => {
                tower.clear(exit);
                vec![exit]
            }
            StoryBeat::Captain(_)
            | StoryBeat::AmbushLine(_)
            | StoryBeat::TunnelLine(_)
            | StoryBeat::NotepadClue(_)
            | StoryBeat::Handbook(_)
            | StoryBeat::Demon(_)
            | StoryBeat::Execution(_)
            | StoryBeat::WizardHint
            | StoryBeat::Gauntlet(_)
            | StoryBeat::VampireIntro
            | StoryBeat::KnightCharge
            | StoryBeat::KnightRetreat
            | StoryBeat::SwordsmanHint
            | StoryBeat::MovementHint
            | StoryBeat::EarthquakeHint
            | StoryBeat::ClockHint
            | StoryBeat::VampireVictory(_)
            | StoryBeat::Finale(_)
            | StoryBeat::Puppet(_)
            | StoryBeat::ArchmageWarning
            | StoryBeat::ArchmageHint
            | StoryBeat::LetterHint
            | StoryBeat::ReadinessHint
            | StoryBeat::FindLetters
            | StoryBeat::LetterPassage(_)
            | StoryBeat::JailedAgain
            | StoryBeat::DragonFarewell
            | StoryBeat::UpperPassage(_)
            | StoryBeat::StoneManHint
            | StoryBeat::CaptiveGold
            | StoryBeat::CaptiveBoon
            | StoryBeat::HolyWaterGift
            | StoryBeat::ClayJarOffer
            | StoryBeat::FireJarOffer
            | StoryBeat::WaterJarOffer
            | StoryBeat::GoldenJarOffer
            | StoryBeat::MysteriousTrade
            | StoryBeat::EarlyBlueKeyOffer
            | StoryBeat::EarlyBlueKeyTip
            | StoryBeat::EarlyYellowKeyOffer
            | StoryBeat::EarlyYellowKeyTip
            | StoryBeat::RedKeyOffer
            | StoryBeat::RedKeyTip
            | StoryBeat::BlueKeyOffer
            | StoryBeat::KeyBundleOffer
            | StoryBeat::KeyBundleTip
            | StoryBeat::EarthquakeOffer
            | StoryBeat::EarthquakeTip
            | StoryBeat::HealingOffer
            | StoryBeat::HealingTip
            | StoryBeat::YellowKeyOffer
            | StoryBeat::LateBlueKeyOffer
            | StoryBeat::YellowKeyTip
            | StoryBeat::LateBlueKeyTip
            | StoryBeat::BlueKeyTip => {
                unreachable!()
            }
        }
    }

    pub(super) fn escaped(self, tower: &Tower) -> bool {
        tower.floor(self.ambush.floor).get(self.ambush.at).is_none()
            && [self.thief, self.tunnel_wall, self.thief_exit]
                .into_iter()
                .all(|at| tower.floor(self.cell.floor).get(at).is_none())
    }

    // The three story landmarks encode the prison state; no extra journal to drift.
    pub(super) fn restore(self, tower: &mut Tower, empty: &impl Fn(Location) -> bool) {
        if empty(self.ambush) {
            self.change_board(tower, StoryBeat::Ambush);
            if empty(self.in_prison(self.thief)) {
                self.change_board(tower, StoryBeat::Tunnel);
                if empty(self.in_prison(self.thief_exit)) {
                    self.change_board(tower, StoryBeat::Farewell);
                }
            }
        }
    }
}

pub(super) struct Confirmation {
    pub changes: Vec<Location>,
    pub status: String,
    pub next: Option<StoryBeat>,
}

/// Confirm the live encounter exactly once. Return changed cells for the view;
/// a cross-floor capture uses the same scene cut as ordinary stairs.
pub(super) fn confirm(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: &mut Location,
    beat: StoryBeat,
    rules: super::TurnRules,
) -> Option<Confirmation> {
    if let StoryBeat::AmbushLine(cue) = beat {
        return super::ambush::confirm(tower, cue);
    }
    if let StoryBeat::TunnelLine(cue) = beat {
        return super::tunnel::confirm(tower, *hero, cue);
    }
    if tower.ambush.is_some() || tower.tunnel.is_some() {
        return None;
    }
    if (tower.finale.active() || tower.finale.complete())
        && tower.finale.modal().map(StoryBeat::Finale) != Some(beat)
    {
        return None;
    }
    let done = |changes| Confirmation {
        changes,
        status: beat.aftermath().into(),
        next: None,
    };
    if tower
        .puppet_cue
        .is_some_and(|cue| beat != StoryBeat::Puppet(cue))
    {
        return None;
    }
    if let super::vampire::Phase::Victory(cue) = tower.vampire
        && beat != StoryBeat::VampireVictory(cue)
    {
        return None;
    }
    if tower.demon.modal().is_some_and(|active| active != beat) {
        return None;
    }
    // Only the live stage may be confirmed, even by a stale or repeated input.
    if tower.knight_captain.active() && tower.knight_captain.modal() != Some(beat) {
        return None;
    }
    if tower
        .gauntlet
        .is_some_and(|active| active.modal() != Some(beat))
    {
        return None;
    }
    if tower
        .farewell
        .is_some_and(|phase| phase.dialogue() != Some(beat))
    {
        return None;
    }
    if tower
        .handbook_cue
        .is_some_and(|cue| beat != StoryBeat::Handbook(cue))
    {
        return None;
    }
    if tower
        .captain
        .thief_scene()
        .is_some_and(|s| s.cue().map(super::captain::ThiefCue::beat) != Some(beat))
    {
        return None;
    }
    if tower
        .upper_thief
        .is_some_and(|scene| scene.beat() != Some(beat))
    {
        return None;
    }
    if tower
        .letter_thief
        .is_some_and(|scene| scene.beat() != Some(beat))
    {
        return None;
    }
    let script = tower.prison;
    let exit = script.in_prison(script.thief_exit);
    let site = match beat {
        StoryBeat::Handbook(cue) => return super::handbook::confirm(tower, *hero, cue, rules),
        StoryBeat::NotepadClue(elder) => return elder.confirm(tower, *hero, rules),
        StoryBeat::Finale(cue) => return super::finale::confirm(tower, *hero, cue),
        StoryBeat::Puppet(cue) => return super::puppet::confirm(tower, *hero, stats, cue),
        StoryBeat::Demon(cue) => return super::demon::confirm(tower, *hero, cue),
        StoryBeat::Execution(cue) => return super::farewell::confirm(tower, *hero, cue),
        StoryBeat::WizardHint => super::farewell::GUIDE,
        StoryBeat::Gauntlet(cue) => return super::gauntlet::confirm(tower, *hero, cue),
        StoryBeat::Captain(CaptainBeat::Thief(cue)) => {
            return tower.captain.confirm_thief(*hero, cue);
        }
        StoryBeat::Captain(beat) => return tower.confirm_captain(*hero, beat, stats).map(done),
        StoryBeat::VampireIntro | StoryBeat::VampireVictory(_) => {
            return super::vampire::confirm(tower, *hero, beat);
        }
        StoryBeat::ArchmageHint => super::vampire::HINT,
        StoryBeat::ArchmageWarning => super::archmage::WARNING,
        StoryBeat::LetterHint => LETTER_GUIDE,
        StoryBeat::SwordsmanHint => SWORDSMAN_GUIDE,
        StoryBeat::MovementHint => MOVEMENT_GUIDE,
        StoryBeat::EarthquakeHint => EARTHQUAKE_GUIDE,
        StoryBeat::ClockHint => CLOCK_GUIDE,
        StoryBeat::KnightCharge | StoryBeat::KnightRetreat => {
            return super::knight_captain::confirm(tower, *hero, beat, rules);
        }
        StoryBeat::ReadinessHint => READINESS_GUIDE,
        StoryBeat::CaptiveGold => super::captives::GOLD,
        StoryBeat::CaptiveBoon => super::captives::BOON,
        StoryBeat::HolyWaterGift => super::holy_water::SITE,
        StoryBeat::ClayJarOffer => return super::jar::CLAY.confirm(tower, *hero, stats, rules),
        StoryBeat::FireJarOffer => return super::jar::FIRE.confirm(tower, *hero, stats, rules),
        StoryBeat::WaterJarOffer => return super::jar::WATER.confirm(tower, *hero, stats, rules),
        StoryBeat::MysteriousTrade => {
            return super::mysterious_merchant::confirm(tower, *hero, stats, rules);
        }
        StoryBeat::GoldenJarOffer => return super::jar::GOLDEN.confirm(tower, *hero, stats, rules),
        StoryBeat::EarlyBlueKeyOffer | StoryBeat::EarlyBlueKeyTip => EARLY_BLUE_MERCHANT,
        StoryBeat::EarlyYellowKeyOffer | StoryBeat::EarlyYellowKeyTip => EARLY_YELLOW_MERCHANT,
        StoryBeat::KeyBundleOffer | StoryBeat::KeyBundleTip => BUNDLE_MERCHANT,
        StoryBeat::RedKeyOffer | StoryBeat::RedKeyTip => RED_KEY_MERCHANT,
        StoryBeat::EarthquakeOffer | StoryBeat::EarthquakeTip => {
            if !super::earthquake::can_shop(tower, *hero, rules)
                || (beat == StoryBeat::EarthquakeTip && tower.earthquake.is_none())
            {
                return None;
            }
            super::earthquake::COUNTER
        }
        StoryBeat::HealingOffer | StoryBeat::HealingTip => HEALING_MERCHANT,
        StoryBeat::YellowKeyOffer | StoryBeat::YellowKeyTip => YELLOW_KEY_MERCHANT,
        StoryBeat::LateBlueKeyOffer | StoryBeat::LateBlueKeyTip => LATE_BLUE_MERCHANT,
        StoryBeat::BlueKeyOffer | StoryBeat::BlueKeyTip => BLUE_KEY_MERCHANT,
        StoryBeat::JailedAgain => super::late_thief::JAIL,
        StoryBeat::DragonFarewell => super::late_thief::FRIEND,
        StoryBeat::UpperPassage(cue) => return super::upper_thief::confirm(tower, *hero, cue),
        StoryBeat::LetterPassage(cue) => return super::letter_thief::confirm(tower, *hero, cue),
        StoryBeat::FindLetters => return super::letter_thief::dismiss_hint(tower, *hero),
        StoryBeat::StoneManHint => STONE_MAN_GUIDE,
        StoryBeat::Ambush
        | StoryBeat::AmbushLine(_)
        | StoryBeat::Tunnel
        | StoryBeat::TunnelLine(_) => return None,
        StoryBeat::Farewell => exit,
    };
    let in_range = if beat.enters_tile() {
        hero.at == site.at
    } else {
        (hero.at.col - site.at.col).abs() + (hero.at.row - site.at.row).abs() == 1
    };
    if hero.floor != site.floor
        || !in_range
        || (matches!(site, EARLY_BLUE_MERCHANT | EARLY_YELLOW_MERCHANT)
            && !tower.can_shop_early(site, *hero, rules))
        || (matches!(beat, StoryBeat::YellowKeyTip | StoryBeat::HealingTip)
            && tower.floor(hero.floor).get(hero.at).is_some())
        || !matches!(tower.floor(site.floor).get(site.at), Some(Tile::Story(active)) if *active == beat)
    {
        return None;
    }
    if beat == StoryBeat::ArchmageWarning {
        if !super::archmage::ready(tower, super::archmage::Phase::Paid) {
            return None;
        }
        super::archmage::warn(tower);
        return Some(done(vec![site]));
    }
    if matches!(beat, StoryBeat::JailedAgain | StoryBeat::DragonFarewell) {
        return super::late_thief::confirm(tower, *hero, beat).map(done);
    }
    if matches!(beat, StoryBeat::CaptiveGold | StoryBeat::CaptiveBoon) {
        return super::captives::confirm(tower, stats, *hero, beat);
    }
    if beat == StoryBeat::HolyWaterGift {
        if !super::holy_water::at_berth(tower, *hero) || stats.has_holy_water {
            return None;
        }
        tower.clear(site);
        stats.has_holy_water = true;
        return Some(done(vec![site]));
    }
    // Each merchant sells once, then stays for a separate, optional tip.
    // The live tile (already checked above) prevents a second purchase.
    enum Goods {
        Keys([u32; 3]),
        Health(i32),
        Earthquake,
    }
    use Goods::{Health, Keys};
    let sale = match beat {
        StoryBeat::EarthquakeOffer if tower.earthquake.is_none() => Some((
            super::earthquake::PRICE,
            Goods::Earthquake,
            StoryBeat::EarthquakeTip,
        )),
        StoryBeat::EarthquakeOffer => return None,
        StoryBeat::HealingOffer => Some((HEALING_PRICE, Health(HEALING_HP), StoryBeat::HealingTip)),
        StoryBeat::EarlyBlueKeyOffer => Some((
            EARLY_BLUE_PRICE,
            Keys([0, 1, 0]),
            StoryBeat::EarlyBlueKeyTip,
        )),
        StoryBeat::EarlyYellowKeyOffer => Some((
            EARLY_YELLOW_PRICE,
            Keys([EARLY_YELLOWS, 0, 0]),
            StoryBeat::EarlyYellowKeyTip,
        )),
        StoryBeat::YellowKeyOffer => Some((
            YELLOW_KEY_PRICE,
            Keys([YELLOW_KEYS, 0, 0]),
            StoryBeat::YellowKeyTip,
        )),
        StoryBeat::LateBlueKeyOffer => Some((
            LATE_BLUE_PRICE,
            Keys([0, LATE_BLUE_KEYS, 0]),
            StoryBeat::LateBlueKeyTip,
        )),
        StoryBeat::RedKeyOffer => Some((RED_KEY_PRICE, Keys([0, 0, 1]), StoryBeat::RedKeyTip)),
        StoryBeat::BlueKeyOffer => Some((BLUE_KEY_PRICE, Keys([0, 1, 0]), StoryBeat::BlueKeyTip)),
        StoryBeat::KeyBundleOffer => Some((
            BUNDLE_PRICE,
            Keys([BUNDLE_YELLOWS, 1, 0]),
            StoryBeat::KeyBundleTip,
        )),
        _ => None,
    };
    if let Some((price, goods, tip)) = sale {
        use super::stats::MAX_SAVED_STAT;
        if tower.floor(hero.floor).get(hero.at).is_some() {
            return None;
        }
        let cap = MAX_SAVED_STAT as u32;
        let refusal = if stats.gold < price {
            let what = match goods {
                Keys(_) => "these keys",
                Health(_) => "the healing",
                Goods::Earthquake => "the Earthquake scroll",
            };
            Some(format!("You need {price} gold for {what}."))
        } else {
            match goods {
                Keys([y, b, r])
                    if stats.yellow_keys > cap - y
                        || stats.blue_keys > cap - b
                        || stats.red_keys > cap - r =>
                {
                    Some("The keys exceed your inventory limit. No gold spent.".into())
                }
                Health(hp) if stats.health > MAX_SAVED_STAT - hp => {
                    Some("The healing exceeds your health limit. No gold spent.".into())
                }
                _ => None,
            }
        };
        if let Some(status) = refusal {
            return Some(Confirmation {
                changes: vec![],
                status,
                next: None,
            });
        }
        stats.gold -= price;
        match goods {
            Keys([y, b, r]) => {
                stats.yellow_keys += y;
                stats.blue_keys += b;
                stats.red_keys += r;
            }
            Health(hp) => stats.health += hp,
            Goods::Earthquake => tower.earthquake = Some(super::earthquake::Scroll::Held),
        }
        if beat == StoryBeat::RedKeyOffer {
            tower.red_key_purchase = Some(if tower.vampire.dormant() {
                RedKeyPurchase::BeforeVampireDoor
            } else {
                RedKeyPurchase::AfterVampireDoor
            });
        }
        tower.set(site, Tile::Story(tip));
        return Some(done(vec![site]));
    }
    if matches!(
        beat,
        StoryBeat::StoneManHint
            | StoryBeat::EarlyBlueKeyTip
            | StoryBeat::EarlyYellowKeyTip
            | StoryBeat::EarthquakeTip
            | StoryBeat::RedKeyTip
            | StoryBeat::BlueKeyTip
            | StoryBeat::KeyBundleTip
            | StoryBeat::YellowKeyTip
            | StoryBeat::HealingTip
            | StoryBeat::LateBlueKeyTip
            | StoryBeat::ArchmageHint
            | StoryBeat::LetterHint
            | StoryBeat::ReadinessHint
            | StoryBeat::SwordsmanHint
            | StoryBeat::MovementHint
            | StoryBeat::EarthquakeHint
            | StoryBeat::ClockHint
            | StoryBeat::WizardHint
    ) {
        use super::notepad::Note;
        let note = match beat {
            StoryBeat::EarlyBlueKeyTip => Some(Note::F6MerchantBosses),
            StoryBeat::EarlyYellowKeyTip => Some(Note::F7MerchantDefense),
            _ => None,
        };
        if let Some(note) = note
            && tower.has_notepad()
        {
            tower.journal.record(note);
        }
        tower.clear(site);
        return Some(done(vec![site]));
    }
    Some(done(script.change_board(tower, beat)))
}

// A stable, completed passage consists of these two cleared cells.
#[derive(Clone, Copy, Deserialize)]
pub(super) struct ThiefPassage {
    pub(super) thief: Location,
    wall: TilePos,
}

impl ThiefPassage {
    pub(super) fn bundled() -> Result<Self> {
        Ok(serde_json::from_str(include_str!(
            "../../assets/data/thief_passage.json"
        ))?)
    }

    pub(super) fn wall(self) -> Location {
        Location {
            at: self.wall,
            ..self.thief
        }
    }

    // Both passage thieves walk along one straight line and fade only at the stair.
    pub(super) fn walk_pose(
        self,
        floor: i32,
        stair: TilePos,
        elapsed: f32,
        walk: f32,
        fade: f32,
    ) -> Option<(TilePos, TilePos, f32, f32)> {
        (floor == self.thief.floor).then(|| {
            (
                self.thief.at,
                stair,
                (elapsed / walk).min(1.),
                (1. - (elapsed - walk).max(0.) / fade).max(0.),
            )
        })
    }

    pub(super) fn closed(self, floor: &Floor, beat: StoryBeat) -> bool {
        floor.get(self.thief.at) == Some(&Tile::Story(beat))
            && floor.get(self.wall) == Some(&Tile::Wall)
    }

    pub(super) fn validate(self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let floor = floors
            .get(&self.thief.floor)
            .context("missing floor for thief passage")?;
        ensure!(
            self.wall == self.thief.at.step(super::Direction::Left)
                && self.closed(floor, super::upper_thief::GREETING),
            "invalid thief passage"
        );
        Ok(())
    }

    fn open(self, tower: &mut Tower, beat: StoryBeat) -> Option<Vec<Location>> {
        if !self.closed(tower.floor(self.thief.floor), beat) {
            return None;
        }
        let cells = [self.thief, self.wall()];
        for site in cells {
            tower.clear(site);
        }
        Some(cells.to_vec())
    }

    pub(super) fn restore(
        self,
        tower: &mut Tower,
        beat: StoryBeat,
        empty: &impl Fn(Location) -> bool,
    ) -> Result<()> {
        let spoken = empty(self.thief);
        ensure!(spoken == empty(self.wall()), "incomplete thief passage");
        if spoken {
            self.open(tower, beat).context("invalid thief passage")?;
        }
        Ok(())
    }
}
