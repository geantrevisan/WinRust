//! Start's Recent section in the Windows styles: up to six apps opened last, from the times the bar already notes for its
//! own ranking (`crate::last_used`, topbar-recent.txt). Nothing is recorded for it.

use super::*;

pub(super) const MAX: usize = 6;

/// Windows may show recent items: its privacy switch ("Show recently opened items in Start, Jump Lists and File Explorer")
/// and the policy against keeping them. Asked of the registry every five seconds at most.
pub(super) fn allowed() -> bool {
    use winrust_common::reg;
    thread_local! { static LAST: Cell<Option<(u64, bool)>> = const { Cell::new(None) }; }
    let now = unsafe { now_ms() };
    if let Some((at, was)) = LAST.get() {
        if now.saturating_sub(at) < 5_000 { return was; }
    }
    let policy = |root: &str| reg::get_dword(&format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"), "NoRecentDocsHistory");
    let on = allowed_by(reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs"), [policy("HKCU"), policy("HKLM")]);
    LAST.set(Some((now, on)));
    on
}

fn allowed_by(track: Option<u32>, no_history: [Option<u32>; 2]) -> bool {
    track != Some(0) && no_history.iter().all(|p| p.unwrap_or(0) == 0)
}

/// The name an app's launches are counted under: a Store app's own, else its shortcut's file name.
pub(super) fn use_name(a: &AppEntry) -> String {
    if a.is_store { a.lower.clone() } else { std::path::Path::new(&a.path_str).file_stem().unwrap_or_default().to_string_lossy().to_lowercase() }
}

/// What the Pinned section shows already: (path, name), lower case. Not to be asked for while APPS is held.
pub(super) fn pinned() -> Vec<(String, String)> {
    let paths: Vec<String> = lock_pins().all_paths().into_iter().map(str::to_string).collect();
    paths.into_iter().map(|p| {
        let name = resolve_uwp_pin_name(&p).unwrap_or_else(|| std::path::Path::new(&p).file_stem().unwrap_or_default().to_string_lossy().into_owned());
        (p.to_lowercase(), name.to_lowercase())
    }).collect()
}

/// The recent apps as indices into `apps`, newest first.
pub(super) fn of(apps: &[AppEntry], pinned: &[(String, String)], n: usize) -> Vec<usize> {
    let known = apps.iter().enumerate().filter(|(_, a)| !a.is_group && !a.loose).filter_map(|(i, a)| {
        let name = use_name(a);
        let at = crate::last_used(&name);
        (at > 0 && !pinned.iter().any(|(p, n)| a.path_is(p) || *n == a.lower)).then_some((i, name, at))
    }).collect();
    newest(known, n)
}

/// The `n` used last of (index, name, unix seconds). Two entries of one name share its time: the first stands for both.
fn newest(mut known: Vec<(usize, String, u64)>, n: usize) -> Vec<usize> {
    known.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let mut seen = std::collections::HashSet::new();
    known.into_iter().filter(|(_, name, _)| seen.insert(name.clone())).map(|k| k.0).take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_one_per_name_and_at_most_six() {
        let known: Vec<_> = (0..10).map(|i| (i, format!("app{i}"), 100 + i as u64)).collect();
        assert_eq!(newest(known, MAX), [9, 8, 7, 6, 5, 4]);
        let twice = vec![(0, "a".into(), 5), (1, "b".into(), 9), (2, "a".into(), 5), (3, "c".into(), 5)];
        assert_eq!(newest(twice, MAX), [1, 0, 3]);
        assert!(newest(Vec::new(), MAX).is_empty());
    }

    #[test]
    fn windows_privacy_switch_and_policies_are_respected() {
        assert!(allowed_by(None, [None, None]), "Windows shows them unless told not to");
        assert!(allowed_by(Some(1), [Some(0), None]));
        assert!(!allowed_by(Some(0), [None, None]));
        assert!(!allowed_by(None, [Some(1), None]));
        assert!(!allowed_by(Some(1), [None, Some(1)]));
    }

    #[test]
    fn an_app_is_counted_by_its_file_or_store_name() {
        let app = |name: &str, path: &str| AppEntry::new(name.into(), path.encode_utf16().chain([0]).collect(), false);
        assert_eq!(use_name(&app("Блокнот", r"C:\Menu\Notepad.lnk")), "notepad");
        assert_eq!(use_name(&app("Photos", r"shell:AppsFolder\Microsoft.Photos_x!App")), "photos");
    }
}
