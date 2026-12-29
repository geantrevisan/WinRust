//! Seconds on the clocks of the bars: one switch, whatever keeps the choice. A clock with a time format of its own keeps it
//! there, Oxid in `glass.txt`, and the system's format in Windows' own setting. The bar reads them the same way (`clock.rs`).

use super::{ClockFormat, clock_format, reload_topbar, set_clock_format};
use winrust_common::{reg, style};

const ADVANCED: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SECONDS: &str = "ShowSecondsInSystemClock";

#[derive(PartialEq, Debug)]
enum Keeper { Format, Glass, Windows }

fn keeper(hour: u8, glass: bool) -> Keeper {
    if hour != 0 { Keeper::Format } else if glass { Keeper::Glass } else { Keeper::Windows }
}

fn now() -> Keeper { keeper(clock_format().hour, style::style().glass()) }

pub(super) fn on() -> bool {
    match now() {
        Keeper::Format => clock_format().seconds,
        Keeper::Glass => style::glass_cfg().seconds,
        Keeper::Windows => reg::get_dword(ADVANCED, SECONDS) == Some(1),
    }
}

pub(super) fn toggle() {
    let next = !on();
    match now() {
        Keeper::Format => return set_clock_format(ClockFormat { seconds: next, ..clock_format() }),
        Keeper::Glass => {
            let mut cfg = style::glass_cfg();
            cfg.seconds = next;
            let _ = style::save_glass(&cfg);
            style::broadcast();
        }
        Keeper::Windows => { reg::set_dword(ADVANCED, SECONDS, u32::from(next)); }
    }
    reload_topbar(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clocks_own_format_goes_before_the_look() {
        assert_eq!((keeper(24, true), keeper(12, false)), (Keeper::Format, Keeper::Format));
        assert_eq!((keeper(0, true), keeper(0, false)), (Keeper::Glass, Keeper::Windows));
    }
}
