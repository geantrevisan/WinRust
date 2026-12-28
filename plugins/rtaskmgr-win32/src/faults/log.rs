//! Crashes and hangs from the event log of Windows. Everybody may read these two channels.
use super::{Fault, Managed, What};
use crate::startup::{events_xml, xml_unescape};

const CRASHES: &str = "*[System[(Provider[@Name='Application Error'] and EventID=1000) or (Provider[@Name='Application Hang'] and EventID=1002) or (Provider[@Name='.NET Runtime'] and EventID=1026)]]";
const ACROSS: &str = "*[System[Provider[@Name='Windows Error Reporting'] and EventID=1001]] and *[EventData[Data[@Name='EventName']='AppHangXProcB1']]";
const SYSTEM: &str = "*[System[(Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41) or (Provider[@Name='Display'] and EventID=4101)]]";

pub(super) fn read() -> Vec<Fault> {
    let mut out = parse(&events_xml("Application", CRASHES, 400), &events_xml("Application", ACROSS, 100));
    out.extend(parse(&events_xml("System", SYSTEM, 60), ""));
    out
}

/// The values of an event in their order, with their names (older versions of Windows give none).
fn fields(ev: &str) -> Vec<(String, String)> {
    ev.split("<Data").skip(1).filter_map(|d| {
        let (head, rest) = d.split_once('>')?;
        let name = head.split("Name='").nth(1).and_then(|n| n.split('\'').next()).unwrap_or_default();
        let value = if head.ends_with('/') { "" } else { rest.split("</Data>").next()? };
        Some((name.to_string(), xml_unescape(value)))
    }).collect()
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).unwrap_or(0)
}

fn attribute<'a>(ev: &'a str, name: &str) -> &'a str {
    ev.split(name).nth(1).and_then(|s| s.strip_prefix("='")).and_then(|s| s.split('\'').next()).unwrap_or_default()
}

/// `across`: the reports about programs that waited for another one.
pub(super) fn parse(xml: &str, across: &str) -> Vec<Fault> {
    let reports: Vec<String> = across.split("<Event ").skip(1).flat_map(|e| fields(e).into_iter().filter(|f| f.0 == "ReportId").map(|f| f.1)).collect();
    let mut out: Vec<Fault> = vec![];
    let mut managed: Vec<(String, String, Managed)> = vec![];
    for ev in xml.split("<Event ").skip(1) {
        let utc: String = attribute(ev, "SystemTime").chars().take(19).collect::<String>().replace('T', " ");
        let data = fields(ev);
        let get = |name: &str, at: usize| data.iter().find(|f| f.0 == name).or(data.get(at).filter(|f| f.0.is_empty())).map(|f| f.1.trim().to_string()).unwrap_or_default();
        if utc.len() < 19 {
            continue;
        }
        let fault = match attribute(ev, "Provider Name") {
            "Application Error" => Fault {
                version: get("AppVersion", 1),
                ..Fault::new(utc, get("AppName", 0), get("AppPath", 10), What::Crash { code: hex(&get("ExceptionCode", 6)), module: get("ModuleName", 3), module_path: get("ModulePath", 11), offset: get("FaultingOffset", 7), managed: None })
            },
            "Application Hang" => {
                let report = get("ReportId", 6);
                Fault { version: get("AppVersion", 1), ..Fault::new(utc, get("AppName", 0), get("ExeFileName", 5), What::Hang { across: get("HangType", 9).starts_with("Cross") || reports.contains(&report) }) }
            }
            ".NET Runtime" => {
                managed.extend(data.first().and_then(|d| net(&d.1)).map(|(app, m)| (utc, app, m)));
                continue;
            }
            "Microsoft-Windows-Kernel-Power" => Fault::new(utc, String::new(), String::new(), What::PowerLoss { code: get("BugcheckCode", 0).parse().unwrap_or(0), button: get("LongPowerButtonPressDetected", 99) == "true" }),
            "Display" => Fault::new(utc, String::new(), String::new(), What::Display { driver: get("", 0) }),
            _ => continue,
        };
        out.push(fault);
    }
    for (utc, app, net) in managed {
        // Windows notes the crash itself a moment later; not every one: then this is all there is
        let near = |f: &Fault| f.app.eq_ignore_ascii_case(&app) && f.utc.get(..10) == utc.get(..10) && seconds(&f.utc).abs_diff(seconds(&utc)) <= 60;
        match out.iter_mut().find(|f| matches!(f.what, What::Crash { managed: None, .. }) && near(f)) {
            Some(Fault { what: What::Crash { managed, .. }, .. }) => *managed = Some(net),
            _ => out.push(Fault::new(utc, app, String::new(), What::Crash { code: 0xE043_4352, module: String::new(), module_path: String::new(), offset: String::new(), managed: Some(net) })),
        }
    }
    out
}

/// The second of the day.
fn seconds(utc: &str) -> u32 {
    utc.get(11..).map_or(0, |t| t.split(':').fold(0, |s, p| s * 60 + p.parse::<u32>().unwrap_or(0)))
}

