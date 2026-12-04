//! A small, forgiving Rust syntax highlighter. Works line-by-line, carrying only
//! block-comment state between lines. Good enough for teaching-sized programs.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tok {
    Plain,
    Keyword,
    Type,
    Str,
    Num,
    Comment,
    Macro,
    Func,
    Lifetime,
    Attr,
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

const PRIMITIVES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
    "f32", "f64", "bool", "char", "str",
];

/// Returns `(start, end, token)` spans covering the whole line.
pub fn highlight_line(line: &[char], in_block_comment: &mut bool) -> Vec<(usize, usize, Tok)> {
    let mut spans: Vec<(usize, usize, Tok)> = Vec::new();
    let n = line.len();
    let mut i = 0;
    let push = |spans: &mut Vec<(usize, usize, Tok)>, s: usize, e: usize, t: Tok| {
        if s >= e {
            return;
        }
        if let Some(last) = spans.last_mut() {
            if last.2 == t && last.1 == s {
                last.1 = e;
                return;
            }
        }
        spans.push((s, e, t));
    };

    while i < n {
        if *in_block_comment {
            let start = i;
            while i < n {
                if line[i] == '*' && i + 1 < n && line[i + 1] == '/' {
                    i += 2;
                    *in_block_comment = false;
                    break;
                }
                i += 1;
            }
            push(&mut spans, start, i, Tok::Comment);
            continue;
        }
        let c = line[i];
        let next = line.get(i + 1).copied();

        if c == '/' && next == Some('/') {
            push(&mut spans, i, n, Tok::Comment);
            break;
        }
        if c == '/' && next == Some('*') {
            *in_block_comment = true;
            push(&mut spans, i, i + 2, Tok::Comment);
            i += 2;
            continue;
        }
        if c == '"' {
            let start = i;
            i += 1;
            while i < n {
                if line[i] == '\\' {
                    i += 2;
                    continue;
                }
                if line[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let end = i.min(n);
            push(&mut spans, start, end, Tok::Str);
            i = end;
            continue;
        }
        if c == '\'' {
            // Char literal ('a', '\n', '\'') or lifetime ('a).
            if next == Some('\\') {
                let start = i;
                let mut j = i + 2;
                while j < n && line[j] != '\'' {
                    j += 1;
                }
                let end = (j + 1).min(n);
                push(&mut spans, start, end, Tok::Str);
                i = end;
                continue;
            }
            if i + 2 < n && line[i + 2] == '\'' {
                push(&mut spans, i, i + 3, Tok::Str);
                i += 3;
                continue;
            }
            if next.is_some_and(|c| c.is_alphabetic() || c == '_') {
                let start = i;
                i += 1;
                while i < n && (line[i].is_alphanumeric() || line[i] == '_') {
                    i += 1;
                }
                push(&mut spans, start, i, Tok::Lifetime);
                continue;
            }
            push(&mut spans, i, i + 1, Tok::Plain);
            i += 1;
            continue;
        }
        if c == '#' && matches!(next, Some('[') | Some('!')) {
            let start = i;
            while i < n && line[i] != ']' {
                i += 1;
            }
            let end = (i + 1).min(n);
            push(&mut spans, start, end, Tok::Attr);
            i = end;
            continue;
        }
        if c.is_ascii_digit() {
            // Digits, suffixes (`5u32`, `0xff`, `1e9`) and at most one decimal point (`1.5`;
            // `1.2.3` stops before the second dot).
            // A tuple field (`t.0.1`) has no decimal point: those are two fields, not a float.
            let start = i;
            let mut seen_dot = start > 0 && line[start - 1] == '.';
            while i < n {
                let d = line[i];
                let decimal_point = d == '.' && !seen_dot && line.get(i + 1).is_some_and(|x| x.is_ascii_digit());
                if !(d.is_alphanumeric() || d == '_' || decimal_point) {
                    break;
                }
                seen_dot |= decimal_point;
                i += 1;
            }
            push(&mut spans, start, i, Tok::Num);
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < n && (line[i].is_alphanumeric() || line[i] == '_') {
                i += 1;
            }
            let word: String = line[start..i].iter().collect();
            let tok = if line.get(i) == Some(&'!') && line.get(i + 1) != Some(&'=') {
                i += 1;
                Tok::Macro
            } else if KEYWORDS.contains(&word.as_str()) {
                Tok::Keyword
            } else if PRIMITIVES.contains(&word.as_str())
                || word.chars().next().is_some_and(|c| c.is_uppercase())
            {
                Tok::Type
            } else {
                // Function call/definition if followed by `(` or `::<`.
                let mut j = i;
                while j < n && line[j] == ' ' {
                    j += 1;
                }
                if line.get(j) == Some(&'(') { Tok::Func } else { Tok::Plain }
            };
            push(&mut spans, start, i, tok);
            continue;
        }
        push(&mut spans, i, i + 1, Tok::Plain);
        i += 1;
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<(String, Tok)> {
        let chars: Vec<char> = s.chars().collect();
        let mut bc = false;
        highlight_line(&chars, &mut bc)
            .into_iter()
            .filter(|(_, _, t)| *t != Tok::Plain)
            .map(|(a, b, t)| (chars[a..b].iter().collect(), t))
            .collect()
    }

    #[test]
    fn basics() {
        let t = toks(r#"let x: u32 = add(1, 2); println!("hi {x}"); // done"#);
        assert!(t.contains(&("let".into(), Tok::Keyword)));
        assert!(t.contains(&("u32".into(), Tok::Type)));
        assert!(t.contains(&("add".into(), Tok::Func)));
        assert!(t.contains(&("println!".into(), Tok::Macro)));
        assert!(t.contains(&("\"hi {x}\"".into(), Tok::Str)));
        assert!(t.contains(&("// done".into(), Tok::Comment)));
    }

    #[test]
    fn lifetimes_and_chars() {
        let t = toks("fn f<'a>(s: &'a str) -> char { 'x' }");
        assert!(t.contains(&("'a".into(), Tok::Lifetime)));
        assert!(t.contains(&("'x'".into(), Tok::Str)));
    }

    #[test]
    fn numbers_take_one_decimal_point() {
        let t = toks("let a = 1.5; let b = 2u32; let c = 0xff;");
        assert!(t.contains(&("1.5".into(), Tok::Num)));
        assert!(t.contains(&("2u32".into(), Tok::Num)));
        assert!(t.contains(&("0xff".into(), Tok::Num)));
        // Nested tuple fields: `pair.0.1` holds the numbers 0 and 1, not a float `0.1`.
        let t = toks("pair.0.1");
        assert_eq!(t, [("0".into(), Tok::Num), ("1".into(), Tok::Num)]);
    }

    #[test]
    fn ranges_are_not_floats() {
        let t = toks("for i in 1..=12 {}");
        assert!(t.contains(&("1".into(), Tok::Num)));
        assert!(t.contains(&("12".into(), Tok::Num)));
    }
}
