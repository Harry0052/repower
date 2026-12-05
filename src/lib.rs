#![deny(unsafe_code)]

//! Screen declared distribution-transformer efficiencies against 10 CFR 431.196.
//!
//! Every published number is read from the extracted public tables. The loss
//! figure is the definitional rearrangement of efficiency at the statutory load,
//! not a measured test.

pub const SCHEMA: &str = "repower-catalog.v2";
pub const REVIEW_DATE: i32 = 20261204;
const MAX_CSV_BYTES: usize = 1_000_000;
const MAX_ROWS: usize = 2_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub standards: Vec<Standard>,
    pub shipments: Vec<Shipment>,
    pub design_lines: Vec<DesignLine>,
    pub levels: Vec<Level>,
    pub eia: Vec<EiaYear>,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standard {
    pub table_index: u8,
    pub class_name: &'static str,
    pub class_code: i32,
    pub scope: Scope,
    pub start: i32,
    pub end: Option<i32>,
    pub load_percent: u8,
    pub phase: u8,
    pub bil: i32,
    pub kva_milli: i32,
    pub kva: String,
    pub efficiency_hundredths: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    NonSubmersible,
    SubmersibleOnly,
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shipment {
    pub phase: u8,
    pub kva_milli: i32,
    pub kva: String,
    pub units: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesignLine {
    pub id: String,
    pub kva_milli: i32,
    pub kva: String,
    pub phase: u8,
    pub frequency_hz: u16,
    pub primary_marking: String,
    pub secondary_marking: String,
    pub bil_kv: u16,
    pub tank: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub id: String,
    pub level_index: u8,
    pub efficiency_hundredths: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EiaYear {
    pub year: i32,
    pub losses_unaccounted_thousand_mwh: i64,
    pub direct_use_thousand_mwh: i64,
    pub total_disposition_thousand_mwh: i64,
    pub total_supply_thousand_mwh: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub sha256: String,
    pub bytes: u64,
    pub retrieved: String,
    pub url: String,
    pub licence: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    pub num: i128,
    pub den: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub code: i32,
    pub floor: Option<Ratio>,
    pub interpolated: bool,
    pub load_percent: u8,
    pub loss_milliwatts: Option<i64>,
    pub note: &'static str,
}

pub fn published() -> Model {
    load_tables(
        include_str!("../data/standards.csv"),
        include_str!("../data/shipments.csv"),
        include_str!("../data/design_lines.csv"),
        include_str!("../data/design_line_levels.csv"),
        include_str!("../data/eia_disposition.csv"),
        include_str!("../data/sources.csv"),
    )
    .expect("pinned tables")
}

pub fn load_tables(
    standards: &str,
    shipments: &str,
    design_lines: &str,
    levels: &str,
    eia: &str,
    sources: &str,
) -> Result<Model, &'static str> {
    let standards = parse_standards(standards)?;
    let shipments = parse_shipments(shipments)?;
    let design_lines = parse_design_lines(design_lines)?;
    let levels = parse_levels(levels)?;
    let eia = parse_eia(eia)?;
    let sources = parse_sources(sources)?;
    if standards.is_empty() || eia.is_empty() || design_lines.is_empty() {
        return Err("a required table is empty");
    }
    Ok(Model {
        standards,
        shipments,
        design_lines,
        levels,
        eia,
        sources,
    })
}

pub fn screen(
    model: &Model,
    class_code: i32,
    submersible: bool,
    phase: u8,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
) -> Screen {
    let note = "Compares a declared efficiency with a published floor. Not a certification, test report, or installation decision.";
    if !valid_ymd(ymd) || kva_milli <= 0 || phase != 1 && phase != 3 {
        return fail(-1, note);
    }
    if class_code == 3 && bil == 0 {
        return fail(-5, note);
    }
    if class_code != 2 && submersible {
        return fail(-1, note);
    }
    let series: Vec<&Standard> = model
        .standards
        .iter()
        .filter(|row| row_matches(row, class_code, submersible, phase, bil, ymd))
        .collect();
    if series.is_empty() {
        let any_class = model.standards.iter().any(|row| {
            row.class_code == class_code
                && row.phase == phase
                && row.bil == bil
                && scope_matches(row.scope, submersible)
        });
        return fail(if any_class { -2 } else { -1 }, note);
    }
    let mut series = series;
    series.sort_by_key(|row| row.kva_milli);
    if kva_milli < series[0].kva_milli {
        return fail(-3, note);
    }
    if kva_milli > series[series.len() - 1].kva_milli {
        return fail(-4, note);
    }
    if let Some(exact) = series.iter().find(|row| row.kva_milli == kva_milli) {
        return finish(
            Ratio {
                num: exact.efficiency_hundredths as i128,
                den: 1,
            },
            false,
            exact.load_percent,
            kva_milli,
            note,
        );
    }
    let mut lower = None;
    let mut upper = None;
    for row in &series {
        if row.kva_milli < kva_milli {
            lower = Some(*row);
        } else if row.kva_milli > kva_milli && upper.is_none() {
            upper = Some(*row);
        }
    }
    let (Some(lower), Some(upper)) = (lower, upper) else {
        return fail(-4, note);
    };
    if lower.load_percent != upper.load_percent {
        return fail(-1, note);
    }
    let span = i128::from(upper.kva_milli - lower.kva_milli);
    let num = i128::from(lower.efficiency_hundredths) * i128::from(upper.kva_milli - kva_milli)
        + i128::from(upper.efficiency_hundredths) * i128::from(kva_milli - lower.kva_milli);
    finish(reduce(num, span), true, lower.load_percent, kva_milli, note)
}

fn finish(
    floor: Ratio,
    interpolated: bool,
    load_percent: u8,
    kva_milli: i32,
    note: &'static str,
) -> Screen {
    let loss = loss_milliwatts(kva_milli, load_percent, &floor);
    Screen {
        code: 0,
        floor: Some(floor),
        interpolated,
        load_percent,
        loss_milliwatts: Some(loss),
        note,
    }
}

fn fail(code: i32, note: &'static str) -> Screen {
    Screen {
        code,
        floor: None,
        interpolated: false,
        load_percent: 0,
        loss_milliwatts: None,
        note,
    }
}

pub fn meets(floor: &Ratio, declared_tenthousandths: i32) -> bool {
    i128::from(declared_tenthousandths) * floor.den >= floor.num * 100
}

pub fn loss_milliwatts(kva_milli: i32, load_percent: u8, floor: &Ratio) -> i64 {
    let (load_num, load_den) = match load_percent {
        50 => (1i128, 2i128),
        35 => (7, 20),
        _ => return 0,
    };
    // loss_mW = kva_milli * load_num * 1000 * (den*10000 - num) / (load_den * num)
    let deficit = floor.den * 10_000 - floor.num;
    let num = i128::from(kva_milli) * load_num * 1_000 * deficit;
    let den = load_den * floor.num;
    div_round_half_up(num, den) as i64
}

fn row_matches(
    row: &Standard,
    class_code: i32,
    submersible: bool,
    phase: u8,
    bil: i32,
    ymd: i32,
) -> bool {
    row.class_code == class_code
        && row.phase == phase
        && row.bil == bil
        && scope_matches(row.scope, submersible)
        && ymd >= row.start
        && row.end.map(|end| ymd < end).unwrap_or(true)
}

fn scope_matches(scope: Scope, submersible: bool) -> bool {
    match scope {
        Scope::All | Scope::NotApplicable => !submersible || scope == Scope::All,
        Scope::NonSubmersible => !submersible,
        Scope::SubmersibleOnly => submersible,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub class_name: &'static str,
    pub phase: u8,
    pub bil: i32,
    pub smaller_kva: String,
    pub larger_kva: String,
    pub smaller_hundredths: i32,
    pub larger_hundredths: i32,
    pub drop_hundredths: i32,
    pub in_force_smaller: i32,
    pub in_force_larger: i32,
    pub shipments_smaller: i64,
    pub shipments_larger: i64,
    pub plurality_kva: String,
    pub plurality_units: i64,
    pub plurality_base: i64,
    pub plurality_thousandths: i32,
    pub eia_low_year: i32,
    pub eia_low_thousandths: i32,
    pub eia_latest_year: i32,
    pub eia_latest_thousandths: i32,
    pub eia_latest_losses: i64,
    pub headline: String,
    pub design_dip_id: String,
    pub design_dip_from: i32,
    pub design_dip_to: i32,
}

pub fn finding(model: &Model) -> Result<Finding, &'static str> {
    let mut best: Option<Step> = None;
    for series in series_of(model, Some(20290423)) {
        for pair in series.windows(2) {
            let drop = pair[0].efficiency_hundredths - pair[1].efficiency_hundredths;
            if drop <= 0 {
                continue;
            }
            let step = Step {
                rows: [pair[0].clone(), pair[1].clone()],
                drop,
            };
            let replace = match &best {
                None => true,
                Some(current) => {
                    step.drop > current.drop
                        || step.drop == current.drop
                            && step.rows[0].kva_milli < current.rows[0].kva_milli
                }
            };
            if replace {
                best = Some(step);
            }
        }
    }
    let best = best.ok_or("no backward step in the 2029 floors")?;
    let smaller = &best.rows[0];
    let larger = &best.rows[1];
    let in_force_series = series_of(model, None)
        .into_iter()
        .find(|series| {
            series.iter().any(|row| {
                row.class_code == smaller.class_code
                    && row.phase == smaller.phase
                    && row.bil == smaller.bil
                    && scope_matches(row.scope, false)
                    && REVIEW_DATE >= row.start
                    && row.end.map(|end| REVIEW_DATE < end).unwrap_or(true)
                    && row.kva_milli == smaller.kva_milli
            })
        })
        .ok_or("no in-force series for the finding")?;
    let in_small = in_force_series
        .iter()
        .find(|row| row.kva_milli == smaller.kva_milli)
        .ok_or("missing in-force kVA")?;
    let in_large = in_force_series
        .iter()
        .find(|row| row.kva_milli == larger.kva_milli)
        .ok_or("missing in-force kVA")?;
    let ship_small =
        shipment_units(model, smaller.phase, smaller.kva_milli).ok_or("missing shipment")?;
    let ship_large =
        shipment_units(model, larger.phase, larger.kva_milli).ok_or("missing shipment")?;
    let (plurality_kva, plurality_units, plurality_base, plurality_thousandths) = plurality(model)?;
    let (
        eia_low_year,
        eia_low_thousandths,
        eia_latest_year,
        eia_latest_thousandths,
        eia_latest_losses,
    ) = eia_rates(model)?;
    let dips = design_dips(model);
    if dips.len() != 1 {
        return Err("expected one non-monotonic design-line step");
    }
    let phase_word = if smaller.phase == 3 {
        "three-phase"
    } else {
        "single-phase"
    };
    let headline = format!(
        "On the {class} {phase} floor for units manufactured on or after 23 April 2029, {large_kva} kVA is required to be less efficient than {small_kva} kVA: {large_eff}% versus {small_eff}% at {load} percent load. That {drop} percentage-point drop is the largest backward step in the codified 2029 floors. DOE's 2009 shipment table lists {large_units} units at {large_kva} kVA and {small_units} at {small_kva} kVA. A unit manufactured on 4 December 2026 is still on the earlier floor, where {large_kva} kVA ({force_large}%) must be more efficient than {small_kva} kVA ({force_small}%).",
        class = smaller.class_name,
        phase = phase_word,
        large_kva = larger.kva,
        small_kva = smaller.kva,
        large_eff = format_hundredths(larger.efficiency_hundredths),
        small_eff = format_hundredths(smaller.efficiency_hundredths),
        load = smaller.load_percent,
        drop = format!("{}.{:02}", best.drop / 100, best.drop % 100),
        large_units = format_int(ship_large),
        small_units = format_int(ship_small),
        force_large = format_hundredths(in_large.efficiency_hundredths),
        force_small = format_hundredths(in_small.efficiency_hundredths),
    );
    Ok(Finding {
        class_name: smaller.class_name,
        phase: smaller.phase,
        bil: smaller.bil,
        smaller_kva: smaller.kva.clone(),
        larger_kva: larger.kva.clone(),
        smaller_hundredths: smaller.efficiency_hundredths,
        larger_hundredths: larger.efficiency_hundredths,
        drop_hundredths: best.drop,
        in_force_smaller: in_small.efficiency_hundredths,
        in_force_larger: in_large.efficiency_hundredths,
        shipments_smaller: ship_small,
        shipments_larger: ship_large,
        plurality_kva,
        plurality_units,
        plurality_base,
        plurality_thousandths,
        eia_low_year,
        eia_low_thousandths,
        eia_latest_year,
        eia_latest_thousandths,
        eia_latest_losses,
        headline,
        design_dip_id: dips[0].0.clone(),
        design_dip_from: dips[0].1,
        design_dip_to: dips[0].2,
    })
}

struct Step {
    rows: [Standard; 2],
    drop: i32,
}

fn series_of(model: &Model, start: Option<i32>) -> Vec<Vec<Standard>> {
    let mut groups: Vec<Vec<Standard>> = Vec::new();
    for row in &model.standards {
        if start.is_some() && Some(row.start) != start {
            continue;
        }
        if let Some(group) = groups.iter_mut().find(|group| {
            let head = &group[0];
            head.class_code == row.class_code
                && head.scope == row.scope
                && head.phase == row.phase
                && head.bil == row.bil
                && head.start == row.start
                && head.end == row.end
        }) {
            group.push(row.clone());
        } else {
            groups.push(vec![row.clone()]);
        }
    }
    for group in &mut groups {
        group.sort_by_key(|row| row.kva_milli);
    }
    groups
}

fn shipment_units(model: &Model, phase: u8, kva_milli: i32) -> Option<i64> {
    model
        .shipments
        .iter()
        .find(|row| row.phase == phase && row.kva_milli == kva_milli)
        .and_then(|row| row.units)
}

fn plurality(model: &Model) -> Result<(String, i64, i64, i32), &'static str> {
    let rows: Vec<&Shipment> = model
        .shipments
        .iter()
        .filter(|row| row.phase == 1 && row.units.is_some())
        .collect();
    let total: i64 = rows.iter().map(|row| row.units.unwrap()).sum();
    let best = rows
        .iter()
        .max_by_key(|row| row.units)
        .ok_or("no single-phase shipments")?;
    let units = best.units.unwrap();
    let thousandths = div_round_half_up(i128::from(units) * 100_000, i128::from(total)) as i32;
    Ok((best.kva.clone(), units, total, thousandths))
}

fn eia_rates(model: &Model) -> Result<(i32, i32, i32, i32, i64), &'static str> {
    let mut best: Option<(i32, i32)> = None;
    for year in &model.eia {
        if year.total_supply_thousand_mwh != year.total_disposition_thousand_mwh {
            return Err("EIA supply and disposition do not balance");
        }
        let grid = year.total_disposition_thousand_mwh - year.direct_use_thousand_mwh;
        if grid <= 0 {
            return Err("EIA grid-bound electricity is not positive");
        }
        let rate = div_round_half_up(
            i128::from(year.losses_unaccounted_thousand_mwh) * 100_000,
            i128::from(grid),
        ) as i32;
        let replace = match best {
            None => true,
            Some((_, current)) => rate < current,
        };
        if replace {
            best = Some((year.year, rate));
        }
    }
    let (low_year, low_rate) = best.ok_or("no EIA rows")?;
    let latest = model.eia.last().ok_or("no EIA rows")?;
    let grid = latest.total_disposition_thousand_mwh - latest.direct_use_thousand_mwh;
    let latest_rate = div_round_half_up(
        i128::from(latest.losses_unaccounted_thousand_mwh) * 100_000,
        i128::from(grid),
    ) as i32;
    Ok((
        low_year,
        low_rate,
        latest.year,
        latest_rate,
        latest.losses_unaccounted_thousand_mwh,
    ))
}

