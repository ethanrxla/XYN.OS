use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};
use xyn_control::{EngineControl, Session, storage::RootedProjectStore};
use xyn_protocol::{Command, Error, ErrorCode, PluginManifest, Response, Status, tool_request};

const TRACK: &str = "00000000-0000-4000-8000-000000000001";
const AVAILABLE: &str = "00000000-0000-4000-8000-000000000002";
const MISSING: &str = "00000000-0000-4000-8000-000000000003";
const BUILD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[derive(Default)]
struct Engine(Rc<RefCell<Vec<Value>>>);
impl EngineControl for Engine {
    fn apply(&mut self, _: &Command) -> Result<(), Error> {
        Ok(())
    }
    fn restore_project(&mut self, snapshot: &Value) -> Result<(), Error> {
        self.0.borrow_mut().push(snapshot.clone());
        Ok(())
    }
}

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "xyn-bundle-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn session(&self, engine: Engine) -> Session<Engine> {
        Session::new(engine).with_project_store(RootedProjectStore::new(&self.0).unwrap())
    }
    fn json(&self, path: &str) -> Value {
        serde_json::from_slice(&fs::read(self.0.join(path)).unwrap()).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session<Engine>, id: &str, route: &str, args: Value) -> Response {
    session.dispatch(tool_request(id.into(), route.into(), args, None))
}
fn apply(session: &mut Session<Engine>, id: &str, route: &str, args: Value) -> Value {
    let reply = call(session, id, route, args);
    assert_eq!(reply.status, Status::Applied, "{reply:?}");
    reply.result.unwrap_or_default()
}
fn fail(session: &mut Session<Engine>, id: &str, route: &str, args: Value, code: ErrorCode) {
    let reply = call(session, id, route, args);
    assert_eq!(reply.error.unwrap().code, code);
}
fn asset(folder: &Folder, session: &mut Session<Engine>, path: &str, data: &[u8]) -> String {
    fs::write(folder.0.join(path), data).unwrap();
    let hash = format!("{:x}", Sha256::digest(data));
    apply(
        session,
        path,
        "asset.register",
        json!({"sha256":hash,"path":path,"sampleRate":48000,"frames":32}),
    );
    hash
}

