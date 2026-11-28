//! Pure-`std` YAML 1.2 subset parser (zero external dependencies).
//!
//! Supports indentation-based mappings & sequences, compact `- key: val` mapping items,
//! multi-line flow collections (`[...]` / `{...}`), literal (`|`) and folded (`>`) block
//! scalars, quoted/escaped strings, typed scalars (`null`, `bool`, `int`, `float`, hex),
//! comments (`#`), and document markers (`---` / `...`).
#![allow(dead_code)]

use std::fmt;

const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub enum YamlValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Sequence(Vec<YamlValue>),
    Mapping(Vec<(String, YamlValue)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YamlError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for YamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "YAML error at {}:{}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for YamlError {}

impl YamlValue {
    pub fn parse(src: &str) -> Result<Self, YamlError> {
        let cleaned = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        let lines = prepare_lines(cleaned)?;
        let mut idx = skip_blank_and_doc_start(&lines, 0);
        if idx >= lines.len() || lines[idx].raw_trimmed == "..." {
            return Ok(YamlValue::Null);
        }
        parse_block(&lines, &mut idx, 0, 0)
    }

    #[inline]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    #[inline]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    #[inline]
    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            Self::Int(n) => Some(n),
            Self::Float(f) if f.is_finite() && f.fract() == 0.0 => Some(f as i64),
            _ => None,
        }
    }

    #[inline]
    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Self::Int(n) => Some(n as f64),
            Self::Float(f) => Some(f),
            _ => None,
        }
    }

    #[inline]
    pub fn as_f32(&self) -> Option<f32> {
        self.as_f64().map(|v| v as f32)
    }

    #[inline]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_seq(&self) -> Option<&[YamlValue]> {
        match self {
            Self::Sequence(s) => Some(s.as_slice()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_map(&self) -> Option<&[(String, YamlValue)]> {
        match self {
            Self::Mapping(m) => Some(m.as_slice()),
            _ => None,
        }
    }

    #[inline]
    pub fn get(&self, key: &str) -> Option<&YamlValue> {
        match self {
            Self::Mapping(m) => m.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    #[inline]
    pub fn index(&self, idx: usize) -> Option<&YamlValue> {
        match self {
            Self::Sequence(s) => s.get(idx),
            _ => None,
        }
    }

    pub fn path(&self, dotted: &str) -> Option<&YamlValue> {
        let mut cur = self;
        for seg in dotted.split('.') {
            if seg.is_empty() {
                continue;
            }
            cur = cur.get(seg)?;
        }
        Some(cur)
    }
}

#[derive(Debug, Clone)]
struct Line {
    num: usize,
    indent: usize,
    /// Full line content after leading spaces and trailing `\r`/whitespace,
    /// preserving original columns only for raw block scalar extraction.
    raw_full: String,
    /// Content starting at `indent` with YAML comments stripped and trailing ws trimmed.
    text: String,
    raw_trimmed: String,
}

fn prepare_lines(src: &str) -> Result<Vec<Line>, YamlError> {
    let mut out = Vec::new();
    for (zero_idx, raw_line) in src.split('\n').enumerate() {
        let line_no = zero_idx + 1;
        let no_cr = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let mut indent = 0usize;
        for b in no_cr.bytes() {
            match b {
                b' ' => indent += 1,
                b'\t' => {
                    return Err(YamlError {
                        line: line_no,
                        col: indent + 1,
                        message: "tabs are not allowed in YAML indentation".into(),
                    });
                }
                _ => break,
            }
        }
        let body = &no_cr[indent..];
        let stripped = strip_yaml_comment(body).trim_end();
        out.push(Line {
            num: line_no,
            indent,
            raw_full: no_cr.to_string(),
            text: stripped.to_string(),
            raw_trimmed: body.trim().to_string(),
        });
    }
    Ok(out)
}

fn strip_yaml_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 1;
                } else {
                    in_single = false;
                }
            }
        } else {
            match b {
                b'"' => in_double = true,
                b'\'' => in_single = true,
                b'#' if i == 0 || matches!(bytes[i - 1], b' ' | b'\t') => {
                    return &s[..i];
                }
                _ => {}
            }
        }
        i += 1;
    }
    s
}

