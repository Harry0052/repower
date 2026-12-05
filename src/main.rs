#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use repower::{catalog_json, load_tables, published, screen, screen_json, SCHEMA};

fn main() -> ExitCode {
    if let Err(message) = run() {
        let _ = writeln!(io::stderr(), "{message}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("catalog") => {
            let path = args.next().unwrap_or_else(|| "dist/catalog.json".to_string());
            reject_extra(args)?;
            let json = catalog_json(&published()).map_err(str::to_string)?;
            fs::write(&path, format!("{json}\n")).map_err(|error| format!("could not write {path}: {error}"))?;
            Ok(())
        }
        Some("check") => {
            let path = args.next().unwrap_or_else(|| "dist/catalog.json".to_string());
            reject_extra(args)?;
            let fresh = format!("{}\n", catalog_json(&published()).map_err(str::to_string)?);
            let existing = fs::read_to_string(&path).map_err(|error| format!("could not read {path}: {error}"))?;
            if existing != fresh {
                return Err(format!("{path} does not match a fresh {SCHEMA} catalog"));
            }
            println!("catalog matches {path}");
            Ok(())
        }
        Some("screen") => screen_command(args),
        Some("tables") => {
            reject_extra(args)?;
            let model = published();
            println!(
                "standards {} shipments {} design lines {} levels {} eia years {}",
                model.standards.len(),
                model.shipments.len(),
                model.design_lines.len(),
                model.levels.len(),
                model.eia.len()
            );
            Ok(())
        }
        _ => Err("usage: repower catalog [path] | check [path] | tables | screen --class liquid --phase 3 --kva 500 --as-of 2029-04-23 [--efficiency 99.40] [--submersible] [--bil 20-45]".to_string()),
    }
}

fn screen_command(args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut class = None;
    let mut phase = None;
    let mut kva = None;
    let mut as_of = None;
    let mut efficiency = None;
    let mut submersible = false;
    let mut bil = 0;
    let mut tokens = args.peekable();
    while let Some(token) = tokens.next() {
        match token.as_str() {
            "--class" => class = Some(required(&mut tokens, "--class")?),
            "--phase" => phase = Some(required(&mut tokens, "--phase")?),
            "--kva" => kva = Some(required(&mut tokens, "--kva")?),
            "--as-of" => as_of = Some(required(&mut tokens, "--as-of")?),
            "--efficiency" => efficiency = Some(required(&mut tokens, "--efficiency")?),
            "--bil" => {
                bil = match required(&mut tokens, "--bil")?.as_str() {
                    "20-45" => 1,
                    "46-95" => 2,
                    "ge-96" => 3,
                    _ => return Err("bil must be 20-45, 46-95, or ge-96".to_string()),
                }
            }
            "--submersible" => submersible = true,
            other => return Err(format!("unknown screen argument {other}")),
        }
    }
    let class_code = match class.as_deref() {
        Some("liquid") => 2,
        Some("lv-dry") => 1,
        Some("mv-dry") => 3,
        _ => return Err("class must be liquid, lv-dry, or mv-dry".to_string()),
    };
    let phase = match phase.as_deref() {
        Some("1") | Some("single") => 1,
        Some("3") | Some("three") => 3,
        _ => return Err("phase must be 1 or 3".to_string()),
    };
    let kva = kva.ok_or("missing --kva")?;
    let as_of = as_of.ok_or("missing --as-of")?;
    let model = load_tables(
        include_str!("../data/standards.csv"),
        include_str!("../data/shipments.csv"),
        include_str!("../data/design_lines.csv"),
        include_str!("../data/design_line_levels.csv"),
        include_str!("../data/eia_disposition.csv"),
        include_str!("../data/sources.csv"),
    )
    .map_err(str::to_string)?;
    let kva_milli = parse_kva_arg(&kva)?;
    let ymd = parse_ymd_arg(&as_of)?;
    let declared = efficiency.as_deref().map(parse_efficiency).transpose()?;
    let result = screen(&model, class_code, submersible, phase, bil, ymd, kva_milli);
    println!("{}", screen_json(&result, declared));
    Ok(())
}

fn required(tokens: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    tokens
        .next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn reject_extra(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    if let Some(extra) = args.next() {
        Err(format!("unexpected argument {extra}"))
    } else {
        Ok(())
    }
}

fn parse_kva_arg(value: &str) -> Result<i32, String> {
    let (whole, frac) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || frac.len() > 3
        || !frac.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("kVA must be a positive number with at most 3 decimal places".to_string());
    }
    let scale = 10i32.pow(3 - frac.len() as u32);
    let frac_milli = if frac.is_empty() {
        0
    } else {
        frac.parse::<i32>().map_err(|_| "invalid kVA")? * scale
    };
    whole
        .parse::<i32>()
        .map_err(|_| "invalid kVA".to_string())?
        .checked_mul(1000)
        .and_then(|item| item.checked_add(frac_milli))
        .ok_or_else(|| "invalid kVA".to_string())
}

fn parse_ymd_arg(value: &str) -> Result<i32, String> {
    if value.len() != 10 {
        return Err("as-of must be YYYY-MM-DD".to_string());
    }
    let packed = format!("{}{}{}", &value[0..4], &value[5..7], &value[8..10]);
    packed
        .parse::<i32>()
        .map_err(|_| "as-of must be YYYY-MM-DD".to_string())
}

fn parse_efficiency(value: &str) -> Result<i32, String> {
    let (whole, frac) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || frac.len() > 4
        || !frac.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("efficiency must be a percent with at most 4 decimal places".to_string());
    }
    let scale = 10i32.pow(4 - frac.len() as u32);
    let frac_part = if frac.is_empty() {
        0
    } else {
        frac.parse::<i32>().map_err(|_| "invalid efficiency")? * scale
    };
    let whole = whole
        .parse::<i32>()
        .map_err(|_| "invalid efficiency".to_string())?;
    whole
        .checked_mul(10_000)
        .and_then(|item| item.checked_add(frac_part))
        .filter(|item| (1..=1_000_000).contains(item))
        .ok_or_else(|| "efficiency is outside 0 to 100".to_string())
}
