//! The name under a picture of the icon views: broken into the lines a tile holds, and cut in its middle when it needs more,
//! so that its end and extension stay on screen. No Windows call here: `wide` tells how wide a text is.

/// `s` in lines no wider than `width`; None when it takes more than `most`. A line ends at a space, else behind a `_`, `-`
/// or the like, and in the middle of a word only when neither comes in its second half.
pub(crate) fn lines(s: &str, width: i32, most: usize, wide: &impl Fn(&str) -> i32) -> Option<Vec<String>> { broken(s, width, most, 2, wide) }

/// `lines`, where a line ends behind a `_` or the like only in the last `1 / part` of it.
fn broken(s: &str, width: i32, most: usize, part: usize, wide: &impl Fn(&str) -> i32) -> Option<Vec<String>> {
    let chars: Vec<char> = s.chars().collect();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < chars.len() || out.is_empty() {
        if out.len() == most { return None; }
        let rest = &chars[at..];
        let k = longest(rest.len(), |k| wide(&rest[..k].iter().collect::<String>()) <= width).max(1).min(rest.len());
        let (end, next) = if k == rest.len() { (k, k) }
            else if let Some(p) = (1..=k).rev().find(|&p| rest[p] == ' ').filter(|p| p * 3 >= k) { (p, p + 1) }
            else { let p = (1..=k).rev().find(|&p| "_-.,;)]}".contains(rest[p - 1])).filter(|p| (k - p) * part < k).unwrap_or(k); (p, p) };
        out.push(rest[..end].iter().collect());
        at += next;
    }
    Some(out)
}

/// `s` broken into at most `most` lines (`\n` between them), with `…` in the middle when it is too long for them.
pub(crate) fn fit(s: &str, width: i32, most: usize, wide: &impl Fn(&str) -> i32) -> String {
    if let Some(l) = lines(s, width, most, wide) { return l.join("\n"); }
    let chars: Vec<char> = s.chars().collect();
    let ext = extension(&chars);
    let cut = |head: usize, tail: usize| {
        let t: String = chars[..head].iter().collect::<String>().trim_end().chars().chain(['…']).chain(chars[tail..].iter().copied()).collect();
        broken(&t, width, most, 5, wide) // full lines: what they do not hold is not shown at all
    };
    // how much of the name stays before its extension: less when little is left for its beginning
    for keep in [6, 3, 0] {
        let Some(tail) = ext.checked_sub(keep) else { continue };
        let head = longest(tail, |k| cut(k, tail).is_some());
        if head > 2 * keep && let Some(l) = cut(head, tail) { return l.join("\n"); }
    }
    let head = longest(chars.len(), |k| cut(k, chars.len()).is_some());
    cut(head, chars.len()).map_or_else(|| "…".into(), |l| l.join("\n"))
}

/// Where the extension of a name begins, its dot included; the end of a name without one.
fn extension(name: &[char]) -> usize {
    match name.iter().rposition(|&c| c == '.') {
        Some(dot) if dot > 0 && (2..=9).contains(&(name.len() - dot)) && !name[dot..].contains(&' ') => dot,
        _ => name.len(),
    }
}

/// The largest number up to `n` that `fits`, when all below one that fits do so too (0 is not asked).
fn longest(n: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(mid) { lo = mid; } else { hi = mid - 1; }
    }
    lo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(s: &str) -> i32 { s.chars().count() as i32 * 10 }

    #[test]
    fn a_name_that_fits_is_shown_whole() {
        assert_eq!(fit("Imagens", 160, 2, &wide), "Imagens");
        assert_eq!(fit("Área de Trabalho", 100, 2, &wide), "Área de\nTrabalho");
        assert_eq!(fit("", 100, 2, &wide), "");
        assert_eq!(fit("relatorio_final_2026.pdf", 160, 2, &wide), "relatorio_final_\n2026.pdf", "no space: it breaks behind a separator");
        assert_eq!(fit("abcdefghijklmnopqrst", 160, 2, &wide), "abcdefghijklmnop\nqrst", "nothing to break at: a full line");
        assert_eq!(fit("a bcdefghijklmnopqrst", 160, 2, &wide), "a bcdefghijklmno\npqrst", "a space too early leaves an almost empty line");
    }

    #[test]
    fn a_long_name_is_cut_in_the_middle_and_keeps_its_extension() {
        let name = "20261228_annual_report_of_the_whole_company_v12.docx";
        let two = fit(name, 160, 2, &wide);
        assert!(two.contains('…') && two.ends_with("ny_v12.docx") && two.starts_with("20261228_annual"), "{two}");
        assert_eq!(two.split('\n').count(), 2);
        let one = fit(name, 160, 1, &wide);
        assert!(one.starts_with("2026122") && one.ends_with("v12.docx") && !one.contains('\n'), "{one}");
        // no extension: a dot in a sentence, or a hidden file
        assert!(fit("Meeting notes of e.g. the third quarter and the fourth", 160, 2, &wide).ends_with("fourth"));
        assert!(fit(".a-hidden-file-with-a-name-much-too-long-for-this", 160, 2, &wide).ends_with("r-this"));
    }

    #[test]
    fn no_line_is_wider_than_the_tile_whatever_the_name() {
        let names = ["x".repeat(255), "日本語".repeat(40) + ".txt", "a b ".repeat(60), "very.long.name.with.dots.in.it.and.more.tar.gz".into(), "ação_".repeat(30) + ".jpeg", "👍".repeat(50)];
        for name in &names {
            for width in [10, 30, 50, 110, 160, 400] {
                for most in [1, 2, 3] {
                    let t = fit(name, width, most, &wide);
                    assert!(t.split('\n').count() <= most && t.split('\n').all(|l| wide(l) <= width), "{name} {width} {most}: {t}");
                }
            }
        }
    }

    #[test]
    fn all_lines_of_a_name_hold_all_of_it() {
        let name = "20261228 annual_report_of_the_whole company_v12.docx";
        let all = lines(name, 110, usize::MAX, &wide).unwrap();
        assert!(all.len() > 3 && all.iter().all(|l| wide(l) <= 110));
        let same = |s: &str| s.replace(' ', "");
        assert_eq!(same(&all.concat()), same(name));
    }
}
