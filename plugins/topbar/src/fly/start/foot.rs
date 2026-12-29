//! Start's bottom row: who is signed in at the left, the mod store before the power buttons at the right.

use super::*;

/// The mod store is a button of the bottom row. The looks that keep their old Start have its banner (`store_on`).
pub(in crate::fly) fn store_foot() -> bool { crate::store_shown() && !crate::start_classic() }

pub(in crate::fly) fn store_name() -> &'static str {
    t!("Магазин модов", "Mod store", ar: "متجر الإضافات", ja: "MOD ストア", pt: "Loja de mods", zh: "模组商店", es: "Tienda de mods", de: "Mod-Store", fr: "Boutique de mods", tr: "Mod mağazası", tw: "模組商店", uk: "Магазин модів", pl: "Sklep z modami")
}

/// The account and the store button, logical px from left to right: `n` power buttons of 44 end 16 before the edge.
fn places(w: i32, n: i32, store: bool) -> ((i32, i32), Option<(i32, i32)>) {
    let right = w - 16 - 44 * n;
    let shop = store.then_some((right - 44, right - 4));
    ((12, (shop.map_or(right, |s| s.0) - 12).min(12 + 220)), shop)
}

/// What the bottom row has beside the power buttons. The question after a power button takes the whole row.
pub(in crate::fly) fn foot_rects(w: i32, h: i32) -> Vec<(RECT, Act)> {
    if crate::start_classic() || asks_power() { return Vec::new(); }
    let (me, shop) = places(w, power_order().len() as i32, store_foot());
    let mut v = vec![(r(me.0, h - 54, me.1, h - 10), Act::Settings("ms-settings:yourinfo"))]; // who is signed in
    v.extend(shop.map(|(a, b)| (r(a, h - 52, b, h - 12), Act::Store)));
    v
}

/// The letter in the disc of an account without a picture.
pub(in crate::fly) fn initial(name: &str) -> String {
    name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_sits_between_the_account_and_the_power_buttons() {
        for (w, n) in [(560, 0), (560, 6), (560, 7), (500, 6), (500, 7)] {
            let (me, shop) = places(w, n, true);
            let (a, b) = shop.unwrap();
            assert_eq!(b - a, 40, "as wide as a power button");
            assert!(me.0 < me.1 && me.1 < a && b < w - 16 - 44 * n + 1, "{w} {n}");
            let (wide, none) = places(w, n, false);
            assert!(none.is_none() && wide.1 >= me.1);
        }
    }

    #[test]
    fn the_initial_is_the_first_letter_in_capitals() {
        assert_eq!(initial("ada lovelace"), "A");
        assert_eq!(initial("  (élan)"), "É");
        assert_eq!(initial("7up"), "7");
        assert_eq!(initial("李雷"), "李");
        assert_eq!(initial("--"), "");
    }
}
