//! Compact amounts for the grid: 999, 1.2k, 34M, 9.2E (spec/format.json).

const UNITS: [char; 6] = ['k', 'M', 'G', 'T', 'P', 'E'];

/// At most 4 characters, always rounded down; `<= 0` is shown as `0`.
pub fn compact(n: i64) -> String {
    if n <= 0 {
        return "0".to_owned();
    }
    if n < 1000 {
        return n.to_string();
    }
    let mut base: i64 = 1000;
    let mut unit = 0;
    while unit < UNITS.len() - 1 && n / base >= 1000 {
        base *= 1000;
        unit += 1;
    }
    let whole = n / base;
    if whole < 10 {
        let tenth = (n / (base / 10)) % 10;
        return if tenth == 0 {
            format!("{whole}{}", UNITS[unit])
        } else {
            format!("{whole}.{tenth}{}", UNITS[unit])
        };
    }
    format!("{whole}{}", UNITS[unit])
}