fn design_dips(model: &Model) -> Vec<(String, i32, i32)> {
    let mut dips = Vec::new();
    let mut ids: Vec<&str> = model.levels.iter().map(|level| level.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let mut levels: Vec<&Level> = model.levels.iter().filter(|level| level.id == id).collect();
        levels.sort_by_key(|level| level.level_index);
        for pair in levels.windows(2) {
            if pair[1].efficiency_hundredths < pair[0].efficiency_hundredths {
                dips.push((
                    id.to_string(),
                    pair[0].efficiency_hundredths,
                    pair[1].efficiency_hundredths,
                ));
            }
        }
    }
    dips
}

pub fn catalog_json(model: &Model) -> Result<String, &'static str> {
    let found = finding(model)?;
    let mut standards = Vec::new();
    for row in &model.standards {
        let floor = Ratio {
            num: i128::from(row.efficiency_hundredths),
            den: 1,
        };
        standards.push(obj([
            (
                "allowed_loss_watts",
                Json::Str(format_watts(loss_milliwatts(
                    row.kva_milli,
                    row.load_percent,
                    &floor,
                ))),
            ),
            (
                "bil",
                if row.bil == 0 {
                    Json::Null
                } else {
                    Json::Str(bil_name(row.bil).to_string())
                },
            ),
            ("class", Json::Str(row.class_name.to_string())),
            (
                "effective_end",
                match row.end {
                    Some(end) => Json::Str(format_ymd(end)),
                    None => Json::Null,
                },
            ),
            ("effective_start", Json::Str(format_ymd(row.start))),
            (
                "efficiency",
                Json::Str(format_hundredths(row.efficiency_hundredths)),
            ),
            (
                "efficiency_hundredths",
                Json::Int(i64::from(row.efficiency_hundredths)),
            ),
            ("kva", Json::Str(row.kva.clone())),
            ("load_percent", Json::Int(i64::from(row.load_percent))),
            ("phase", Json::Str(phase_name(row.phase).to_string())),
            ("scope", Json::Str(scope_name(row.scope).to_string())),
            ("table_index", Json::Int(i64::from(row.table_index))),
        ]));
    }
    let mut shipments = Vec::new();
    for row in &model.shipments {
        shipments.push(obj([
            ("kva", Json::Str(row.kva.clone())),
            ("phase", Json::Str(phase_name(row.phase).to_string())),
            (
                "units",
                match row.units {
                    Some(units) => Json::Int(units),
                    None => Json::Null,
                },
            ),
        ]));
    }
    let mut eia = Vec::new();
    for year in &model.eia {
        let grid = year.total_disposition_thousand_mwh - year.direct_use_thousand_mwh;
        let rate = div_round_half_up(
            i128::from(year.losses_unaccounted_thousand_mwh) * 100_000,
            i128::from(grid),
        );
        eia.push(obj([
            (
                "direct_use_thousand_mwh",
                Json::Int(year.direct_use_thousand_mwh),
            ),
            (
                "losses_unaccounted_thousand_mwh",
                Json::Int(year.losses_unaccounted_thousand_mwh),
            ),
            (
                "loss_rate_percent",
                Json::Str(format_thousandths(rate as i32)),
            ),
            (
                "total_disposition_thousand_mwh",
                Json::Int(year.total_disposition_thousand_mwh),
            ),
            ("year", Json::Int(i64::from(year.year))),
        ]));
    }
    let mut design_lines = Vec::new();
    for line in &model.design_lines {
        let mut levels = Vec::new();
        for level in model.levels.iter().filter(|level| level.id == line.id) {
            levels.push(Json::Str(format_hundredths(level.efficiency_hundredths)));
        }
        design_lines.push(obj([
            ("bil_kv", Json::Int(i64::from(line.bil_kv))),
            ("efficiency_levels", Json::Arr(levels)),
            ("frequency_hz", Json::Int(i64::from(line.frequency_hz))),
            ("id", Json::Str(line.id.clone())),
            ("kva", Json::Str(line.kva.clone())),
            ("phase", Json::Str(phase_name(line.phase).to_string())),
            ("primary_marking", Json::Str(line.primary_marking.clone())),
            (
                "secondary_marking",
                Json::Str(line.secondary_marking.clone()),
            ),
            (
                "tank",
                if line.tank.is_empty() {
                    Json::Null
                } else {
                    Json::Str(line.tank.clone())
                },
            ),
        ]));
    }
    let mut sources = Vec::new();
    for source in &model.sources {
        sources.push(obj([
            ("bytes", Json::Int(source.bytes as i64)),
            ("id", Json::Str(source.id.clone())),
            ("licence", Json::Str(source.licence.clone())),
            ("retrieved", Json::Str(source.retrieved.clone())),
            ("sha256", Json::Str(source.sha256.clone())),
            ("title", Json::Str(source.title.clone())),
            ("url", Json::Str(source.url.clone())),
        ]));
    }
    let body = obj([
        (
            "counts",
            obj([
                ("design_line_levels", Json::Int(model.levels.len() as i64)),
                ("design_lines", Json::Int(model.design_lines.len() as i64)),
                ("eia_rows", Json::Int(model.eia.len() as i64)),
                (
                    "shipment_numeric_rows",
                    Json::Int(
                        model
                            .shipments
                            .iter()
                            .filter(|row| row.units.is_some())
                            .count() as i64,
                    ),
                ),
                ("shipment_rows", Json::Int(model.shipments.len() as i64)),
                (
                    "shipment_unreported_rows",
                    Json::Int(
                        model
                            .shipments
                            .iter()
                            .filter(|row| row.units.is_none())
                            .count() as i64,
                    ),
                ),
                ("standard_rows", Json::Int(model.standards.len() as i64)),
            ]),
        ),
        ("design_lines", Json::Arr(design_lines)),
        ("eia", Json::Arr(eia)),
        (
            "finding",
            obj([
                (
                    "design_line_dip",
                    obj([
                        ("from", Json::Str(format_hundredths(found.design_dip_from))),
                        ("id", Json::Str(found.design_dip_id.clone())),
                        ("to", Json::Str(format_hundredths(found.design_dip_to))),
                    ]),
                ),
                (
                    "drop_percentage_points",
                    Json::Str(format_hundredths(found.drop_hundredths)),
                ),
                (
                    "eia_latest_losses_thousand_mwh",
                    Json::Int(found.eia_latest_losses),
                ),
                (
                    "eia_latest_rate_percent",
                    Json::Str(format_thousandths(found.eia_latest_thousandths)),
                ),
                (
                    "eia_latest_year",
                    Json::Int(i64::from(found.eia_latest_year)),
                ),
                (
                    "eia_low_rate_percent",
                    Json::Str(format_thousandths(found.eia_low_thousandths)),
                ),
                ("eia_low_year", Json::Int(i64::from(found.eia_low_year))),
                ("headline", Json::Str(found.headline.clone())),
                ("in_force_as_of", Json::Str(format_ymd(REVIEW_DATE))),
                (
                    "in_force_larger_efficiency",
                    Json::Str(format_hundredths(found.in_force_larger)),
                ),
                (
                    "in_force_smaller_efficiency",
                    Json::Str(format_hundredths(found.in_force_smaller)),
                ),
                (
                    "larger_efficiency",
                    Json::Str(format_hundredths(found.larger_hundredths)),
                ),
                ("larger_kva", Json::Str(found.larger_kva.clone())),
                ("larger_shipments_2009", Json::Int(found.shipments_larger)),
                ("load_percent", Json::Int(50)),
                ("plurality_base_units", Json::Int(found.plurality_base)),
                ("plurality_kva", Json::Str(found.plurality_kva.clone())),
                (
                    "plurality_share_percent",
                    Json::Str(format_thousandths(found.plurality_thousandths)),
                ),
                ("plurality_units", Json::Int(found.plurality_units)),
                (
                    "smaller_efficiency",
                    Json::Str(format_hundredths(found.smaller_hundredths)),
                ),
                ("smaller_kva", Json::Str(found.smaller_kva.clone())),
                ("smaller_shipments_2009", Json::Int(found.shipments_smaller)),
            ]),
        ),
        ("review_date", Json::Str(format_ymd(REVIEW_DATE))),
        ("schema", Json::Str(SCHEMA.to_string())),
        ("shipments", Json::Arr(shipments)),
        ("sources", Json::Arr(sources)),
        ("standards", Json::Arr(standards)),
    ]);
    Ok(body.to_string())
}

