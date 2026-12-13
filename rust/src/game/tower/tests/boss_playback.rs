//! Drive opted-in boss presentation using real input ordering and a disposable slot.
use crate::{
    app_state::AppState,
    game::{GamePlugin, TurnSound, melee::Playback, save_slot::SaveSlot},
    input::InputPlugin,
};
use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::{fs, path::PathBuf, time::Duration};

pub(super) struct Trial {
    pub(super) app: App,
    pub(super) path: PathBuf,
    pub(super) ready: Vec<u8>,
}

impl Trial {
    pub(super) fn new(slot: &serde_json::Value) -> Self {
        let ready = serde_json::to_vec(slot).unwrap();
        let path = std::env::temp_dir().join(format!(
            "tower-boss-playback-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::write(&path, &ready).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Playback>()
            .insert_resource(SaveSlot::at(path.clone()));
        let mut t = Self { app, path, ready };
        t.frame(0, &[]);
        t.frame(0, &[KeyCode::F9]);
        t
    }
    pub(super) fn frame(&mut self, millis: u64, keys: &[KeyCode]) -> Vec<TurnSound> {
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                millis,
            )));
        let w = self.app.world_mut();
        let mut input = w.resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        for &key in keys {
            input.press(key);
        }
        self.app.update();
        self.app
            .world_mut()
            .resource_mut::<Messages<TurnSound>>()
            .drain()
            .collect()
    }
    pub(super) fn display(&self) -> Option<(i32, i32)> {
        self.app
            .world()
            .resource::<Playback>()
            .0
            .as_ref()
            .map(|b| b.displayed_hp())
    }
    pub(super) fn state(&self) -> AppState {
        *self.app.world().resource::<State<AppState>>().get()
    }
}
impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