#[test]
fn save_as_copies_assets_and_keeps_missing_plugin_state_on_reopen_and_save() {
    let folder = Folder::new();
    let engine = Engine::default();
    let restores = engine.0.clone();
    let mut session = folder.session(engine);
    let manifest: PluginManifest = serde_json::from_value(json!({
        "schemaVersion":1,"pluginId":"fixture:available","displayName":"Available",
        "compatiblePluginVersions":["1"],"parameters":{},"inputs":[],
        "role":"other","instanceScope":"track","mcpParameterControl":false
    }))
    .unwrap();
    session.register_plugin_build(manifest, "1", BUILD).unwrap();
    let hash = asset(&folder, &mut session, "kick.raw", b"data");
    apply(
        &mut session,
        "track",
        "track.create",
        json!({"trackId":TRACK,"name":"Kick"}),
    );
    for (id, descriptor) in [
        (AVAILABLE, "fixture:available"),
        (MISSING, "fixture:missing"),
    ] {
        apply(
            &mut session,
            id,
            "fx.add",
            json!({"trackId":TRACK,"instanceId":id,"pluginId":descriptor}),
        );
    }
    apply(
        &mut session,
        "parameter",
        "fx.setParam",
        json!({"trackId":TRACK,"instanceId":MISSING,"parameterId":"mix","value":0.5}),
    );
    apply(
        &mut session,
        "save",
        "project.save",
        json!({"path":"bare.json"}),
    );
    let mut bare = folder.json("bare.json");
    // Exercise an older bare file produced before notes and scenes were added.
    bare["schemaVersion"] = 7.into();
    bare["project"]["assets"][&hash]
        .as_object_mut()
        .unwrap()
        .remove("rootRelative");
    let project = bare["project"].as_object_mut().unwrap();
    project.remove("scenes");
    project.remove("sceneOrder");
    bare["project"]["tracks"][TRACK]["effects"][MISSING]["stateRef"] =
        json!({"sha256":BUILD,"opaque":"plug-in state"});
    fs::write(
        folder.0.join("legacy.json"),
        serde_json::to_vec(&bare).unwrap(),
    )
    .unwrap();
    apply(
        &mut session,
        "open-legacy",
        "project.open",
        json!({"path":"legacy.json"}),
    );
    apply(
        &mut session,
        "bundle",
        "project.saveAs",
        json!({"path":"Song.xyn"}),
    );
    let env = folder.json("Song.xyn/environment.lock.json");
    assert_eq!(env["sampleRate"], 48000);
    assert_eq!(env["schemaVersion"], 14);
    assert_eq!(env["assets"], json!([hash]));
    assert_eq!(
        env["plugins"][0],
        json!({"pluginId":"fixture:available","buildHash":BUILD,"manifestVersion":1})
    );
    assert_eq!(env["plugins"][1]["buildHash"], Value::Null);
    assert_eq!(
        fs::read(folder.0.join(format!("Song.xyn/assets/{hash}"))).unwrap(),
        b"data"
    );
    assert!(folder.0.join("Song.xyn/history").is_dir());
    fs::remove_file(folder.0.join("kick.raw")).unwrap();
    apply(
        &mut session,
        "open",
        "project.open",
        json!({"path":"Song.xyn"}),
    );
    assert!(folder.0.join("Song.xyn/.xyn-locks/project.json").is_file());
    let stored = folder.json("Song.xyn/project.json");
    let original = &stored["project"]["tracks"][TRACK]["effects"][MISSING];
    assert_eq!(
        original["stateRef"],
        bare["project"]["tracks"][TRACK]["effects"][MISSING]["stateRef"]
    );
    assert_eq!(original["parameters"]["mix"], 0.5);
    assert_eq!(
        restores.borrow().last().unwrap()["tracks"][TRACK]["effects"][MISSING]["bypass"],
        true
    );
    let view = apply(&mut session, "state", "project.get", json!({}));
    assert_eq!(view["tracks"][TRACK]["effects"][MISSING]["missing"], true);
    assert!(
        view["tracks"][TRACK]["effects"][AVAILABLE]
            .get("missing")
            .is_none()
    );
    fail(
        &mut session,
        "refuse",
        "fx.setParam",
        json!({"trackId":TRACK,"instanceId":MISSING,"parameterId":"mix","value":0.25}),
        ErrorCode::Unsupported,
    );
    apply(
        &mut session,
        "gain",
        "track.set",
        json!({"trackId":TRACK,"gainDb":-2}),
    );
    assert!(folder.0.join("Song.xyn/history/journal").is_file());
    apply(
        &mut session,
        "save-bundle",
        "project.save",
        json!({"path":"Song.xyn"}),
    );
    let updated = folder.json("Song.xyn/project.json");
    assert_eq!(
        serde_json::to_vec(&updated["project"]["tracks"][TRACK]["effects"][MISSING]).unwrap(),
        serde_json::to_vec(original).unwrap()
    );
    let audit = apply(&mut session, "audit", "project.audit", json!({}));
    assert_eq!(audit["assets"], json!([]));
    assert_eq!(audit["missingPlugins"][0]["instanceId"], MISSING);
    apply(
        &mut session,
        "remove",
        "fx.remove",
        json!({"trackId":TRACK,"instanceId":MISSING}),
    );
    assert_eq!(
        apply(&mut session, "audit", "project.audit", json!({}))["missingPlugins"],
        json!([])
    );
}