pub fn screen_json(result: &Screen, declared: Option<i32>) -> String {
    let decision = match (result.code, result.floor.as_ref(), declared) {
        (0, Some(floor), Some(value)) if meets(floor, value) => "meets_published_floor",
        (0, Some(_), Some(_)) => "below_published_floor",
        (0, Some(_), None) => "floor_only",
        (-2, _, _) => "no_floor_on_date",
        (-3, _, _) => "below_published_range",
        (-4, _, _) => "above_published_range",
        (-5, _, _) => "bil_required",
        _ => "unusable_input",
    };
    let floor_text = result.floor.as_ref().map(format_ratio).unwrap_or_default();
    obj([
        ("decision", Json::Str(decision.to_string())),
        (
            "efficiency",
            if floor_text.is_empty() {
                Json::Null
            } else {
                Json::Str(floor_text)
            },
        ),
        ("interpolated", Json::Bool(result.interpolated)),
        ("load_percent", Json::Int(i64::from(result.load_percent))),
        (
            "loss_watts",
            match result.loss_milliwatts {
                Some(value) => Json::Str(format_watts(value)),
                None => Json::Null,
            },
        ),
        ("note", Json::Str(result.note.to_string())),
        ("schema", Json::Str("repower-screen.v2".to_string())),
    ])
    .to_string()
}

