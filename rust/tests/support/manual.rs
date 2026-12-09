use std::{env, fs, path::PathBuf};

/// Stable v1 interoperability fixture from an ordinary F1 U,L,R (one key).
pub const V1: &[u8] = br#"{
    "schema":1, "content":"tower-f01-f11-v1", "hero":{"floor":1,"at":[5,1]},
    "stats":{"health":1000,"attack":100,"weapon":null,"defense":100,"shield":null,
      "gold":0,"yellow_keys":1,"blue_keys":0,"red_keys":0},
    "captain":"dormant","cells":[{"site":{"floor":1,"at":[4,1]},"value":"empty"}]
}"#;

pub struct Slot(pub PathBuf);
impl Slot {
    pub fn new(tag: &str) -> Self {
        let dir = env::temp_dir().join(format!("tower-manual-{tag}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir.join("slot.json"))
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}
