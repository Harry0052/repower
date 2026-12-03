#![forbid(unsafe_code)]

use repower::{compare, read_references, PUBLIC_SOURCE};

fn run() -> Result<(), &'static str> {
    let mut args = std::env::args().skip(1);
    let a = args.next().ok_or("usage: repower DOE-DL1 DOE-DL3")?;
    let b = args.next().ok_or("usage: repower DOE-DL1 DOE-DL3")?;
    if args.next().is_some() {
        return Err("too many arguments");
    }
    let data = read_references(include_str!("../dist/reference.csv"))?;
    let a = data.iter().find(|r| r.id == a.as_str()).ok_or("unknown reference")?;
    let b = data.iter().find(|r| r.id == b.as_str()).ok_or("unknown reference")?;
    let result = compare(a, b);
    let differences = result.differences.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(",");
    println!("{{\"schema\":\"repower-reference.v1\",\"record\":\"{}\",\"profile\":\"{}\",\"status\":\"{}\",\"differences\":[{}],\"source\":\"{}\"}}", a.id, b.id, result.review_status, differences, PUBLIC_SOURCE);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(2);
    }
}