fn parse_standards(text: &str) -> Result<Vec<Standard>, &'static str> {
    let rows = records(
        text,
        &[
            "table_index",
            "class",
            "scope",
            "effective_start",
            "effective_end",
            "load_percent",
            "phase",
            "bil",
            "kva",
            "efficiency_hundredths",
        ],
    )?;
    let mut out = Vec::new();
    for row in rows {
        let class_name = match row[1].as_str() {
            "low-voltage-dry-type" => "low-voltage-dry-type",
            "liquid-immersed" => "liquid-immersed",
            "medium-voltage-dry-type" => "medium-voltage-dry-type",
            _ => return Err("unknown equipment class"),
        };
        let class_code = match class_name {
            "low-voltage-dry-type" => 1,
            "liquid-immersed" => 2,
            "medium-voltage-dry-type" => 3,
            _ => return Err("unknown equipment class"),
        };
        let scope = match row[2].as_str() {
            "all" => Scope::All,
            "non-submersible" => Scope::NonSubmersible,
            "submersible-only" => Scope::SubmersibleOnly,
            "not-applicable" => Scope::NotApplicable,
            _ => return Err("unknown scope"),
        };
        let load_percent: u8 = parse_u8(&row[5])?;
        if load_percent != 35 && load_percent != 50 {
            return Err("unexpected load percent");
        }
        let phase = parse_phase(&row[6])?;
        let bil = match row[7].as_str() {
            "" => 0,
            "20-45" => 1,
            "46-95" => 2,
            "ge-96" => 3,
            _ => return Err("unknown BIL"),
        };
        let efficiency_hundredths = parse_i32(&row[9])?;
        if !(9000..=10000).contains(&efficiency_hundredths) {
            return Err("efficiency outside bound");
        }
        let record = Standard {
            table_index: parse_u8(&row[0])?,
            class_name,
            class_code,
            scope,
            start: parse_ymd(&row[3])?,
            end: if row[4].is_empty() {
                None
            } else {
                Some(parse_ymd(&row[4])?)
            },
            load_percent,
            phase,
            bil,
            kva_milli: parse_kva(&row[8])?,
            kva: row[8].clone(),
            efficiency_hundredths,
        };
        if out.iter().any(|prior: &Standard| {
            prior.table_index == record.table_index
                && prior.phase == record.phase
                && prior.bil == record.bil
                && prior.kva_milli == record.kva_milli
        }) {
            return Err("duplicate standard cell");
        }
        out.push(record);
    }
    Ok(out)
}

