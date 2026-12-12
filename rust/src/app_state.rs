use crate::game::story::StoryBeat;
use bevy::prelude::*;

#[derive(States, Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum AppState {
    #[default]
    Playing,
    Dialogue(StoryBeat),
    Handbook,
    Notepad,
    GauntletCharge,
    FarewellMotion,
    KnightMotion,
    AmbushMotion,
    TunnelMotion,
    FinaleReveal,
    ThiefTravel,
    VampireFormation,
    GameOver,
    CampaignComplete,
}
