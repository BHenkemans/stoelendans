//! Short texts for addresses, ages and times.

/// The last number of an address, which is how seats are told apart.
pub fn last_part(ip: &str) -> &str {
    ip.rsplit('.').next().unwrap_or(ip)
}

/// How long ago a backup was made.
pub fn age_text(age: Option<i64>) -> String {
    match age {
        None => "no backup".to_string(),
        Some(s) if s < 60 => "just now".to_string(),
        Some(s) if s < 3600 => format!("{} min ago", s / 60),
        Some(s) if s < 86_400 => format!("{} h ago", s / 3600),
        Some(s) => format!("{} days ago", s / 86_400),
    }
}

/// `2026-12-23T15:30:00+01:00` as `23 Dec 15:30`.
pub fn time_label(iso: &str) -> String {
    let digits: String = iso.chars().filter(char::is_ascii_digit).collect();
    date_time(&digits).unwrap_or_else(|| iso.to_string())
}

/// `10.0.0.52/team.20261223T1530` as `23 Dec 15:30 from 52`.
pub fn backup_label(backup: &str) -> String {
    let label = || {
        let (ip, time) = backup.split_once("/team.")?;
        // btrbk adds `_1` to a second backup of the same minute.
        let digits: String = time
            .split('_')
            .next()?
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        Some(format!("{} from {}", date_time(&digits)?, last_part(ip)))
    };
    label().unwrap_or_else(|| backup.to_string())
}

/// `YYYYMMDDhhmm…` as `D Mon hh:mm`.
fn date_time(digits: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS.get(digits.get(4..6)?.parse::<usize>().ok()?.checked_sub(1)?)?;
    let day: u8 = digits.get(6..8)?.parse().ok()?;
    Some(format!(
        "{day} {month} {}:{}",
        digits.get(8..10)?,
        digits.get(10..12)?
    ))
}