fn parse_shipments(text: &str) -> Result<Vec<Shipment>, &'static str> {
    let rows = records(text, &["phase", "kva", "units"])?;
    let mut out = Vec::new();
    for row in rows {
        let units = if row[2].is_empty() {
            None
        } else {
            Some(parse_i64(&row[2])?)
        };
        out.push(Shipment {
            phase: parse_phase(&row[0])?,
            kva_milli: parse_kva(&row[1])?,
            kva: row[1].clone(),
            units,
        });
    }
    Ok(out)
}

fn parse_design_lines(text: &str) -> Result<Vec<DesignLine>, &'static str> {
    let rows = records(
        text,
        &[
            "id",
            "kva",
            "phase",
            "frequency_hz",
            "primary_marking",
            "secondary_marking",
            "bil_kv",
            "tank",
        ],
    )?;
    let mut out = Vec::new();
    for row in rows {
        if !row[0].starts_with("DOE-DL") {
            return Err("unexpected design-line id");
        }
        out.push(DesignLine {
            id: row[0].clone(),
            kva_milli: parse_kva(&row[1])?,
            kva: row[1].clone(),
            phase: parse_phase(&row[2])?,
            frequency_hz: parse_u16(&row[3])?,
            primary_marking: row[4].clone(),
            secondary_marking: row[5].clone(),
            bil_kv: parse_u16(&row[6])?,
            tank: row[7].clone(),
        });
    }
    Ok(out)
}

