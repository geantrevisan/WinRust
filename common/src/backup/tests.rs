use super::*;

fn e(p: &str, b: &str) -> Entry { (p.into(), b.as_bytes().to_vec()) }

struct Temp(PathBuf);
impl Drop for Temp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn roots(name: &str) -> (Temp, Roots) {
    let t = std::env::temp_dir().join(format!("winrust-backup-{name}-{}", std::process::id()));
    std::fs::create_dir_all(t.join("u").join("WinRust")).unwrap();
    std::fs::create_dir_all(t.join("s")).unwrap();
    (Temp(t.clone()), Roots { user: t.join("u"), shared: t.join("s") })
}

#[test]
fn a_file_is_read_again_and_a_damaged_one_is_refused() {
    let all = [e("shared/style.txt", "mac"), e("user/topbar-menu-bar.txt", ""), e("user/WinRust/shortcuts.txt", "a=b\n12 user/x\nend\n")];
    let file = pack(&all);
    assert_eq!(unpack(&file).unwrap(), all);
    for i in [0, HEAD.len() + 4, file.len() / 2, file.len() - 3] {
        let mut f = file.clone();
        f[i] ^= 1;
        assert!(unpack(&f).is_err(), "byte {i}");
    }
    for n in 0..file.len() { assert!(unpack(&file[..n]).is_err()); }
    assert!(unpack(&[file, b"x\n".to_vec()].concat()).is_err());
}

#[test]
fn a_foreign_file_writes_nothing_but_settings() {
    for p in ["user/../evil.txt", "user/topbar-..\\x.txt", "user/topbar-x.txt:y", "user/WinRust/mods/a.rhai", "user/WinRust/share.txt", "shared/plugins.txt",
        "shared/..", "user/Microsoft/x.txt", "user/topbar-start-program.txt", "user/rust-explorer/folder-program.txt", "user/rust-explorer/../x", "user/topbar-recent.txt",
        "user/topbar-taskbar-state.txt", "other/x", "C:/x", "", "user/", "enhance/a\\b", "enhance/"] {
        assert!(!wanted(p), "{p}");
    }
    for p in ["user/topbar-menu-bar.txt", "user/WinRust/workspaces.txt", "user/rust-explorer/show-hidden", "user/rust-explorer/date-format.txt", "user/rtaskmgr/settings.ini", "shared/colors.txt", "enhance/IndexSizes"] {
        assert!(wanted(p), "{p}");
    }
    let all = unpack(&pack(&[e("user/../evil.txt", "x"), e("shared/style.txt", "mac"), e("shared/style.txt", "again")])).unwrap();
    assert_eq!(all, [e("shared/style.txt", "mac")]);
}

#[test]
fn what_is_restored_is_what_was_saved() {
    let (_t, r) = roots("round");
    let put = |p: &str, s: &str| { let p = r.path(p).unwrap(); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); };
    let get = |p: &str| std::fs::read_to_string(r.path(p).unwrap()).ok();
    put("user/topbar-menu-bar.txt", "1");
    put("user/WinRust/folder-labels.txt", "x");
    put("shared/style.txt", "mac");
    std::fs::write(r.user.join("topbar-recent.txt"), "secret").unwrap();
    std::fs::write(r.user.join(r"WinRust\share.txt"), "secret").unwrap();
    let saved = r.read();
    assert_eq!(saved.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["shared/style.txt", "user/WinRust/folder-labels.txt", "user/topbar-menu-bar.txt"]);
    // later: one changed, one switched on, one written, a list of its own
    put("shared/style.txt", "normal");
    put("user/topbar-flat.txt", "1");
    put("user/rust-explorer/show-hidden", "1");
    put("user/WinRust/workspaces.txt", "mine");
    put("user/topbar-reminders.txt", "mine");
    r.write(&saved).unwrap();
    assert_eq!((get("shared/style.txt").as_deref(), get("user/topbar-flat.txt"), get("user/rust-explorer/show-hidden")), (Some("mac"), None, None));
    assert_eq!((get("user/WinRust/workspaces.txt").as_deref(), get("user/topbar-reminders.txt").as_deref()), (Some("mine"), Some("mine")));
    assert_eq!(std::fs::read_to_string(r.user.join("topbar-recent.txt")).unwrap(), "secret");
}
