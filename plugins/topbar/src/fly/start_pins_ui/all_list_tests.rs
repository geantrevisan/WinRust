use super::*;
use crate::start_index::profile_for;
use all_list::{AllListEntry, layout_all_list};

const SAMPLE_ZH_APPS: &[&str] = &["哔哩哔哩", "抖音", "控制面板", "命令提示符", "设置", "WeChat", "微信"];
const EXPECTED_ZH_BUCKETS: &[&str] = &["B", "D", "K", "M", "S", "W"];

fn sample_entries<'a>(names: &[&'a str]) -> Vec<AllListEntry<'a>> {
    names
        .iter()
        .enumerate()
        .map(|(idx, &name)| AllListEntry { idx, name, is_open_folder_child: false })
        .collect()
}

fn letter_headers(nodes: &[StartNode]) -> Vec<&str> {
    nodes
        .iter()
        .filter_map(|n| match n {
            StartNode::LetterHeader { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn chinese_apps_share_pinyin_headings_with_latin_apps() {
    let entries = sample_entries(SAMPLE_ZH_APPS);
    let mut nodes = Vec::new();
    layout_all_list(&entries, profile_for("zh-CN"), 560, 0, 12, &mut nodes);

    let headers = letter_headers(&nodes);
    assert_eq!(headers, EXPECTED_ZH_BUCKETS);

    let (present, extra) = letters::collect_letter_buckets(&nodes);
    assert!(headers.iter().all(|&label| present.contains(label)));
    assert!(extra.is_empty());
}

#[test]
fn grouped_list_and_grid_share_pinyin_headings_for_chinese_apps() {
    let entries = sample_entries(SAMPLE_ZH_APPS);
    let zh = profile_for("zh-CN");

    let (list_nodes, list_sections, _) = grouped_list_nodes(&entries, zh, 532, 0, 12);
    assert_eq!(letter_headers(&list_nodes), EXPECTED_ZH_BUCKETS);
    let list_section_labels: Vec<&str> = list_sections.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(list_section_labels, EXPECTED_ZH_BUCKETS);
    let (list_present, list_extra) = letters::collect_letter_buckets(&list_nodes);
    assert!(EXPECTED_ZH_BUCKETS.iter().all(|&label| list_present.contains(label)));
    assert!(list_extra.is_empty());

    let (grid_nodes, grid_sections, _) = grouped_grid_for_entries(&entries, zh, 560, 0);
    assert_eq!(letter_headers(&grid_nodes), EXPECTED_ZH_BUCKETS);
    let grid_section_labels: Vec<&str> = grid_sections.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(grid_section_labels, EXPECTED_ZH_BUCKETS);
    let (grid_present, grid_extra) = letters::collect_letter_buckets(&grid_nodes);
    assert!(EXPECTED_ZH_BUCKETS.iter().all(|&label| grid_present.contains(label)));
    assert!(grid_extra.is_empty());

    // Expanded folder children stay under their parent folder's pinyin section instead of spawning a new header.
    let folder_entries = [
        AllListEntry { idx: 0, name: "微软工具", is_open_folder_child: false },
        AllListEntry { idx: 1, name: "记事本", is_open_folder_child: true },
    ];
    let (fl_nodes, _, _) = grouped_list_nodes(&folder_entries, zh, 532, 0, 12);
    assert_eq!(letter_headers(&fl_nodes), ["W"]);
    let (fg_nodes, _, _) = grouped_grid_for_entries(&folder_entries, zh, 560, 0);
    assert_eq!(letter_headers(&fg_nodes), ["W"]);
}

#[test]
fn all_apps_keeps_native_headings_outside_pinyin() {
    let zh = profile_for("zh-CN");
    assert_eq!(zh.letter_bucket("  微信"), "W");
    assert_eq!(zh.letter_bucket("重庆银行"), "C");
    assert_eq!(zh.letter_bucket("厦门航空"), "X");
    assert_eq!(zh.letter_bucket("123云盘"), "#");
    assert_eq!(zh.letter_bucket("Яндекс"), "Я");
    assert_eq!(profile_for("ja-JP").letter_bucket("設定"), "設");

    let ja_entries = sample_entries(&["設定"]);
    let (ja_list, _, _) = grouped_list_nodes(&ja_entries, profile_for("ja-JP"), 532, 0, 12);
    assert_eq!(letter_headers(&ja_list), ["設"]);
    let (ja_grid, _, _) = grouped_grid_for_entries(&ja_entries, profile_for("ja-JP"), 560, 0);
    assert_eq!(letter_headers(&ja_grid), ["設"]);
}

#[test]
fn arrows_go_from_the_pins_over_recent_into_the_list_and_skip_the_hint() {
    use all_list::{NavDir, nav_items, next_start_sel};
    let row = |idx: usize, top: i32| StartNode::AppRow { idx, left: 12, top, right: 520, bottom: top + LIST_H, tile: false };
    let recent = |idx: usize| StartNode::AppRow { idx, left: 12 + 80 * idx as i32, top: 154, right: 92 + 80 * idx as i32, bottom: 218, tile: true };
    let pin = |idx: usize| StartNode::PinTile { idx, left: 12 + 80 * idx as i32, top: 34, right: 92 + 80 * idx as i32, bottom: 120 };
    let nodes = [pin(0), pin(1), recent(0), recent(1), row(2, 300), row(3, 340)];
    let items = nav_items(&nodes, 2);
    let go = |cur, dir| next_start_sel(&items, cur, dir, 2, 2, true, 1);
    assert_eq!(go(1, NavDir::Down), Some(3), "the recent app under the second pin");
    assert_eq!(go(3, NavDir::Right), Some(3), "the row ends");
    assert_eq!(go(3, NavDir::Down), Some(4));
    assert_eq!(go(4, NavDir::Up), Some(3), "the nearest tile");
    let bare = [StartNode::Hint { top: 34, bottom: 60 }, row(0, 120), row(1, 160)];
    let items = nav_items(&bare, 0);
    assert_eq!(items.len(), 2, "the hint is no stop");
    assert_eq!(next_start_sel(&items, 1, NavDir::Up, 0, 0, true, 1), Some(0));
}