fn parse_levels(text: &str) -> Result<Vec<Level>, &'static str> {
    let rows = records(text, &["id", "level_index", "efficiency_hundredths"])?;
    let mut out = Vec::new();
    for row in rows {
        out.push(Level {
            id: row[0].clone(),
            level_index: parse_u8(&row[1])?,
            efficiency_hundredths: parse_i32(&row[2])?,
        });
    }
    Ok(out)
}

fn parse_eia(text: &str) -> Result<Vec<EiaYear>, &'static str> {
    let table = parse_csv(text)?;
    if table.len() < 2 {
        return Err("EIA table is empty");
    }
    let header = &table[0];
    let year_at = column(header, "year")?;
    let loss_at = column(header, "losses_unaccounted_thousand_mwh")?;
    let direct_at = column(header, "direct_use_thousand_mwh")?;
    let disp_at = column(header, "total_disposition_thousand_mwh")?;
    let supply_at = column(header, "total_supply_thousand_mwh")?;
    let mut out = Vec::new();
    for row in table.iter().skip(1) {
        out.push(EiaYear {
            year: parse_i32(&row[year_at])?,
            losses_unaccounted_thousand_mwh: parse_i64(&row[loss_at])?,
            direct_use_thousand_mwh: parse_i64(&row[direct_at])?,
            total_disposition_thousand_mwh: parse_i64(&row[disp_at])?,
            total_supply_thousand_mwh: parse_i64(&row[supply_at])?,
        });
    }
    Ok(out)
}

fn parse_sources(text: &str) -> Result<Vec<Source>, &'static str> {
    let rows = records(
        text,
        &[
            "id",
            "sha256",
            "bytes",
            "retrieved",
            "url",
            "licence",
            "title",
        ],
    )?;
    let mut out = Vec::new();
    for row in rows {
        if row[1].len() != 64 || !row[1].chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err("source hash is not sha256");
        }
        out.push(Source {
            id: row[0].clone(),
            sha256: row[1].clone(),
            bytes: parse_i64(&row[2])? as u64,
            retrieved: row[3].clone(),
            url: row[4].clone(),
            licence: row[5].clone(),
            title: row[6].clone(),
        });
    }
    Ok(out)
}

fn records(text: &str, expected: &[&str]) -> Result<Vec<Vec<String>>, &'static str> {
    let table = parse_csv(text)?;
    if table.is_empty() || table[0].iter().map(String::as_str).collect::<Vec<_>>() != expected {
        return Err("unexpected csv header");
    }
    let width = expected.len();
    let mut rows = Vec::new();
    for row in table.into_iter().skip(1) {
        if row.len() != width {
            return Err("unexpected csv width");
        }
        rows.push(row);
    }
    Ok(rows)
}

fn column(header: &[String], name: &str) -> Result<usize, &'static str> {
    header
        .iter()
        .position(|item| item == name)
        .ok_or("missing column")
}

fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, &'static str> {
    if text.len() > MAX_CSV_BYTES {
        return Err("csv exceeds bound");
    }
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' {
            if !field.is_empty() {
                return Err("quote starts mid-field");
            }
            quoted = true;
        } else if ch == ',' {
            row.push(std::mem::take(&mut field));
        } else if ch == '\n' {
            row.push(std::mem::take(&mut field));
            if rows.len() == MAX_ROWS {
                return Err("too many csv rows");
            }
            if row.iter().any(|item| !item.is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else if ch != '\r' {
            field.push(ch);
        }
    }
    if quoted {
        return Err("unterminated quote");
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|item| !item.is_empty()) {
            rows.push(row);
        }
    }
    Ok(rows)
}

fn parse_phase(value: &str) -> Result<u8, &'static str> {
    match value {
        "single" => Ok(1),
        "three" => Ok(3),
        _ => Err("unknown phase"),
    }
}

fn parse_kva(value: &str) -> Result<i32, &'static str> {
    let (whole, frac) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || whole.len() > 5
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || frac.len() > 3
        || !frac.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("invalid kVA");
    }
    let scale = 10i32.pow(3 - frac.len() as u32);
    let frac_milli = if frac.is_empty() {
        0
    } else {
        frac.parse::<i32>().map_err(|_| "invalid kVA")? * scale
    };
    let milli = whole
        .parse::<i32>()
        .map_err(|_| "invalid kVA")?
        .checked_mul(1000)
        .ok_or("invalid kVA")?
        .checked_add(frac_milli)
        .ok_or("invalid kVA")?;
    if milli <= 0 {
        return Err("invalid kVA");
    }
    Ok(milli)
}

fn parse_ymd(value: &str) -> Result<i32, &'static str> {
    if value.len() != 10
        || value.as_bytes().get(4) != Some(&b'-')
        || value.as_bytes().get(7) != Some(&b'-')
    {
        return Err("invalid date");
    }
    let year = parse_i32(&value[0..4])?;
    let month = parse_i32(&value[5..7])?;
    let day = parse_i32(&value[8..10])?;
    let packed = year * 10_000 + month * 100 + day;
    if !valid_ymd(packed) {
        return Err("invalid date");
    }
    Ok(packed)
}

fn valid_ymd(packed: i32) -> bool {
    let year = packed / 10_000;
    let month = (packed / 100) % 100;
    let day = packed % 100;
    let max = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year % 400 == 0 || year % 4 == 0 && year % 100 != 0 {
                29
            } else {
                28
            }
        }
        _ => return false,
    };
    (1900..=2100).contains(&year) && (1..=max).contains(&day)
}