#[test]
fn snapshots_are_read_only_copies_and_enforce_the_limit() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    apply(
        &mut session,
        "track",
        "track.create",
        json!({"trackId":TRACK,"name":"Kick"}),
    );
    apply(
        &mut session,
        "copy",
        "project.saveAs",
        json!({"path":"Song.xyn"}),
    );
    apply(
        &mut session,
        "open",
        "project.open",
        json!({"path":"Song.xyn"}),
    );
    let info = apply(
        &mut session,
        "snapshot",
        "project.snapshot.create",
        json!({"name":"Before edits"}),
    );
    assert_eq!(info["name"], "Before edits");
    assert!(info["createdUnixSeconds"].as_u64().unwrap() > 0);
    fail(
        &mut session,
        "duplicate",
        "project.snapshot.create",
        json!({"name":"Before edits"}),
        ErrorCode::InvalidArgument,
    );
    fail(
        &mut session,
        "bad-label",
        "project.snapshot.create",
        json!({"name":"../escape"}),
        ErrorCode::InvalidArgument,
    );
    for i in 1..256 {
        apply(
            &mut session,
            &format!("snap-{i}"),
            "project.snapshot.create",
            json!({"name":format!("Version {i:03}")}),
        );
    }
    fail(
        &mut session,
        "over",
        "project.snapshot.create",
        json!({"name":"Too many"}),
        ErrorCode::ResourceLimit,
    );
    let list = apply(&mut session, "list", "project.snapshot.list", json!({}));
    assert_eq!(list["snapshots"].as_array().unwrap().len(), 256);
    assert_eq!(list["snapshots"][0], info);
    let entry = fs::read_dir(folder.0.join("Song.xyn/history"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        fs::metadata(entry.join("project.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o400
    );
    apply(
        &mut session,
        "gain",
        "track.set",
        json!({"trackId":TRACK,"gainDb":-9}),
    );
    apply(
        &mut session,
        "save",
        "project.save",
        json!({"path":"Song.xyn"}),
    );
    let path = folder.0.join("Song.xyn/project.json");
    let original = fs::read(&path).unwrap();
    let reply = apply(
        &mut session,
        "restore",
        "project.snapshot.restore",
        json!({"name":"Before edits"}),
    );
    assert_eq!(reply["unsaved"], true);
    assert_eq!(
        apply(&mut session, "view", "project.get", json!({}))["tracks"][TRACK]["gainDb"],
        0.0
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fail(
        &mut session,
        "overwrite",
        "project.save",
        json!({"path":"Song.xyn"}),
        ErrorCode::InvalidArgument,
    );
    apply(
        &mut session,
        "new-path",
        "project.saveAs",
        json!({"path":"Restored.xyn"}),
    );
    assert_eq!(
        folder.json("Restored.xyn/project.json")["project"]["tracks"][TRACK]["gainDb"],
        0.0
    );
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn audit_distinguishes_moved_missing_and_changed_and_rejects_unsafe_paths() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    let changed = asset(&folder, &mut session, "changed.raw", b"original");
    let moved = asset(&folder, &mut session, "moved.raw", b"moving");
    let missing = asset(&folder, &mut session, "missing.raw", b"disappears");
    fs::write(folder.0.join("changed.raw"), b"changed").unwrap();
    fs::rename(folder.0.join("moved.raw"), folder.0.join("renamed.raw")).unwrap();
    fs::remove_file(folder.0.join("missing.raw")).unwrap();
    let before = call(&mut session, "state", "project.get", json!({}));
    let audit = apply(&mut session, "audit", "project.audit", json!({}));
    let status = |hash: &str| {
        audit["assets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["sha256"] == hash)
            .unwrap()
    };
    assert_eq!(status(&changed)["status"], "changed");
    assert_eq!(status(&missing)["status"], "missing");
    assert_eq!(status(&moved)["status"], "moved");
    assert_eq!(status(&moved)["foundPath"], "renamed.raw");
    assert_eq!(
        call(&mut session, "state", "project.get", json!({})),
        before
    );

    fail(
        &mut session,
        "bad-copy",
        "project.saveAs",
        json!({"path":"Incomplete.xyn"}),
        ErrorCode::IoError,
    );
    assert!(!folder.0.join("Incomplete.xyn").exists());
    assert!(fs::read_dir(&folder.0).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".xyn-save-")
    }));
    let outside = Folder::new();
    symlink(&outside.0, folder.0.join("linked")).unwrap();
    for (id, path) in [("traversal", "../Bad.xyn"), ("link", "linked/Bad.xyn")] {
        fail(
            &mut session,
            id,
            "project.saveAs",
            json!({"path":path}),
            ErrorCode::PermissionDenied,
        );
    }
    apply(&mut session, "new", "project.new", json!({}));
    apply(
        &mut session,
        "bundle",
        "project.saveAs",
        json!({"path":"Good.xyn"}),
    );
    symlink(folder.0.join("Good.xyn"), folder.0.join("Alias.xyn")).unwrap();
    fail(
        &mut session,
        "alias",
        "project.open",
        json!({"path":"Alias.xyn"}),
        ErrorCode::PermissionDenied,
    );
    fail(
        &mut session,
        "internal",
        "project.save",
        json!({"path":"Good.xyn/project.json"}),
        ErrorCode::PermissionDenied,
    );
    fail(
        &mut session,
        "exists",
        "project.saveAs",
        json!({"path":"Good.xyn"}),
        ErrorCode::InvalidArgument,
    );
    assert!(outside.0.read_dir().unwrap().next().is_none());
}

#[test]
fn save_cannot_overwrite_an_exported_bundle_without_its_active_writer() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    let hash = asset(&folder, &mut session, "kick.raw", b"data");
    apply(
        &mut session,
        "export",
        "project.saveAs",
        json!({"path":"Song.xyn"}),
    );
    let before = fs::read(folder.0.join("Song.xyn/project.json")).unwrap();
    let environment = fs::read(folder.0.join("Song.xyn/environment.lock.json")).unwrap();
    fail(
        &mut session,
        "overwrite",
        "project.save",
        json!({"path":"Song.xyn"}),
        ErrorCode::PermissionDenied,
    );
    assert_eq!(
        fs::read(folder.0.join("Song.xyn/project.json")).unwrap(),
        before
    );
    assert_eq!(
        fs::read(folder.0.join("Song.xyn/environment.lock.json")).unwrap(),
        environment
    );
    fs::remove_file(folder.0.join("kick.raw")).unwrap();
    assert_eq!(
        fs::read(folder.0.join(format!("Song.xyn/assets/{hash}"))).unwrap(),
        b"data"
    );
    apply(
        &mut session,
        "open",
        "project.open",
        json!({"path":"Song.xyn"}),
    );
    apply(
        &mut session,
        "save",
        "project.save",
        json!({"path":"Song.xyn"}),
    );
    assert_eq!(
        apply(&mut session, "audit", "project.audit", json!({}))["assets"],
        json!([])
    );
}