fn next_content(lines: &[Line], mut idx: usize) -> Option<usize> {
    while idx < lines.len() {
        if lines[idx].raw_trimmed == "..." {
            return None;
        }
        if !lines[idx].text.is_empty() && lines[idx].raw_trimmed != "---" {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

fn skip_blank_and_doc_start(lines: &[Line], mut idx: usize) -> usize {
    while idx < lines.len() {
        if lines[idx].text.is_empty() || lines[idx].raw_trimmed == "---" {
            idx += 1;
        } else {
            break;
        }
    }
    idx
}

fn starts_seq_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ") || text.starts_with("-\t")
}

fn parse_block(
    lines: &[Line],
    idx: &mut usize,
    min_indent: usize,
    depth: usize,
) -> Result<YamlValue, YamlError> {
    if depth > MAX_DEPTH {
        return Err(YamlError {
            line: lines.get(*idx).map_or(1, |l| l.num),
            col: 1,
            message: "maximum YAML nesting depth exceeded".into(),
        });
    }
    let Some(first_idx) = next_content(lines, *idx) else {
        *idx = lines.len();
        return Ok(YamlValue::Null);
    };
    *idx = first_idx;
    let indent = lines[first_idx].indent;
    if indent < min_indent {
        return Ok(YamlValue::Null);
    }

    let text = lines[first_idx].text.as_str();
    if starts_seq_item(text) {
        parse_sequence(lines, idx, indent, depth + 1)
    } else if text.starts_with('{') || text.starts_with('[') {
        let mut cursor = FlowCursor::new(lines, first_idx, indent);
        let val = cursor.parse_value(depth + 1)?;
        cursor.skip_line_rest()?;
        *idx = cursor.line_idx + 1;
        Ok(val)
    } else if split_mapping_key(text).is_some() {
        parse_mapping(lines, idx, indent, depth + 1)
    } else {
        *idx += 1;
        parse_scalar(text, lines[first_idx].num, indent + 1)
    }
}

fn parse_sequence(
    lines: &[Line],
    idx: &mut usize,
    seq_indent: usize,
    depth: usize,
) -> Result<YamlValue, YamlError> {
    let mut items = Vec::new();
    while let Some(cur) = next_content(lines, *idx) {
        if lines[cur].indent < seq_indent {
            break;
        }
        if lines[cur].indent > seq_indent {
            return Err(YamlError {
                line: lines[cur].num,
                col: lines[cur].indent + 1,
                message: "unexpected extra indentation inside sequence".into(),
            });
        }
        if !starts_seq_item(&lines[cur].text) {
            break;
        }
        *idx = cur;
        let line = &lines[cur];
        let after_dash_raw = &line.text[1..];
        let spaces = after_dash_raw.len() - after_dash_raw.trim_start().len();
        let rest = after_dash_raw.trim_start();
        let item_col = line.indent + 1 + spaces;

        if rest.is_empty() {
            *idx += 1;
            let val = if let Some(n) = next_content(lines, *idx) {
                if lines[n].indent > seq_indent
                    || (lines[n].indent == seq_indent && starts_seq_item(&lines[n].text))
                {
                    parse_block(lines, idx, seq_indent + 1, depth + 1)?
                } else {
                    YamlValue::Null
                }
            } else {
                YamlValue::Null
            };
            items.push(val);
        } else if starts_seq_item(rest) {
            // Compact nested sequence `- - item`: parse remainder via synthetic slice anchored at `item_col`.
            let mut sub_lines = lines[cur..].to_vec();
            let prefix_spaces = " ".repeat(item_col);
            sub_lines[0].indent = item_col;
            sub_lines[0].raw_full = format!("{prefix_spaces}{rest}");
            sub_lines[0].text = rest.to_string();
            let mut sub_idx = 0;
            let val = parse_sequence(&sub_lines, &mut sub_idx, item_col, depth + 1)?;
            *idx = cur + sub_idx;
            items.push(val);
        } else if let Some((key, after_colon)) = split_mapping_key(rest) {
            // Compact mapping item starting on `- key: val`
            let mut entries = Vec::new();
            let first_key = unquote_key(key, line.num, item_col + 1)?;
            let first_val = parse_value_after_colon(lines, idx, after_colon, item_col, depth + 1)?;
            entries.push((first_key, first_val));
            parse_mapping_into(lines, idx, item_col, depth + 1, &mut entries)?;
            items.push(YamlValue::Mapping(entries));
        } else if rest.starts_with('[') || rest.starts_with('{') {
            let mut cursor = FlowCursor::new(lines, cur, item_col);
            let val = cursor.parse_value(depth + 1)?;
            cursor.skip_line_rest()?;
            *idx = cursor.line_idx + 1;
            items.push(val);
        } else if matches!(rest, "|" | "|-" | "|+" | ">" | ">-" | ">+") {
            let val = parse_block_scalar(lines, idx, rest, seq_indent)?;
            items.push(val);
        } else {
            *idx += 1;
            items.push(parse_scalar(rest, line.num, item_col + 1)?);
        }
    }
    Ok(YamlValue::Sequence(items))
}

fn parse_mapping(
    lines: &[Line],
    idx: &mut usize,
    map_indent: usize,
    depth: usize,
) -> Result<YamlValue, YamlError> {
    let mut entries = Vec::new();
    parse_mapping_into(lines, idx, map_indent, depth, &mut entries)?;
    Ok(YamlValue::Mapping(entries))
}

fn parse_mapping_into(
    lines: &[Line],
    idx: &mut usize,
    map_indent: usize,
    depth: usize,
    entries: &mut Vec<(String, YamlValue)>,
) -> Result<(), YamlError> {
    while let Some(cur) = next_content(lines, *idx) {
        if lines[cur].indent < map_indent {
            break;
        }
        if lines[cur].indent > map_indent {
            return Err(YamlError {
                line: lines[cur].num,
                col: lines[cur].indent + 1,
                message: "unexpected indentation in mapping".into(),
            });
        }
        if starts_seq_item(&lines[cur].text) {
            break;
        }
        let line_num = lines[cur].num;
        let indent = lines[cur].indent;
        let text = lines[cur].text.clone();
        let Some((key_raw, after_colon)) = split_mapping_key(&text) else {
            return Err(YamlError {
                line: line_num,
                col: indent + 1,
                message: format!("expected `key: value` mapping entry, got `{text}`"),
            });
        };
        let key = unquote_key(key_raw, line_num, indent + 1)?;
        *idx = cur;
        let val = parse_value_after_colon(lines, idx, after_colon, map_indent, depth)?;
        entries.push((key, val));
    }
    Ok(())
}

fn parse_value_after_colon(
    lines: &[Line],
    idx: &mut usize,
    after_colon: &str,
    parent_indent: usize,
    depth: usize,
) -> Result<YamlValue, YamlError> {
    let cur = *idx;
    let line_num = lines[cur].num;
    let trimmed = after_colon.trim();

    if trimmed.is_empty() {
        *idx += 1;
        if let Some(next_i) = next_content(lines, *idx) {
            if lines[next_i].indent > parent_indent
                || (lines[next_i].indent == parent_indent && starts_seq_item(&lines[next_i].text))
            {
                return parse_block(lines, idx, lines[next_i].indent, depth + 1);
            }
        }
        return Ok(YamlValue::Null);
    }

    if matches!(trimmed, "|" | "|-" | "|+" | ">" | ">-" | ">+") {
        return parse_block_scalar(lines, idx, trimmed, parent_indent);
    }

    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        let col_offset = lines[cur].raw_full.find(trimmed).unwrap_or(lines[cur].indent);
        let mut cursor = FlowCursor::new(lines, cur, col_offset);
        let val = cursor.parse_value(depth + 1)?;
        cursor.skip_line_rest()?;
        *idx = cursor.line_idx + 1;
        return Ok(val);
    }

    *idx += 1;
    parse_scalar(trimmed, line_num, lines[cur].indent + 1)
}

fn parse_block_scalar(
    lines: &[Line],
    idx: &mut usize,
    indicator: &str,
    parent_indent: usize,
) -> Result<YamlValue, YamlError> {
    let folded = indicator.starts_with('>');
    let strip_trailing = indicator.ends_with('-');
    let keep_trailing = indicator.ends_with('+');
    *idx += 1;

    // Determine content indentation from first non-empty line
    let mut content_indent: Option<usize> = None;
    let mut raw_lines: Vec<(bool, String)> = Vec::new();
    while *idx < lines.len() {
        let l = &lines[*idx];
        if l.raw_trimmed == "..." || l.raw_trimmed == "---" {
            break;
        }
        let non_ws_indent = l.raw_full.len() - l.raw_full.trim_start().len();
        let is_empty = l.raw_full.trim().is_empty();
        if !is_empty {
            if non_ws_indent <= parent_indent {
                break;
            }
            let base = *content_indent.get_or_insert(non_ws_indent);
            if non_ws_indent < base {
                return Err(YamlError {
                    line: l.num,
                    col: non_ws_indent + 1,
                    message: "inconsistent indentation inside block scalar".into(),
                });
            }
            raw_lines.push((false, l.raw_full[base..].to_string()));
        } else {
            raw_lines.push((true, String::new()));
        }
        *idx += 1;
    }

    let mut trailing_blanks = 0usize;
    while let Some((true, _)) = raw_lines.last() {
        raw_lines.pop();
        trailing_blanks += 1;
    }

    let mut out = String::new();
    if folded {
        let mut need_space = false;
        let mut blank_run = 0usize;
        for (is_empty, s) in &raw_lines {
            if *is_empty {
                blank_run += 1;
                need_space = false;
            } else {
                if !out.is_empty() {
                    if blank_run > 0 {
                        for _ in 0..blank_run {
                            out.push('\n');
                        }
                    } else if need_space {
                        out.push(' ');
                    }
                }
                blank_run = 0;
                out.push_str(s);
                need_space = true;
            }
        }
    } else {
        for (i, (is_empty, s)) in raw_lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            if !is_empty {
                out.push_str(s);
            }
        }
    }

    if !strip_trailing && !raw_lines.is_empty() {
        out.push('\n');
    }
    if keep_trailing {
        for _ in 0..trailing_blanks {
            out.push('\n');
        }
    }
    Ok(YamlValue::String(out))
}

