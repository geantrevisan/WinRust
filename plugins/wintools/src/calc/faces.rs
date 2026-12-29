//! What the calculator's buttons show and how they look. Their window texts, which screen readers read, and what they type stay as `ui`'s
//! tables have them.
use super::ui::{BASE, MEMORY};
use crate::gui::{KIND_ACCENT, KIND_DIGIT, KIND_FLAT, KIND_KEY};

/// The sign on the button `key`.
pub(super) fn face(key: &str) -> &str {
    match key {
        "sqrt" => "√",
        "^" => "xʸ",
        "*" => "×",
        "/" => "÷",
        "-" => "−",
        "asin" => "sin⁻¹",
        "acos" => "cos⁻¹",
        "atan" => "tan⁻¹",
        "exp" => "eˣ",
        "!" => "n!",
        k => k.trim(),
    }
}

/// How theme paints it: digits, operators and functions, the memory and "=" each have a tone.
pub(super) fn kind(key: &str) -> usize {
    match key {
        "=" => KIND_ACCENT,
        "±" | "." => KIND_DIGIT,
        k if MEMORY.contains(&k) => KIND_FLAT,
        k if BASE.contains(&k) && k.bytes().all(|b| b.is_ascii_digit()) => KIND_DIGIT,
        _ => KIND_KEY,
    }
}

/// The size of the display's digits, the largest of `sizes` (largest first) whose text, `width` wide at the first size, fits in `room`.
pub(super) fn display_size(width: i32, room: i32, sizes: &[i32]) -> i32 {
    let first = sizes[0].max(1);
    sizes.iter().copied().find(|s| width * s / first <= room).unwrap_or(sizes[sizes.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::{eval::{clean, eval}, keys::typed, ui::{Mode::*, PROG, SCI}};

    #[test]
    fn a_button_types_what_its_face_says() {
        for (key, sum, face_sum) in [("*", "8*2", "8×2"), ("/", "8/2", "8÷2"), ("-", "8-2", "8−2"), ("sqrt", "sqrt(16)", "√(16)"), ("+", "8+2", "8+2")] {
            let with_key = if typed(key).ends_with('(') { format!("{}16)", typed(key)) } else { format!("8{}2", typed(key)) };
            assert_eq!(with_key, sum);
            assert!(face_sum.contains(face(key)), "{key}");
            assert!(eval(sum).is_some() && eval(sum) == eval(face_sum), "{key}");
            assert_eq!(clean(sum, Standard), sum); // the field takes it as it is
        }
        assert_eq!((face("^"), eval(&format!("8{}2", typed("^")))), ("xʸ", Some(64.0)));
    }

    #[test]
    fn everything_a_button_types_can_be_worked_out() {
        for (keys, mode) in [(&BASE[..], Standard), (&SCI[..], Scientific), (&PROG[6..], Programmer)] {
            for key in keys.iter().filter(|k| !["(", ")", "C", "⌫", "±", "="].contains(k)) {
                let t = typed(key);
                let sums = [format!("8{t}2"), format!("{t}1)"), format!("8{t}"), format!("{t}2")];
                assert!(sums.iter().any(|s| clean(s, mode) == *s && eval(s).is_some()), "{key} types {t}");
            }
        }
    }

    #[test]
    fn faces_differ_and_kinds_are_as_painted() {
        for keys in [&BASE[..], &SCI[..], &PROG[..]] {
            let faces: Vec<_> = keys.iter().map(|k| face(k)).collect();
            assert!((1..faces.len()).all(|i| !faces[i].is_empty() && !faces[..i].contains(&faces[i])), "{faces:?}");
        }
        assert_eq!(["7", "0", ".", "±", "+", "C", "sqrt", "sin", "A", "MC", "="].map(kind),
            [KIND_DIGIT, KIND_DIGIT, KIND_DIGIT, KIND_DIGIT, KIND_KEY, KIND_KEY, KIND_KEY, KIND_KEY, KIND_KEY, KIND_FLAT, KIND_ACCENT]);
    }

    #[test]
    fn long_sums_get_smaller_digits() {
        // 700 wide at 28 is just 500 wide at 20
        assert_eq!([100, 520, 700, 720, 5000].map(|w| display_size(w, 500, &[28, 20, 14])), [28, 20, 20, 14, 14]);
    }
}
