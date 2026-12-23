//! Excel number format codes: numbers, percentages, dates, times and durations.

use crate::xlsx::excel_date_parts;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
];

#[derive(Debug, PartialEq)]
enum Token {
    Literal(String),
    /// Run of `0 # ? , .`
    Digits(String),
    Percent,
    /// Letter (`y m d h s`) and run length.
    Date(char, usize),
    /// `[h]`, `[m]`, `[s]`: letter and minimum digits.
    Elapsed(char, usize),
    AmPm,
}

/// Format code of a built-in format that the XLSX file refers to by id only.
pub(crate) fn builtin_code(id: usize) -> Option<&'static str> {
    Some(match id {
        1 => "0",
        2 => "0.00",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yyyy h:mm",
        37 | 38 => "#,##0;(#,##0)",
        39 | 40 => "#,##0.00;(#,##0.00)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        _ => return None,
    })
}

pub(crate) fn is_date_code(code: &str) -> bool {
    sections(code)
        .iter()
        .filter_map(|section| tokenize(section))
        .flatten()
        .any(|token| matches!(token, Token::Date(..) | Token::Elapsed(..)))
}

/// `None` for codes this module does not support (fractions, exponents,
/// conditions, digit masks); the caller then falls back to `General`.
pub(crate) fn format_code(value: f64, code: &str) -> Option<String> {
    let mut sections = sections(code);
    if sections.len() > 1 && sections.last().is_some_and(|section| section.contains('@')) {
        sections.pop();
    }
    let (section, value, sign) = match sections.len() {
        2.. if value < 0.0 => (sections[1], -value, ""),
        3.. if value == 0.0 => (sections[2], value, ""),
        _ if value < 0.0 => (sections[0], -value, "-"),
        _ => (*sections.first()?, value, ""),
    };
    let tokens = tokenize(section)?;
    let text = if tokens
        .iter()
        .any(|token| matches!(token, Token::Date(..) | Token::Elapsed(..)))
    {
        format_date(value, &tokens)?
    } else {
        format_number(value, &tokens)?
    };
    Some(format!("{sign}{text}"))
}

fn sections(code: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0;
    let (mut quoted, mut escaped) = (false, false);
    for (index, ch) in code.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' | '_' | '*' if !quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                result.push(&code[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    result.push(&code[start..]);
    result
}

fn tokenize(section: &str) -> Option<Vec<Token>> {
    if section.trim().eq_ignore_ascii_case("general") {
        return None;
    }
    let mut tokens = Vec::new();
    let chars = section.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        index += 1;
        match ch {
            '"' => {
                let end = index + chars[index..].iter().position(|ch| *ch == '"')?;
                tokens.push(Token::Literal(chars[index..end].iter().collect()));
                index = end + 1;
            }
            '\\' => {
                tokens.push(Token::Literal(chars.get(index)?.to_string()));
                index += 1;
            }
            '_' => {
                tokens.push(Token::Literal(" ".to_owned()));
                index += 1;
            }
            '*' => index += 1,
            '[' => {
                let end = index + chars[index..].iter().position(|ch| *ch == ']')?;
                let inner = chars[index..end].iter().collect::<String>();
                index = end + 1;
                let lower = inner.to_ascii_lowercase();
                let first = lower.chars().next()?;
                if matches!(first, 'h' | 'm' | 's') && lower.chars().all(|ch| ch == first) {
                    tokens.push(Token::Elapsed(first, lower.len()));
                } else if let Some(currency) = inner.strip_prefix('$') {
                    let symbol = currency.split('-').next().unwrap_or_default();
                    tokens.push(Token::Literal(symbol.to_owned()));
                } else if matches!(first, '<' | '>' | '=') {
                    return None;
                }
                // Anything else is a colour such as [Red].
            }
            '0' | '#' | '?' | '.' | ',' => match tokens.last_mut() {
                Some(Token::Digits(digits)) => digits.push(ch),
                _ if matches!(ch, '.' | ',') => tokens.push(Token::Literal(ch.to_string())),
                _ => tokens.push(Token::Digits(ch.to_string())),
            },
            '%' => tokens.push(Token::Percent),
            '@' => return None,
            'A' | 'a' => {
                let rest = chars[index - 1..].iter().take(5).collect::<String>();
                if !rest.eq_ignore_ascii_case("am/pm") {
                    return None;
                }
                tokens.push(Token::AmPm);
                index += 4;
            }
            'y' | 'm' | 'd' | 'h' | 's' | 'Y' | 'M' | 'D' | 'H' | 'S' => {
                let letter = ch.to_ascii_lowercase();
                let mut count = 1;
                while chars
                    .get(index)
                    .is_some_and(|ch| ch.to_ascii_lowercase() == letter)
                {
                    count += 1;
                    index += 1;
                }
                tokens.push(Token::Date(letter, count));
            }
            ch if ch.is_ascii_alphabetic() => return None,
            ch => tokens.push(Token::Literal(ch.to_string())),
        }
    }
    Some(tokens)
}