/// Splits `key: after` on the first top-level mapping `:` followed by whitespace or EOL.
fn split_mapping_key(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    if bytes.is_empty() {
        return None;
    }
    if bytes[0] == b'"' {
        i = 1;
        let mut esc = false;
        while i < bytes.len() {
            if esc {
                esc = false;
            } else if bytes[i] == b'\\' {
                esc = true;
            } else if bytes[i] == b'"' {
                i += 1;
                break;
            }
            i += 1;
        }
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if bytes.get(i) == Some(&b':')
            && (i + 1 == bytes.len() || matches!(bytes[i + 1], b' ' | b'\t'))
        {
            return Some((s[..i].trim_end(), &s[i + 1..]));
        }
        return None;
    }
    if bytes[0] == b'\'' {
        i = 1;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                i += 1;
                break;
            }
            i += 1;
        }
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if bytes.get(i) == Some(&b':')
            && (i + 1 == bytes.len() || matches!(bytes[i + 1], b' ' | b'\t'))
        {
            return Some((s[..i].trim_end(), &s[i + 1..]));
        }
        return None;
    }
    if matches!(bytes[0], b'[' | b'{' | b'-') {
        return None;
    }
    while i < bytes.len() {
        if bytes[i] == b':' && (i + 1 == bytes.len() || matches!(bytes[i + 1], b' ' | b'\t')) {
            let k = s[..i].trim_end();
            if k.is_empty() {
                return None;
            }
            return Some((k, &s[i + 1..]));
        }
        i += 1;
    }
    None
}

