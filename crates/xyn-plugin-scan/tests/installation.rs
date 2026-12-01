use std::{ffi::OsString, fs, os::unix::fs::symlink, path::PathBuf};
use xyn_plugin_scan::{
    Format,
    discovery::{Limits, discover_installation},
    paths::{Environment, SearchPaths},
};

#[test]
fn ordered_roots_deduplicate_profiles_and_only_follow_store_entries() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    let store = root.join("store");
    let profile = store.join("env");
    let home = root.join("home");
    let explicit = root.join("overrides");
    for path in [
        profile.join("lib/clap"),
        profile.join("lib/lv2"),
        profile.join("lib/vst3"),
        home.join(".clap"),
        explicit.clone(),
    ] {
        fs::create_dir_all(path).unwrap();
    }
    let profile_link = root.join("profile");
    symlink(&profile, &profile_link).unwrap();
    let alias = root.join("override-alias");
    symlink(&explicit, &alias).unwrap();
    let real_clap = store.join("plugin/clap/real.clap");
    fs::create_dir_all(real_clap.parent().unwrap()).unwrap();
    fs::write(&real_clap, b"CLAP fixture").unwrap();
    symlink(&real_clap, profile.join("lib/clap/one.clap")).unwrap();
    symlink(&real_clap, profile.join("lib/clap/two.clap")).unwrap();
    let lv2 = store.join("bundle/fixture.lv2");
    fs::create_dir_all(&lv2).unwrap();
    fs::write(lv2.join("manifest.ttl"), b"# LV2 fixture").unwrap();
    fs::write(lv2.join("fixture.so"), b"fixture").unwrap();
    symlink(&lv2, profile.join("lib/lv2/fixture.lv2")).unwrap();
    let vst3 = store.join("bundle/test.vst3");
    let vst3_module = vst3.join("Contents/x86_64-linux/test.so");
    fs::create_dir_all(vst3_module.parent().unwrap()).unwrap();
    fs::write(&vst3_module, b"VST3 fixture").unwrap();
    symlink(&vst3, profile.join("lib/vst3/test.vst3")).unwrap();
    let outside = root.join("outside.clap");
    fs::write(&outside, b"not a store target").unwrap();
    symlink(&outside, profile.join("lib/clap/escape.clap")).unwrap();
    let override_module = explicit.join("override.clap");
    fs::write(&override_module, b"override").unwrap();
    let environment = Environment {
        home: Some(home.clone()),
        data_home: Some(PathBuf::from("relative-is-ignored")),
        nix_profiles: Some(OsString::from(format!(
            "{} {}",
            profile_link.display(),
            profile.display()
        ))),
        vst3_path: Some(
            std::env::join_paths([explicit.clone(), alias, PathBuf::from("relative")]).unwrap(),
        ),
        ..Default::default()
    };
    let paths = SearchPaths::resolve(&environment, &store).unwrap();
    assert_eq!(
        paths.roots(),
        [
            explicit,
            home.join(".clap"),
            profile.join("lib/vst3"),
            profile.join("lib/lv2"),
            profile.join("lib/clap")
        ]
    );
    let result = discover_installation(&paths, Limits::default()).unwrap();
    assert_eq!(
        result
            .candidates
            .into_iter()
            .map(|candidate| (candidate.path, candidate.format))
            .collect::<Vec<_>>(),
        [
            (override_module, Format::Clap),
            (vst3_module, Format::Vst3),
            (lv2, Format::Lv2),
            (real_clap, Format::Clap)
        ]
    );
    assert_eq!(
        environment.registry_file().unwrap(),
        home.join(".local/share/xyn/plugins.json")
    );
}
