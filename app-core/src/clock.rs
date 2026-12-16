//! Reading a typed clock time: `14:00`, `9`, `2pm`, `2:30 PM`.

use jiff::civil::Time;

/// A time of day as typed in a form field; None when it is not one.
pub fn parse_clock(text: &str) -> Option<Time> {
    let text = text.to_ascii_lowercase().replace(' ', "");
    let (body, pm) = match (text.strip_suffix("am"), text.strip_suffix("pm")) {
        (Some(body), _) => (body, Some(false)),
        (_, Some(body)) => (body, Some(true)),
        _ => (text.as_str(), None),
    };
    let (hour, minute) = body.split_once(':').unwrap_or((body, "00"));
    let digits = |text: &str| -> Option<i8> {
        let ok = (1..=2).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
        ok.then(|| text.parse().ok()).flatten()
    };
    if body.contains(':') && minute.len() != 2 {
        return None;
    }
    let (hour, minute) = (digits(hour)?, digits(minute)?);
    if minute > 59 {
        return None;
    }
    let hour = match pm {
        Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None if hour <= 23 => hour,
        None => return None,
    };
    Time::new(hour, minute, 0, 0).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_clocks_read_the_ways_people_type_them() {
        let at = |hour, minute| Time::new(hour, minute, 0, 0).ok();
        for (text, want) in [
            ("14:00", at(14, 0)),
            ("9:30", at(9, 30)),
            ("9", at(9, 0)),
            ("2pm", at(14, 0)),
            ("2:30 PM", at(14, 30)),
            ("12am", at(0, 0)),
            ("24:00", None),
            ("13pm", None),
            ("9:3", None),
            ("noon", None),
            ("", None),
        ] {
            assert_eq!(parse_clock(text), want, "{text}");
        }
    }
}