fn unquote_key(raw: &str, line: usize, col: usize) -> Result<String, YamlError> {
    let trimmed = raw.trim();
    if trimmed.starts_with('"') {
        parse_double_quoted(trimmed, line, col)
    } else if trimmed.starts_with('\'') {
        parse_single_quoted(trimmed, line, col)
    } else {
        Ok(trimmed.to_string())
    }
}

fn parse_scalar(raw: &str, line: usize, col: usize) -> Result<YamlValue, YamlError> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(YamlValue::Null);
    }
    if s.starts_with('"') {
        return parse_double_quoted(s, line, col).map(YamlValue::String);
    }
    if s.starts_with('\'') {
        return parse_single_quoted(s, line, col).map(YamlValue::String);
    }
    Ok(parse_plain_scalar(s))
}

fn parse_plain_scalar(s: &str) -> YamlValue {
    match s {
        "null" | "Null" | "NULL" | "~" => return YamlValue::Null,
        "true" | "True" | "TRUE" => return YamlValue::Bool(true),
        "false" | "False" | "FALSE" => return YamlValue::Bool(false),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => {
            return YamlValue::Float(f64::INFINITY);
        }
        "-.inf" | "-.Inf" | "-.INF" => return YamlValue::Float(f64::NEG_INFINITY),
        ".nan" | ".NaN" | ".NAN" => return YamlValue::Float(f64::NAN),
        _ => {}
    }

    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            if let Ok(v) = i64::from_str_radix(hex, 16) {
                return YamlValue::Int(v);
            }
        }
    }

    if looks_like_int(s) {
        if let Ok(i) = s.parse::<i64>() {
            return YamlValue::Int(i);
        }
    }

    if looks_like_float(s) {
        if let Ok(f) = s.parse::<f64>() {
            if f.is_finite() {
                return YamlValue::Float(f);
            }
        }
    }

    YamlValue::String(s.to_string())
}