fn format_number(value: f64, tokens: &[Token]) -> Option<String> {
    let mut patterns = tokens.iter().filter_map(|token| match token {
        Token::Digits(digits) => Some(digits.as_str()),
        _ => None,
    });
    let pattern = patterns.next();
    if patterns.next().is_some() || tokens.contains(&Token::AmPm) {
        return None;
    }
    let mut scaled = value;
    for token in tokens {
        if *token == Token::Percent {
            scaled *= 100.0;
        }
    }
    let mut result = String::new();
    for token in tokens {
        match token {
            Token::Literal(text) => result.push_str(text),
            Token::Percent => result.push('%'),
            _ => result.push_str(&format_digits(scaled, pattern?)?),
        }
    }
    Some(result)
}

fn format_digits(value: f64, pattern: &str) -> Option<String> {
    let (integer, fraction) = pattern.split_once('.').unwrap_or((pattern, ""));
    if fraction.contains('.') {
        return None;
    }
    // Commas after the last digit divide by 1000 each.
    let last = if pattern.contains('.') {
        fraction
    } else {
        integer
    };
    let trailing = last.len() - last.trim_end_matches(',').len();
    let thousands = integer.trim_end_matches(',').contains(',');
    let decimals = fraction.chars().filter(|ch| *ch != ',').count();
    let optional = fraction
        .trim_end_matches(',')
        .chars()
        .rev()
        .take_while(|ch| *ch == '#')
        .count();
    let min_integer = integer.chars().filter(|ch| *ch == '0').count();

    let factor = 10_f64.powi(i32::try_from(decimals).ok()?);
    let scaled = value / 1000_f64.powi(i32::try_from(trailing).ok()?) * factor;
    // Excel rounds the 15 digits it shows, so 2.675 becomes 2.68.
    let rounded = (scaled * (1.0 + 1e-15)).round() / factor;
    let text = format!("{rounded:.decimals$}");
    let (whole, mut part) = text.split_once('.').unwrap_or((&text, ""));
    for _ in 0..optional {
        part = part.strip_suffix('0').unwrap_or(part);
    }
    let whole = if min_integer == 0 {
        whole.trim_start_matches('0')
    } else {
        whole
    };
    let whole = format!("{whole:0>min_integer$}");
    let mut result = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if thousands && index > 0 && (whole.len() - index) % 3 == 0 {
            result.push(',');
        }
        result.push(ch);
    }
    if pattern.contains('.') {
        result.push('.');
        result.push_str(part);
    }
    Some(result)
}

fn format_date(value: f64, tokens: &[Token]) -> Option<String> {
    let total_seconds = (value * 86_400.0).round() as i64;
    let serial = total_seconds.div_euclid(86_400);
    let seconds = total_seconds.rem_euclid(86_400);
    let (year, month, day) = excel_date_parts(serial as f64);
    let hour = seconds / 3600;
    let twelve_hours = tokens.contains(&Token::AmPm);
    let mut result = String::new();
    for (index, token) in tokens.iter().enumerate() {
        let is_field = |token: &&Token| matches!(token, Token::Date(..) | Token::Elapsed(..));
        let (number, width) = match token {
            Token::Literal(text) => {
                result.push_str(text);
                continue;
            }
            Token::AmPm => {
                result.push_str(if hour < 12 { "AM" } else { "PM" });
                continue;
            }
            Token::Elapsed('h', width) => (total_seconds / 3600, *width),
            Token::Elapsed('m', width) => (total_seconds / 60, *width),
            Token::Elapsed(_, width) => (total_seconds, *width),
            Token::Date('y', width) if *width <= 2 => (year % 100, 2),
            Token::Date('y', _) => (year, 4),
            Token::Date('d', width) if *width >= 3 => {
                let name = WEEKDAYS[serial.rem_euclid(7) as usize];
                result.push_str(if *width == 3 { &name[..3] } else { name });
                continue;
            }
            Token::Date('d', width) => (day, *width),
            Token::Date('h', width) if twelve_hours => ((hour + 11) % 12 + 1, *width),
            Token::Date('h', width) => (hour, *width),
            Token::Date('s', width) => (seconds % 60, *width),
            // `m` is minutes after an hour or before a second, else the month.
            Token::Date(_, width)
                if *width <= 2
                    && (matches!(
                        tokens[..index].iter().rev().find(is_field),
                        Some(Token::Date('h', _) | Token::Elapsed('h', _))
                    ) || tokens[index + 1..]
                        .iter()
                        .find(is_field)
                        .is_some_and(|next| matches!(next, Token::Date('s', _)))) =>
            {
                (seconds / 60 % 60, *width)
            }
            Token::Date(_, width) if *width >= 3 => {
                let name = MONTHS[usize::try_from(month - 1).ok()?];
                result.push_str(if *width == 3 { &name[..3] } else { name });
                continue;
            }
            Token::Date(_, width) => (month, *width),
            Token::Digits(_) | Token::Percent => return None,
        };
        result.push_str(&format!("{number:0>width$}"));
    }
    Some(result)
}
