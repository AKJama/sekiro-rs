//! Bounded, silent bank residency smoke test without a renderer or simulation.
use sekiro_fmod::{EventSystem, Played, game_dir};
use std::path::Path;

fn main() {
    let mut system = EventSystem::open(&game_dir(), true).expect("FMOD");
    system.set_media_path(Path::new("cache/raw/sound")).unwrap();
    for name in ["main", "m11", "c1010", "c1150"] {
        println!(
            "load {name}: {:?}",
            system.load_project(&format!("{name}.fev"))
        );
        println!("preload {name}: {:?}", system.preload(name));
    }
    for key in ["c000001001", "c000004010"] {
        let result = system.play(key, [0.0; 3]);
        println!("{key}: {result:?}");
        assert_eq!(result, Played::Started);
    }
    for _ in 0..100 {
        assert_eq!(system.update(), 0);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    println!("channels={}", system.channels_playing());
    println!("free c1150: {:?}", system.free_samples("c1150"));
}