fn looks_like_int(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() {
        return false;
    }
    let start = usize::from(matches!(b[0], b'+' | b'-'));
    start < b.len() && b[start..].iter().all(|c| c.is_ascii_digit())
}

fn looks_like_float(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() {
        return false;
    }
    let mut i = usize::from(matches!(b[0], b'+' | b'-'));
    let mut has_digit = false;
    let mut has_dot_or_exp = false;
    while i < b.len() {
        match b[i] {
            b'0'..=b'9' => has_digit = true,
            b'.' => has_dot_or_exp = true,
            b'e' | b'E' => {
                if !has_digit {
                    return false;
                }
                has_dot_or_exp = true;
                if matches!(b.get(i + 1), Some(b'+' | b'-')) {
                    i += 1;
                }
            }
            _ => return false,
        }
        i += 1;
    }
    has_digit && has_dot_or_exp
}

fn parse_single_quoted(s: &str, line: usize, col: usize) -> Result<String, YamlError> {
    let chars: Vec<char> = s.chars().collect();
    if chars.first() != Some(&'\'') || chars.last() != Some(&'\'') || chars.len() < 2 {
        return Err(YamlError {
            line,
            col,
            message: "unterminated single-quoted YAML string".into(),
        });
    }
    let mut out = String::new();
    let mut i = 1usize;
    while i + 1 < chars.len() {
        if chars[i] == '\'' {
            if i + 2 < chars.len() && chars[i + 1] == '\'' {
                out.push('\'');
                i += 2;
                continue;
            }
            return Err(YamlError {
                line,
                col,
                message: "unexpected single quote inside YAML string".into(),
            });
        }
        out.push(chars[i]);
        i += 1;
    }
    Ok(out)
}

fn parse_double_quoted(s: &str, line: usize, col: usize) -> Result<String, YamlError> {
    let mut it = s.chars();
    if it.next() != Some('"') {
        return Err(YamlError {
            line,
            col,
            message: "expected opening double quote".into(),
        });
    }
    let mut out = String::new();
    let mut closed = false;
    while let Some(c) = it.next() {
        if c == '"' {
            closed = true;
            break;
        }
        if c == '\\' {
            let esc = it.next().ok_or_else(|| YamlError {
                line,
                col,
                message: "unterminated escape in double-quoted string".into(),
            })?;
            match esc {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                'x' => {
                    let v = take_hex(&mut it, 2, line, col)?;
                    if let Some(ch) = char::from_u32(v) {
                        out.push(ch);
                    }
                }
                'u' => {
                    let v = take_hex(&mut it, 4, line, col)?;
                    if let Some(ch) = char::from_u32(v) {
                        out.push(ch);
                    }
                }
                other => {
                    return Err(YamlError {
                        line,
                        col,
                        message: format!("unsupported YAML escape `\\{other}`"),
                    });
                }
            }
        } else {
            out.push(c);
        }
    }
    if !closed || it.next().is_some() {
        return Err(YamlError {
            line,
            col,
            message: "unterminated or trailing tokens after double-quoted YAML string".into(),
        });
    }
    Ok(out)
}