fn parse_u8(value: &str) -> Result<u8, &'static str> {
    parse_i32(value)?
        .try_into()
        .map_err(|_| "integer out of range")
}

fn parse_u16(value: &str) -> Result<u16, &'static str> {
    parse_i32(value)?
        .try_into()
        .map_err(|_| "integer out of range")
}

fn parse_i32(value: &str) -> Result<i32, &'static str> {
    if value.is_empty() || value.len() > 11 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("invalid integer");
    }
    value.parse::<i32>().map_err(|_| "invalid integer")
}

fn parse_i64(value: &str) -> Result<i64, &'static str> {
    if value.is_empty() || value.len() > 18 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("invalid integer");
    }
    value.parse::<i64>().map_err(|_| "invalid integer")
}

fn reduce(mut num: i128, mut den: i128) -> Ratio {
    if den < 0 {
        num = -num;
        den = -den;
    }
    let divisor = gcd(num.abs(), den);
    Ratio {
        num: num / divisor,
        den: den / divisor,
    }
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    a
}

fn div_round_half_up(num: i128, den: i128) -> i128 {
    let quotient = num / den;
    let remainder = num % den;
    if remainder * 2 >= den {
        quotient + 1
    } else {
        quotient
    }
}

pub fn format_hundredths(value: i32) -> String {
    format!("{:02}.{:02}", value / 100, value % 100)
}

pub fn format_thousandths(value: i32) -> String {
    format!("{}.{:03}", value / 1000, value % 1000)
}

pub fn format_watts(milliwatts: i64) -> String {
    format!("{}.{:03}", milliwatts / 1000, milliwatts % 1000)
}

fn format_int(value: i64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_ymd(packed: i32) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        packed / 10_000,
        (packed / 100) % 100,
        packed % 100
    )
}

fn format_ratio(ratio: &Ratio) -> String {
    if ratio.den == 1 {
        format_hundredths(ratio.num as i32)
    } else {
        let scaled = div_round_half_up(ratio.num * 100, ratio.den);
        format!("{:02}.{:04}", scaled / 10_000, scaled % 10_000)
    }
}

fn phase_name(phase: u8) -> &'static str {
    if phase == 3 {
        "three"
    } else {
        "single"
    }
}

fn scope_name(scope: Scope) -> &'static str {
    match scope {
        Scope::All => "all",
        Scope::NonSubmersible => "non-submersible",
        Scope::SubmersibleOnly => "submersible-only",
        Scope::NotApplicable => "not-applicable",
    }
}

fn bil_name(bil: i32) -> &'static str {
    match bil {
        1 => "20-45",
        2 => "46-95",
        3 => "ge-96",
        _ => "",
    }
}

enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