/// The note of the .NET runtime: "Application: a.exe … Exception Info: Type: message / at Method(..) in file:line 5".
fn net(text: &str) -> Option<(String, Managed)> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let app = lines.iter().find_map(|l| l.strip_prefix("Application: "))?.to_string();
    let info = lines.iter().position(|l| l.starts_with("Exception Info: "));
    let (exception, message) = info.map_or(("", ""), |i| {
        let l = &lines[i]["Exception Info: ".len()..];
        l.split_once(": ").unwrap_or((l, ""))
    });
    let stack: Vec<String> = lines.iter().filter_map(|l| l.strip_prefix("at ")).map(String::from).collect();
    let own = |l: &&String| !["System.", "Microsoft.", "MS.", "Interop"].iter().any(|p| l.starts_with(p));
    let frame = stack.iter().find(own).or(stack.first()).cloned().unwrap_or_default();
    let (method, source) = match frame.split_once(") in ") {
        Some((m, s)) => (format!("{m})"), Some(s.replace(":line ", ":"))),
        None => (frame, None),
    };
    Some((app, Managed { exception: exception.trim_end_matches(':').into(), message: message.into(), method, source, stack }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "<Event xmlns='x'><System><Provider Name='";

    fn event(provider: &str, utc: &str, data: &str) -> String {
        format!("{HEAD}{provider}' Guid='{{1}}'/><EventID>1</EventID><TimeCreated SystemTime='{utc}.4143587Z'/></System><EventData>{data}</EventData></Event>")
    }

    fn named(pairs: &[(&str, &str)]) -> String {
        pairs.iter().map(|(n, v)| format!("<Data Name='{n}'>{v}</Data>")).collect()
    }

    #[test]
    fn crashes_have_their_module_and_code() {
        let data = [("AppName", "a.exe"), ("AppVersion", "1.2"), ("ModuleName", "wosc.dll_unloaded"), ("ExceptionCode", "c0000005"), ("FaultingOffset", "2787c"), ("AppPath", r"C:\a\a.exe"), ("ModulePath", "wosc.dll")];
        let all = parse(&event("Application Error", "2026-12-27T06:38:59", &named(&data)), "");
        assert_eq!((all[0].utc.as_str(), all[0].app.as_str(), all[0].version.as_str(), all[0].path.as_str()), ("2026-12-27 06:38:59", "a.exe", "1.2", r"C:\a\a.exe"));
        assert_eq!(all[0].what, What::Crash { code: 0xC000_0005, module: "wosc.dll_unloaded".into(), module_path: "wosc.dll".into(), offset: "2787c".into(), managed: None });
        // without names, as in older versions of Windows
        let plain: String = ["b.exe", "3.0", "t", "ntdll.dll", "v", "t", "c0000374", "ff"].iter().map(|v| format!("<Data>{v}</Data>")).collect();
        let all = parse(&event("Application Error", "2026-12-27T06:38:59", &plain), "");
        assert!(matches!(&all[0].what, What::Crash { code: 0xC000_0374, module, .. } if module == "ntdll.dll"));
    }

    #[test]
    fn a_dotnet_crash_says_the_line() {
        let text = "Application: a.exe\r\nCoreCLR Version: 10\r\nException Info: System.NullReferenceException: Object reference\r\n   at System.Linq.Go()\r\n   at Shop.Cart.&lt;Add&gt;b__0(String d) in C:\\src\\Cart.cs:line 42\r\n   at System.Main()\r\n";
        let xml = event("Application Error", "2026-12-27T06:39:10", &named(&[("AppName", "A.exe"), ("ExceptionCode", "e0434352")])) + &event(".NET Runtime", "2026-12-27T06:39:05", &format!("<Data>{text}</Data>"));
        let all = parse(&xml, "");
        assert_eq!(all.len(), 1, "one crash, noted twice");
        let What::Crash { managed: Some(m), .. } = &all[0].what else { panic!("{all:?}") };
        assert_eq!((m.exception.as_str(), m.message.as_str(), m.method.as_str()), ("System.NullReferenceException", "Object reference", "Shop.Cart.<Add>b__0(String d)"));
        assert_eq!((m.source.as_deref(), m.stack.len()), (Some(r"C:\src\Cart.cs:42"), 3));
        // alone when Windows did not note the crash
        assert_eq!(parse(&event(".NET Runtime", "2026-12-27T06:39:05", &format!("<Data>{text}</Data>")), "").len(), 1);
    }

    #[test]
    fn hangs_know_whether_another_program_was_waited_for() {
        let hang = |report: &str| event("Application Hang", "2026-12-28T13:44:13", &named(&[("AppName", "a.exe"), ("ReportId", report), ("HangType", "Unknown")]));
        let reports = event("Windows Error Reporting", "2026-12-28T13:44:20", &named(&[("ReportId", "two")]));
        assert_eq!(parse(&hang("one"), &reports)[0].what, What::Hang { across: false });
        assert_eq!(parse(&hang("two"), &reports)[0].what, What::Hang { across: true });
    }

    #[test]
    fn the_computer_itself() {
        let xml = event("Microsoft-Windows-Kernel-Power", "2026-12-14T22:25:11", &named(&[("BugcheckCode", "159"), ("LongPowerButtonPressDetected", "false")])) + &event("Display", "2026-12-14T22:00:00", "<Data>amdkmdag</Data><Data/>");
        let all = parse(&xml, "");
        assert_eq!(all[0].what, What::PowerLoss { code: 159, button: false });
        assert_eq!(all[1].what, What::Display { driver: "amdkmdag".into() });
    }
}