#[test]
fn a_regular_legacy_xyn_file_opens_and_saves_as_a_bare_checkpoint() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    apply(
        &mut session,
        "save-json",
        "project.save",
        json!({"path":"legacy.json"}),
    );
    fs::rename(folder.0.join("legacy.json"), folder.0.join("Song.xyn")).unwrap();
    apply(
        &mut session,
        "open",
        "project.open",
        json!({"path":"Song.xyn"}),
    );
    fail(
        &mut session,
        "not-bundle",
        "project.snapshot.list",
        json!({}),
        ErrorCode::Unsupported,
    );
    apply(
        &mut session,
        "save-xyn",
        "project.save",
        json!({"path":"Song.xyn"}),
    );
    assert!(folder.0.join("Song.xyn").is_file());
    assert!(folder.0.join(".xyn-locks/Song.xyn").is_file());
    symlink("Song.xyn", folder.0.join("Link.xyn")).unwrap();
    fail(
        &mut session,
        "no-follow",
        "project.open",
        json!({"path":"Link.xyn"}),
        ErrorCode::PermissionDenied,
    );
}

#[test]
fn root_asset_registration_with_a_legacy_bundle_replays_and_reexports() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    let bundled = asset(&folder, &mut session, "kick.raw", b"bundled");
    apply(
        &mut session,
        "export",
        "project.saveAs",
        json!({"path":"Song.xyn"}),
    );
    fs::remove_file(folder.0.join("kick.raw")).unwrap();
    let mut v10 = folder.json("Song.xyn/project.json");
    v10["schemaVersion"] = 10.into();
    v10["project"]["assets"][&bundled]
        .as_object_mut()
        .unwrap()
        .remove("originalPath");
    fs::write(
        folder.0.join("Song.xyn/project.json"),
        serde_json::to_vec(&v10).unwrap(),
    )
    .unwrap();
    apply(
        &mut session,
        "open",
        "project.open",
        json!({"path":"Song.xyn"}),
    );

    fs::write(folder.0.join("Song.xyn/take.raw"), b"wrong namespace").unwrap();
    let linked = asset(&folder, &mut session, "take.raw", b"root source");
    assert_eq!(
        apply(&mut session, "live-audit", "project.audit", json!({}))["assets"],
        json!([])
    );
    drop(session);
    let mut resumed = folder.session(Engine::default());
    assert_eq!(
        apply(
            &mut resumed,
            "reopen",
            "project.open",
            json!({"path":"Song.xyn"})
        )["recoveredEdits"],
        1
    );
    assert_eq!(
        apply(&mut resumed, "recovered-audit", "project.audit", json!({}))["assets"],
        json!([])
    );
    apply(
        &mut resumed,
        "save-root-link",
        "project.save",
        json!({"path":"Song.xyn"}),
    );
    let saved = folder.json("Song.xyn/project.json");
    assert_eq!(saved["schemaVersion"], 14);
    assert_eq!(saved["project"]["assets"][&linked]["rootRelative"], true);
    apply(
        &mut resumed,
        "reopen-saved",
        "project.open",
        json!({"path":"Song.xyn"}),
    );
    apply(
        &mut resumed,
        "copy",
        "project.saveAs",
        json!({"path":"Copy.xyn"}),
    );
    for (digest, bytes) in [(&bundled, &b"bundled"[..]), (&linked, &b"root source"[..])] {
        assert_eq!(
            fs::read(folder.0.join(format!("Copy.xyn/assets/{digest}"))).unwrap(),
            bytes
        );
    }
}

#[test]
fn asset_audit_bounds_total_sibling_hashing_and_reports_unverified() {
    let folder = Folder::new();
    let mut session = folder.session(Engine::default());
    let original = asset(&folder, &mut session, "original.raw", b"small source");
    fs::remove_file(folder.0.join("original.raw")).unwrap();
    // Each file fits the budget on its own, and together they exceed it.
    for name in ["first.raw", "second.raw"] {
        fs::File::create(folder.0.join(name))
            .unwrap()
            .set_len(9 * 1024 * 1024)
            .unwrap();
    }
    let before = call(&mut session, "state", "project.get", json!({}));
    let audit = apply(&mut session, "audit", "project.audit", json!({}));
    assert_eq!(
        audit["assets"],
        json!([{"sha256":original,"path":"original.raw","status":"unverified"}])
    );
    assert!(audit["nextCursor"].is_null());
    assert_eq!(
        call(&mut session, "state", "project.get", json!({})),
        before
    );
}