fn obj<const N: usize>(fields: [(&'static str, Json); N]) -> Json {
    let mut fields = fields.into_iter().collect::<Vec<_>>();
    fields.sort_by(|left, right| left.0.cmp(right.0));
    Json::Obj(fields)
}

impl Json {
    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Int(value) => out.push_str(&value.to_string()),
            Json::Str(value) => write_string(out, value),
            Json::Arr(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Obj(fields) => {
                out.push('{');
                for (index, (key, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    write_string(out, key);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        formatter.write_str(&out)
    }
}

fn write_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if other.is_control() => out.push_str(&format!("\\u{:04x}", other as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn wasm_model() -> Model {
    published()
}

fn wasm_screen(
    class_code: i32,
    submersible: i32,
    phase: i32,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
) -> Screen {
    if phase != 1 && phase != 3 {
        return fail(-1, "bad phase");
    }
    screen(
        &wasm_model(),
        class_code,
        submersible == 1,
        phase as u8,
        bil,
        ymd,
        kva_milli,
    )
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn standard_rows() -> i32 {
    wasm_model().standards.len() as i32
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn floor_num(
    class_code: i32,
    submersible: i32,
    phase: i32,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
) -> i64 {
    match wasm_screen(class_code, submersible, phase, bil, ymd, kva_milli).floor {
        Some(ratio) => ratio.num as i64,
        None => 0,
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn floor_den(
    class_code: i32,
    submersible: i32,
    phase: i32,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
) -> i64 {
    let result = wasm_screen(class_code, submersible, phase, bil, ymd, kva_milli);
    match result.floor {
        Some(ratio) => ratio.den as i64,
        None => i64::from(result.code),
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn loss_milliwatts_export(
    class_code: i32,
    submersible: i32,
    phase: i32,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
) -> i64 {
    let result = wasm_screen(class_code, submersible, phase, bil, ymd, kva_milli);
    result.loss_milliwatts.unwrap_or(i64::from(result.code))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn compare_declared(
    class_code: i32,
    submersible: i32,
    phase: i32,
    bil: i32,
    ymd: i32,
    kva_milli: i32,
    declared: i32,
) -> i32 {
    let result = wasm_screen(class_code, submersible, phase, bil, ymd, kva_milli);
    match (result.code, result.floor, declared) {
        (0, Some(_), 0) => 2,
        (0, Some(floor), value) if value > 0 && meets(&floor, value) => 1,
        (0, Some(_), value) if value > 0 => 0,
        (code, _, _) => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        published()
    }

    #[test]
    fn pinned_counts_and_spot_cells() {
        let model = model();
        assert_eq!(model.standards.len(), 380);
        assert_eq!(model.eia.len(), 11);
        assert_eq!(model.design_lines.len(), 5);
        assert_eq!(model.levels.len(), 38);
        assert_eq!(model.shipments.len(), 27);
        assert_eq!(
            model
                .shipments
                .iter()
                .filter(|row| row.units.is_some())
                .count(),
            24
        );
        let cell = |kva: &str, table: u8| {
            model
                .standards
                .iter()
                .find(|row| {
                    row.table_index == table && row.phase == 3 && row.bil == 0 && row.kva == kva
                })
                .unwrap()
                .efficiency_hundredths
        };
        assert_eq!(cell("300", 5), 9927);
        assert_eq!(cell("500", 5), 9935);
        assert_eq!(cell("300", 6), 9942);
        assert_eq!(cell("500", 6), 9938);
        assert_eq!(model.design_lines[0].primary_marking, "14400");
        assert_eq!(model.design_lines[0].secondary_marking, "240/120");
        assert_eq!(
            model.eia.last().unwrap().losses_unaccounted_thousand_mwh,
            221419
        );
    }

    #[test]
    fn submersible_2029_floor_matches_the_2016_liquid_floor() {
        let model = model();
        let old: Vec<_> = model
            .standards
            .iter()
            .filter(|row| row.table_index == 5)
            .map(|row| (row.phase, row.kva_milli, row.efficiency_hundredths))
            .collect();
        let kept: Vec<_> = model
            .standards
            .iter()
            .filter(|row| row.table_index == 7)
            .map(|row| (row.phase, row.kva_milli, row.efficiency_hundredths))
            .collect();
        assert_eq!(old, kept);
        assert!(!old.is_empty());
    }

    #[test]
    fn finding_is_the_2029_reversal_with_shipment_counts() {
        let found = finding(&model()).unwrap();
        assert_eq!(found.class_name, "liquid-immersed");
        assert_eq!(found.phase, 3);
        assert_eq!(found.smaller_kva, "300");
        assert_eq!(found.larger_kva, "500");
        assert_eq!(found.smaller_hundredths, 9942);
        assert_eq!(found.larger_hundredths, 9938);
        assert_eq!(found.drop_hundredths, 4);
        assert_eq!(found.in_force_smaller, 9927);
        assert_eq!(found.in_force_larger, 9935);
        assert_eq!(found.shipments_smaller, 7340);
        assert_eq!(found.shipments_larger, 6650);
        assert_eq!(found.plurality_kva, "25");
        assert_eq!(found.plurality_units, 243583);
        assert_eq!(found.plurality_base, 683726);
        assert_eq!(found.plurality_thousandths, 35626);
        assert_eq!(found.eia_low_year, 2023);
        assert_eq!(found.eia_low_thousandths, 4675);
        assert_eq!(found.eia_latest_year, 2025);
        assert_eq!(found.eia_latest_thousandths, 5127);
        assert!(found.headline.contains("99.38%"));
        assert!(found.headline.contains("99.42%"));
        assert!(found.headline.contains("6,650"));
        assert!(found.headline.contains("7,340"));
        assert_eq!(found.design_dip_id, "DOE-DL3");
        assert_eq!((found.design_dip_from, found.design_dip_to), (9950, 9948));
    }

    #[test]
    fn interpolation_identity_and_date_boundary() {
        let model = model();
        let between = screen(&model, 2, false, 3, 0, 20290423, 400_000);
        assert_eq!(between.floor, Some(Ratio { num: 9940, den: 1 }));
        assert!(between.interpolated);
        let low = screen(&model, 2, false, 3, 0, 20290423, 12_000);
        assert_eq!(low.code, -3);
        let partial = screen(&model, 2, false, 1, 0, 20290423, 12_000);
        assert_eq!(partial.floor, Some(Ratio { num: 49407, den: 5 }));
        assert!(partial.interpolated);
        assert!(meets(&partial.floor.clone().unwrap(), 988140));
        assert!(!meets(&partial.floor.unwrap(), 988139));
        let before = screen(&model, 2, false, 3, 0, 20290422, 500_000);
        let on_day = screen(&model, 2, false, 3, 0, 20290423, 500_000);
        assert_eq!(before.floor.unwrap().num, 9935);
        assert_eq!(on_day.floor.unwrap().num, 9938);
        assert_eq!(screen(&model, 2, false, 3, 0, 20290423, 9_000).code, -3);
        assert_eq!(screen(&model, 2, false, 3, 0, 20290423, 5_001_000).code, -4);
        assert_eq!(screen(&model, 3, false, 3, 0, 20290423, 500_000).code, -5);
        assert!(meets(&on_day.floor.unwrap(), 993800));
        assert!(!meets(&on_day.floor.unwrap(), 993799));
    }

    #[test]
    fn loss_round_trip_matches_the_definition() {
        let model = model();
        let result = screen(&model, 2, false, 3, 0, 20290423, 500_000)
            .loss_milliwatts
            .unwrap();
        assert_eq!(result, 1_559_670);
        let smaller = screen(&model, 2, false, 3, 0, 20290423, 300_000)
            .loss_milliwatts
            .unwrap();
        assert_eq!(smaller, 875_075);
        for row in &model.standards {
            let floor = Ratio {
                num: i128::from(row.efficiency_hundredths),
                den: 1,
            };
            let loss = loss_milliwatts(row.kva_milli, row.load_percent, &floor);
            assert!(loss > 0);
        }
    }

    #[test]
    fn exports_match_the_library_and_catalog_is_stable() {
        assert_eq!(standard_rows(), 380);
        assert_eq!(floor_num(2, 0, 3, 0, 20290423, 500_000), 9938);
        assert_eq!(floor_den(2, 0, 3, 0, 20290423, 500_000), 1);
        assert_eq!(
            loss_milliwatts_export(2, 0, 3, 0, 20290423, 500_000),
            1_559_670
        );
        assert_eq!(compare_declared(2, 0, 3, 0, 20290423, 500_000, 993800), 1);
        assert_eq!(compare_declared(2, 0, 3, 0, 20290423, 500_000, 993799), 0);
        let model = model();
        let json = catalog_json(&model).unwrap();
        assert_eq!(json, catalog_json(&model).unwrap());
        assert!(json.contains("\"standard_rows\":380"));
        assert!(json.contains("99.38"));
        assert!(load_tables("x", "", "", "", "", "").is_err());
    }
}