fn take_hex(
    it: &mut std::str::Chars<'_>,
    digits: usize,
    line: usize,
    col: usize,
) -> Result<u32, YamlError> {
    let mut acc = 0u32;
    for _ in 0..digits {
        let ch = it.next().ok_or_else(|| YamlError {
            line,
            col,
            message: "incomplete hex escape".into(),
        })?;
        let d = ch.to_digit(16).ok_or_else(|| YamlError {
            line,
            col,
            message: "invalid hex digit in YAML escape".into(),
        })?;
        acc = (acc << 4) | d;
    }
    Ok(acc)
}

struct FlowCursor<'a> {
    lines: &'a [Line],
    line_idx: usize,
    byte_col: usize,
}

impl<'a> FlowCursor<'a> {
    fn new(lines: &'a [Line], line_idx: usize, byte_col: usize) -> Self {
        Self {
            lines,
            line_idx,
            byte_col,
        }
    }

    fn current_line_str(&self) -> &'a str {
        let raw = self.lines[self.line_idx].raw_full.as_str();
        // Strip inline comments in flow mode using the pre-stripped line end when safe
        let indent = self.lines[self.line_idx].indent;
        let max_len = indent + self.lines[self.line_idx].text.len();
        if raw.len() > max_len {
            &raw[..max_len]
        } else {
            raw
        }
    }

    fn peek(&self) -> Option<u8> {
        self.current_line_str().as_bytes().get(self.byte_col).copied()
    }

    fn err(&self, msg: impl Into<String>) -> YamlError {
        let line_no = self.lines.get(self.line_idx).map_or(1, |l| l.num);
        YamlError {
            line: line_no,
            col: self.byte_col + 1,
            message: msg.into(),
        }
    }

    fn skip_ws(&mut self) {
        loop {
            if self.line_idx >= self.lines.len() {
                return;
            }
            let s = self.current_line_str().as_bytes();
            while self.byte_col < s.len() && matches!(s[self.byte_col], b' ' | b'\t') {
                self.byte_col += 1;
            }
            if self.byte_col >= s.len() {
                if self.line_idx + 1 < self.lines.len() {
                    self.line_idx += 1;
                    self.byte_col = 0;
                    continue;
                }
            }
            break;
        }
    }

    fn skip_line_rest(&mut self) -> Result<(), YamlError> {
        let s = self.current_line_str().as_bytes();
        while self.byte_col < s.len() && matches!(s[self.byte_col], b' ' | b'\t') {
            self.byte_col += 1;
        }
        if self.byte_col < s.len() {
            return Err(self.err("unexpected trailing tokens after flow collection"));
        }
        Ok(())
    }

    fn parse_value(&mut self, depth: usize) -> Result<YamlValue, YamlError> {
        if depth > MAX_DEPTH {
            return Err(self.err("maximum YAML nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'[') => self.parse_flow_seq(depth + 1),
            Some(b'{') => self.parse_flow_map(depth + 1),
            Some(b'"') => self.parse_quoted_double().map(YamlValue::String),
            Some(b'\'') => self.parse_quoted_single().map(YamlValue::String),
            Some(_) => self.parse_flow_plain(false),
            None => Err(self.err("unexpected EOF in YAML flow value")),
        }
    }

    fn parse_flow_seq(&mut self, depth: usize) -> Result<YamlValue, YamlError> {
        self.byte_col += 1; // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.byte_col += 1;
                return Ok(YamlValue::Sequence(items));
            }
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.byte_col += 1,
                Some(b']') => {
                    self.byte_col += 1;
                    return Ok(YamlValue::Sequence(items));
                }
                _ => return Err(self.err("expected `,` or `]` in flow sequence")),
            }
        }
    }

    fn parse_flow_map(&mut self, depth: usize) -> Result<YamlValue, YamlError> {
        self.byte_col += 1; // '{'
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.byte_col += 1;
                return Ok(YamlValue::Mapping(entries));
            }
            let key = match self.peek() {
                Some(b'"') => self.parse_quoted_double()?,
                Some(b'\'') => self.parse_quoted_single()?,
                Some(_) => match self.parse_flow_plain(true)? {
                    YamlValue::String(s) => s,
                    YamlValue::Int(n) => n.to_string(),
                    YamlValue::Float(f) => f.to_string(),
                    YamlValue::Bool(b) => b.to_string(),
                    _ => String::new(),
                },
                None => return Err(self.err("unexpected EOF in flow mapping")),
            };
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected `:` in flow mapping"));
            }
            self.byte_col += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.byte_col += 1,
                Some(b'}') => {
                    self.byte_col += 1;
                    return Ok(YamlValue::Mapping(entries));
                }
                _ => return Err(self.err("expected `,` or `}` in flow mapping")),
            }
        }
    }

    fn parse_quoted_double(&mut self) -> Result<String, YamlError> {
        let s = self.current_line_str();
        let bytes = s.as_bytes();
        let start = self.byte_col;
        let mut i = start + 1;
        let mut esc = false;
        while i < bytes.len() {
            if esc {
                esc = false;
            } else if bytes[i] == b'\\' {
                esc = true;
            } else if bytes[i] == b'"' {
                self.byte_col = i + 1;
                return parse_double_quoted(&s[start..=i], self.lines[self.line_idx].num, start + 1);
            }
            i += 1;
        }
        Err(self.err("unterminated double-quoted string in flow collection"))
    }

    fn parse_quoted_single(&mut self) -> Result<String, YamlError> {
        let s = self.current_line_str();
        let bytes = s.as_bytes();
        let start = self.byte_col;
        let mut i = start + 1;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                self.byte_col = i + 1;
                return parse_single_quoted(&s[start..=i], self.lines[self.line_idx].num, start + 1);
            }
            i += 1;
        }
        Err(self.err("unterminated single-quoted string in flow collection"))
    }

    fn parse_flow_plain(&mut self, stop_on_colon: bool) -> Result<YamlValue, YamlError> {
        let s = self.current_line_str();
        let bytes = s.as_bytes();
        let start = self.byte_col;
        let mut i = start;
        while i < bytes.len() {
            let b = bytes[i];
            if matches!(b, b',' | b']' | b'}' | b'[' | b'{') {
                break;
            }
            if stop_on_colon && b == b':' {
                break;
            }
            i += 1;
        }
        self.byte_col = i;
        let tok = s[start..i].trim();
        if tok.is_empty() {
            return Err(self.err("empty scalar in flow collection"));
        }
        Ok(parse_plain_scalar(tok))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ui_style_yaml_structures() {
        let doc = r##"---
# Cozy home menu layout
screen: home
padding: [24, 18]
theme: { style: "cozy_wood", scale: 1.0 }
children:
- type: panel
  id: main_panel
  title: "Hearthstone: Voxel"
  visible: true
  children:
    - type: button
      id: play_btn
      label: 'Play World'
      width: 240
      alpha: 0.92
    - type: slider
      id: render_dist
      range: [4, 24]
    - type: text
      id: subtitle
      body: |
        Welcome traveler.
        Warm lights await.
"##;
        let root = YamlValue::parse(doc).expect("valid YAML");
        assert_eq!(root.get("screen").and_then(|v| v.as_str()), Some("home"));
        assert_eq!(root.path("theme.style").and_then(|v| v.as_str()), Some("cozy_wood"));
        let panel = root.get("children").and_then(|v| v.index(0)).unwrap();
        assert_eq!(panel.get("title").and_then(|v| v.as_str()), Some("Hearthstone: Voxel"));
        let btns = panel.get("children").and_then(|v| v.as_seq()).unwrap();
        assert_eq!(btns.len(), 3);
        assert_eq!(btns[0].get("label").and_then(|v| v.as_str()), Some("Play World"));
        assert_eq!(btns[0].get("width").and_then(|v| v.as_i64()), Some(240));
        assert_eq!(
            btns[2].get("body").and_then(|v| v.as_str()),
            Some("Welcome traveler.\nWarm lights await.\n")
        );
    }

    #[test]
    fn handles_multiline_flow_and_folded_blocks() {
        let doc = r#"
grid: [
  1, 2,
  { k: "hello", ok: false }
]
note: >
  line one
  line two

  para two
"#;
        let root = YamlValue::parse(doc).unwrap();
        let grid = root.get("grid").and_then(|v| v.as_seq()).unwrap();
        assert_eq!(grid.len(), 3);
        assert_eq!(grid[2].get("k").and_then(|v| v.as_str()), Some("hello"));
        assert_eq!(grid[2].get("ok").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(
            root.get("note").and_then(|v| v.as_str()),
            Some("line one line two\npara two\n")
        );
    }
}
