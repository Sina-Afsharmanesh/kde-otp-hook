use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbus::arg::{ArgType, PropMap, RefArg, Variant};
use dbus::blocking::Connection;
use dbus::message::MatchRule;
use wl_clipboard_rs::copy::{MimeType, Options, Source};

const INTERFACE: &str = "org.kde.kdeconnect.device.conversations";
const MEMBER: &str = "conversationUpdated";

struct Event {
    text: String,
    who: String,
    box_num: i64,
    timestamp_ms: i64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args();
    let prog = args
        .next()
        .unwrap_or_else(|| "kde-otp-hook".to_string());
    let dev = match args.next() {
        Some(v) => v,
        None => {
            eprintln!("Usage: {} <DEVICE_ID>", prog);
            std::process::exit(1);
        }
    };

    let path = format!("/modules/kdeconnect/devices/{}", dev);
    let conn = Connection::new_session()?;

    let mut rule: MatchRule<'static> = MatchRule::new_signal(INTERFACE, MEMBER);
    rule.path = Some(path.into());
    rule.sender = Some("org.kde.kdeconnect".into());

    conn.add_match(rule, |(msg,): (Variant<Box<dyn RefArg>>,), bus, _| {
        if let Some(evt) = extract_event(&msg) {
            if evt.box_num == 1 && is_recent(evt.timestamp_ms, 90_000) {
                if let Some(otp) = find_otp(&evt.text) {
                    if let Err(err) = copy_to_clipboard(otp) {
                        eprintln!("clipboard copy failed: {}", err);
                    }
                    if let Err(err) = notify(bus, otp, &evt.who) {
                        eprintln!("notify failed: {}", err);
                    }
                    println!("OTP copied: {} from: {}", otp, evt.who);
                }
            }
        }
        true
    })?;

    loop {
        conn.process(Duration::from_secs(60))?;
    }
}

fn extract_event(v: &Variant<Box<dyn RefArg>>) -> Option<Event> {
    extract_from_refarg(&*v.0)
}

fn extract_from_refarg(arg: &dyn RefArg) -> Option<Event> {
    match arg.arg_type() {
        ArgType::Variant => {
            let mut iter = arg.as_iter()?;
            let inner = iter.next()?;
            extract_from_refarg(inner)
        }
        ArgType::Struct => parse_struct(arg.as_iter()?),
        _ => None,
    }
}

fn parse_struct<'a>(iter: Box<dyn Iterator<Item = &'a dyn RefArg> + 'a>) -> Option<Event> {
    let mut text: Option<String> = None;
    let mut who_names = String::new();
    let mut who_nums = String::new();
    let mut found_participants = false;
    let mut expect_box = false;
    let mut box_num: Option<i64> = None;
    let mut timestamp_ms: Option<i64> = None;
    let mut saw_first_int64 = false;

    for item in iter {
        if text.is_none() {
            if let Some(s) = item.as_str() {
                text = Some(s.to_owned());
            }
        } else if !found_participants && item.arg_type() == ArgType::Array {
            collect_participants(item, &mut who_names, &mut who_nums);
            found_participants = true;
        }

        if expect_box && box_num.is_none() {
            if let Some(v) = as_i64(item) {
                box_num = Some(v);
            }
            expect_box = false;
        }

        if item.arg_type() == ArgType::Int64 && !saw_first_int64 {
            saw_first_int64 = true;
            if let Some(v) = as_i64(item) {
                timestamp_ms = normalize_timestamp_ms(v);
            }
            expect_box = true;
        }
    }

    let text = text?;
    let box_num = box_num?;
    let timestamp_ms = timestamp_ms?;
    let who = if !who_names.is_empty() {
        who_names
    } else if !who_nums.is_empty() {
        who_nums
    } else {
        String::from("unknown")
    };

    Some(Event {
        text,
        who,
        box_num,
        timestamp_ms,
    })
}

fn collect_participants(arg: &dyn RefArg, who_names: &mut String, who_nums: &mut String) {
    let Some(iter) = arg.as_iter() else {
        return;
    };

    for elem in iter {
        if let Some(s) = elem.as_str() {
            push_who(s, who_names, who_nums);
        } else if let Some(inner) = elem.as_iter() {
            for inner_elem in inner {
                if let Some(s) = inner_elem.as_str() {
                    push_who(s, who_names, who_nums);
                }
            }
        }
    }
}

fn push_who(s: &str, who_names: &mut String, who_nums: &mut String) {
    if is_numberish(s) {
        push_join(who_nums, s);
    } else {
        push_join(who_names, s);
    }
}

fn push_join(dest: &mut String, item: &str) {
    if !dest.is_empty() {
        dest.push_str(", ");
    }
    dest.push_str(item);
}

fn is_numberish(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    if !(first == '+' || first.is_ascii_digit()) {
        return false;
    }

    for c in chars {
        if !(c.is_ascii_digit() || c == ' ' || c == '.' || c == '-') {
            return false;
        }
    }

    true
}

fn as_i64(arg: &dyn RefArg) -> Option<i64> {
    arg.as_i64()
        .or_else(|| arg.as_u64().and_then(|v| i64::try_from(v).ok()))
}

fn normalize_timestamp_ms(v: i64) -> Option<i64> {
    if v >= 1_000_000_000_000 && v <= 9_999_999_999_999 {
        Some(v)
    } else if v >= 1_000_000_000 && v <= 9_999_999_999 {
        Some(v.saturating_mul(1000))
    } else if v >= 1_000_000_000_000_000 && v <= 9_999_999_999_999_999 {
        Some(v / 1000)
    } else {
        None
    }
}

fn is_recent(ts_ms: i64, max_age_ms: i64) -> bool {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    let now_ms_u = now.as_millis();
    if now_ms_u > i64::MAX as u128 {
        return false;
    }
    let now_ms = now_ms_u as i64;
    if now_ms < ts_ms {
        return false;
    }
    now_ms - ts_ms <= max_age_ms
}

fn find_otp(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i + 3 < len {
        if ascii_lower(bytes[i]) == b'c'
            && ascii_lower(bytes[i + 1]) == b'o'
            && ascii_lower(bytes[i + 2]) == b'd'
            && ascii_lower(bytes[i + 3]) == b'e'
        {
            let mut j = i + 4;
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < len && (bytes[j] == b':' || bytes[j] == b'-') {
                j += 1;
            }
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let start = j;
            while j < len && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                return Some(&s[start..j]);
            }
        }

        i += 1;
    }

    None
}

fn ascii_lower(b: u8) -> u8 {
    if (b'A'..=b'Z').contains(&b) {
        b + 32
    } else {
        b
    }
}

fn copy_to_clipboard(otp: &str) -> Result<(), wl_clipboard_rs::copy::Error> {
    Options::new().copy(Source::Bytes(otp.as_bytes().into()), MimeType::Text)
}

fn notify(conn: &Connection, otp: &str, who: &str) -> Result<(), dbus::Error> {
    let mut msg = String::with_capacity(
        "Copied otp code: ".len() + otp.len() + "\nfrom: ".len() + who.len(),
    );
    msg.push_str("Copied otp code: ");
    msg.push_str(otp);
    msg.push_str("\nfrom: ");
    msg.push_str(who);

    let proxy = conn.with_proxy(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        Duration::from_millis(2000),
    );
    let hints: PropMap = PropMap::new();
    let actions: Vec<String> = Vec::new();
    let (_id,): (u32,) = proxy.method_call(
        "org.freedesktop.Notifications",
        "Notify",
        ("KDE Connect", 0u32, "", "KDE Connect", msg, actions, hints, -1i32),
    )?;
    Ok(())
}
