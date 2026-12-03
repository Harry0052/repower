#![forbid(unsafe_code)]

//! Compare public DOE design records, without certifying equipment for any use.

pub const FAMILY: &str = "liquid-immersed-single-phase";
pub const PUBLIC_SOURCE: &str =
    "https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf#page=8";
const HEADER: &str = "id,family,rating_kva,frequency_hz,primary_v,secondary_v";

#[derive(Debug, PartialEq, Eq)]
pub struct Record<'a> {
    pub id: &'a str,
    pub rating_kva: u32,
    pub frequency_hz: u32,
    pub primary_v: u32,
    pub secondary: (u32, Option<u32>),
}

fn pos_int(s: &str) -> Result<u32, &'static str> {
    if s.len() > 8 || s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid positive integer");
    }
    s.parse::<u32>().ok().filter(|n| *n != 0).ok_or("amount must be positive")
}

/// Decimal normalization including kV, rejecting sub-volt V input.
pub fn volts(value: &str, unit: &str) -> Result<u32, &'static str> {
    let (whole, frac) = value.split_once('.').unwrap_or((value, ""));
    if whole.len() > 6
        || whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > 3
        || !frac.bytes().all(|b| b.is_ascii_digit())
        || (frac.is_empty() && value.ends_with('.'))
    {
        return Err("invalid voltage");
    }
    let whole = whole.parse::<u32>().map_err(|_| "invalid voltage")?;
    let frac_milli = if frac.is_empty() {
        0
    } else {
        frac.parse::<u32>().map_err(|_| "invalid voltage")? * 10_u32.pow(3 - frac.len() as u32)
    };
    let n = match unit {
        "V" if frac_milli == 0 => whole,
        "kV" => whole * 1000 + frac_milli,
        _ => return Err("unsupported voltage unit or precision"),
    };
    if (1..=1_000_000).contains(&n) {
        Ok(n)
    } else {
        Err("voltage outside bound")
    }
}

fn secondary(s: &str) -> Result<(u32, Option<u32>), &'static str> {
    if let Some((a, b)) = s.split_once('/') {
        let (a, b) = (pos_int(a)?, pos_int(b)?);
        if a == b || a > 99_999 || b > 99_999 {
            return Err("duplicate or out-of-bound secondary marking");
        }
        Ok((a.min(b), Some(a.max(b))))
    } else {
        let a = pos_int(s)?;
        if a > 99_999 {
            return Err("out-of-bound secondary marking");
        }
        Ok((a, None))
    }
}

/// Parse only the supplied fixed six-field reference schema; not arbitrary CSV.
pub fn read_references(text: &str) -> Result<Vec<Record<'_>>, &'static str> {
    if text.len() > 64_000 {
        return Err("reference file exceeds bound");
    }
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err("unexpected header");
    }
    let mut records: Vec<Record<'_>> = Vec::new();
    for line in lines {
        if records.len() == 100 {
            return Err("reference row count exceeds bound");
        }
        let mut col = line.split(',');
        let id = col.next().ok_or("missing record identifier")?;
        let suffix = id.strip_prefix("DOE-DL").ok_or("unsupported record identifier")?;
        if suffix.len() > 2 || suffix.starts_with('0') || pos_int(suffix).is_err()
            || records.iter().any(|record| record.id == id)
        {
            return Err("invalid or duplicate record identifier");
        }
        if col.next() != Some(FAMILY) {
            return Err("unsupported transformer family");
        }
        let record = Record {
            id,
            rating_kva: pos_int(col.next().ok_or("missing capacity")?)?,
            frequency_hz: pos_int(col.next().ok_or("missing frequency")?)?,
            primary_v: volts(col.next().ok_or("missing primary marking")?, "V")?,
            secondary: secondary(col.next().ok_or("missing secondary marking")?)?,
        };
        if col.next().is_some() {
            return Err("unexpected additional field");
        }
        records.push(record);
    }
    if records.is_empty() {
        return Err("reference file is empty");
    }
    Ok(records)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    pub differences: Vec<&'static str>,
    pub review_status: &'static str,
}

/// Compare only declared markings. A public reference never satisfies asset evidence.
pub fn compare(a: &Record<'_>, b: &Record<'_>) -> Comparison {
    let mut differences = Vec::new();
    for (label, matches) in [
        ("rating_kva", a.rating_kva == b.rating_kva),
        ("frequency_hz", a.frequency_hz == b.frequency_hz),
        ("primary_v", a.primary_v == b.primary_v),
        ("secondary_v", a.secondary == b.secondary),
    ] {
        if !matches {
            differences.push(label);
        }
    }
    let review_status = if differences.is_empty() { "hold_asset_evidence" } else { "hold_declared_mismatch" };
    Comparison { differences, review_status }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_reference_units_and_differences() {
        let r = read_references(include_str!("../dist/reference.csv")).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(volts("14.4", "kV").unwrap(), r[0].primary_v);
        assert!(volts("14.4", "V").is_err());
        assert_eq!(compare(&r[0], &r[0]).review_status, "hold_asset_evidence");
        assert_eq!(compare(&r[0], &r[2]).differences, vec!["rating_kva", "secondary_v"]);
    }

    #[test]
    fn duplicates_and_instantiation_bounds() {
        let s = include_str!("../dist/reference.csv");
        let duplicate = format!("{}{}", s, s.lines().nth(1).unwrap());
        assert!(read_references(&duplicate).is_err());
        assert!(read_references(&"x".repeat(64_001)).is_err());
        assert!(volts("999999.999", "kV").is_err());
    }
}
