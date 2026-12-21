//! UTC clocks for the request runtime. No locale or OS timezone dependency.
use super::*;
pub(super) fn now() -> R<(i64, u32)> {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "clock")?;
    Ok((d.as_secs() as i64, d.subsec_micros()))
}
pub(super) fn format(fmt: &str, (sec, us): (i64, u32)) -> R<V> {
    let days = sec.div_euclid(86400);
    if !(-719162..=2932896).contains(&days) {
        return Err("calendar year outside 1..9999".into());
    }
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut year = 1;
    let mut rest = days + 719162;
    year += 400 * (rest / 146097);
    rest %= 146097;
    while rest >= 365 + i64::from(leap(year)) {
        rest -= 365 + i64::from(leap(year));
        year += 1
    }
    let months = [
        31,
        28 + i64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut m = 0;
    while rest >= months[m] {
        rest -= months[m];
        m += 1
    }
    let day = rest + 1;
    let seconds = sec.rem_euclid(86400);
    let mut output = String::new();
    let mut chars = fmt.chars();
    while let Some(ch) = chars.next() {
        let piece = match ch {
            'Y' => format!("{year:04}"),
            'm' => format!("{:02}", m + 1),
            'n' => (m + 1).to_string(),
            'd' => format!("{day:02}"),
            'j' => day.to_string(),
            'M' => [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][m]
                .into(),
            'D' => ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize]
                .into(),
            'H' => format!("{:02}", seconds / 3600),
            'i' => format!("{:02}", seconds / 60 % 60),
            's' => format!("{:02}", seconds % 60),
            'U' => sec.to_string(),
            'u' => format!("{us:06}"),
            'v' => format!("{:03}", us / 1000),
            '\\' => chars.next().ok_or("date escape")?.to_string(),
            _ if !ch.is_ascii_alphabetic() => ch.to_string(),
            _ => return Err(format!("unsupported date format {ch}")),
        };
        output.push_str(&piece);
        if output.len() > OUTPUT_LIMIT {
            return Err("date size".into());
        }
    }
    text(&output)
}
impl Request {
    pub(super) fn zone_call(&mut self, id: ObjectId, name: &str, args: &[V]) -> R<V> {
        if name == "__construct" {
            let zone = string(args.first().ok_or("timezone required")?)?;
            if !matches!(zone.as_str(), "UTC" | "Etc/UTC" | "GMT" | "+00:00" | "Z") {
                return Err("unsupported timezone".into());
            }
            self.zones.insert(id, zone);
            return Ok(V::Null);
        }
        text(self.zones.get(&id).ok_or("uninitialized timezone")?)
    }
    pub(super) fn date_call(&mut self, id: ObjectId, name: &str, args: &[V]) -> R<V> {
        if name == "__construct" {
            if args.get(1).is_some_and(|v| {
                !matches!(v, V::Null) && !matches!(v,V::Object(o) if self.zones.contains_key(o))
            }) {
                return Err("explicit timezone unsupported".into());
            }
            let t = match args.first().map(string).transpose()?.as_deref() {
                None | Some("" | "now") => now()?,
                Some(v) if v.starts_with('@') => (v[1..].parse().map_err(|_| "timestamp")?, 0),
                _ => return Err("unsupported date input".into()),
            };
            self.dates.insert(id, t);
            return Ok(V::Null);
        }
        let t = *self.dates.get(&id).ok_or("uninitialized date")?;
        match name {
            "setTimezone"
                if matches!(args.first(),Some(V::Object(zone)) if self.zones.contains_key(zone))
                    && self.is_a(&self.object_class(&V::Object(id))?, "DateTime") =>
            {
                Ok(V::Object(id))
            }
            "getTimestamp" => Ok(V::Int(t.0)),
            "format" => format(&string(args.first().ok_or("missing format")?)?, t),
            _ => Err(format!("unsupported date method {name}")),
        }
    }
}
