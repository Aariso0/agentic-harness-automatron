use crate::{ExecError, ExecOutcome};
use std::path::Path;

const MAX_VALIDATION_DEPTH: usize = 8;

/// Maximum accepted raw shell command length (64 KiB) checked before consent.
pub const MAX_COMMAND_LENGTH: usize = 64 * 1024;

/// Validates command length and policy safety, returning a typed `PolicyBlocked` error.
pub fn validate_command(command: &str) -> ExecOutcome<()> {
    if command.len() > MAX_COMMAND_LENGTH {
        return Err(ExecError::PolicyBlocked {
            rule: format!(
                "Command length {} exceeds maximum allowed {} bytes.",
                command.len(),
                MAX_COMMAND_LENGTH
            ),
        });
    }
    if !is_command_safe(command) {
        return Err(ExecError::PolicyBlocked {
            rule: "Command flagged by internal blocklist as destructive or unauthorized."
                .to_string(),
        });
    }
    Ok(())
}

/// Validates whether a shell command is safe to execute on the host OS.
/// Applies blocklists to parsed command positions and options rather than raw argument text.
pub fn is_command_safe(command: &str) -> bool {
    if command.len() > MAX_COMMAND_LENGTH {
        return false;
    }
    validate_at_depth(command, 0)
}

fn validate_at_depth(command: &str, depth: usize) -> bool {
    if depth >= MAX_VALIDATION_DEPTH {
        return false;
    }

    let remaining_depth = MAX_VALIDATION_DEPTH - depth;
    let Ok(segments) = split_command_segments(command, remaining_depth) else {
        return false;
    };

    for seg in segments {
        if !seg
            .subshells
            .iter()
            .all(|sub| validate_at_depth(sub, depth + 1))
        {
            return false;
        }
        if !is_segment_safe(&seg.tokens, depth) {
            return false;
        }
    }

    true
}

#[derive(Default)]
struct CommandSegment {
    tokens: Vec<Token>,
    subshells: Vec<String>,
}

struct Token {
    value: String,
    has_unquoted_var: bool,
}

#[derive(Clone)]
struct HeredocSpec {
    delimiter: String,
    quoted: bool,
    strip_tabs: bool,
}

fn split_command_segments(input: &str, remaining_depth: usize) -> Result<Vec<CommandSegment>, ()> {
    let mut segments = Vec::new();
    let mut current = CommandSegment::default();
    let mut tok = String::new();
    let mut in_token = false;
    let mut has_unquoted_var = false;
    let mut pending_heredocs: Vec<HeredocSpec> = Vec::new();

    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    let flush_token = |tok: &mut String,
                       in_token: &mut bool,
                       has_unquoted_var: &mut bool,
                       current: &mut CommandSegment| {
        if *in_token {
            current.tokens.push(Token {
                value: std::mem::take(tok),
                has_unquoted_var: *has_unquoted_var,
            });
            *in_token = false;
            *has_unquoted_var = false;
        }
    };

    let flush_segment = |current: &mut CommandSegment, segments: &mut Vec<CommandSegment>| {
        if !current.tokens.is_empty() || !current.subshells.is_empty() {
            segments.push(std::mem::take(current));
        }
    };

    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                if i + 1 < chars.len() && chars[i + 1] == '\n' {
                    i += 2;
                    continue;
                }
                in_token = true;
                if i + 1 < chars.len() {
                    tok.push(chars[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            '\'' => {
                in_token = true;
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    tok.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(());
                }
                i += 1;
            }
            '"' => {
                in_token = true;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        let next = chars[i + 1];
                        if next == '\n' {
                            i += 2;
                            continue;
                        }
                        if matches!(next, '"' | '\\' | '$' | '`') {
                            tok.push(next);
                            i += 2;
                            continue;
                        }
                    } else if chars[i] == '$' && chars.get(i + 1) == Some(&'(') {
                        if chars.get(i + 2) == Some(&'(') {
                            let (subs, next_i) = read_arithmetic(&chars, i + 3, remaining_depth)?;
                            current.subshells.extend(subs);
                            tok.push_str("$(())");
                            i = next_i;
                            continue;
                        }
                        let (sub, next_i) = read_paren_subshell(&chars, i + 2, remaining_depth)?;
                        current.subshells.push(sub);
                        tok.push_str("$()");
                        i = next_i;
                        continue;
                    } else if chars[i] == '`' {
                        let (sub, next_i) =
                            read_backtick_subshell(&chars, i + 1, true, remaining_depth)?;
                        current.subshells.push(sub);
                        tok.push_str("``");
                        i = next_i;
                        continue;
                    }
                    tok.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(());
                }
                i += 1;
            }
            '$' if chars.get(i + 1) == Some(&'(') => {
                in_token = true;
                if chars.get(i + 2) == Some(&'(') {
                    let (subs, next_i) = read_arithmetic(&chars, i + 3, remaining_depth)?;
                    current.subshells.extend(subs);
                    tok.push_str("$(())");
                    i = next_i;
                } else {
                    let (sub, next_i) = read_paren_subshell(&chars, i + 2, remaining_depth)?;
                    current.subshells.push(sub);
                    tok.push_str("$()");
                    i = next_i;
                }
            }
            '`' => {
                in_token = true;
                let (sub, next_i) = read_backtick_subshell(&chars, i + 1, false, remaining_depth)?;
                current.subshells.push(sub);
                tok.push_str("``");
                i = next_i;
            }
            '$' => {
                in_token = true;
                has_unquoted_var = true;
                tok.push('$');
                i += 1;
            }
            '#' if !in_token => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '<' if chars.get(i + 1) == Some(&'<') => {
                flush_token(&mut tok, &mut in_token, &mut has_unquoted_var, &mut current);
                if chars.get(i + 2) == Some(&'<') {
                    // Here-string `<<<`: advance past operator so it is not read as heredoc.
                    i += 3;
                    continue;
                }
                let (spec, next_i) = parse_heredoc_spec(&chars, i + 2)?;
                pending_heredocs.push(spec);
                i = next_i;
            }
            ' ' | '\t' | '\r' => {
                flush_token(&mut tok, &mut in_token, &mut has_unquoted_var, &mut current);
                i += 1;
            }
            '\n' => {
                flush_token(&mut tok, &mut in_token, &mut has_unquoted_var, &mut current);
                flush_segment(&mut current, &mut segments);
                i += 1;
                if !pending_heredocs.is_empty() {
                    let specs = std::mem::take(&mut pending_heredocs);
                    let mut heredoc_subs = Vec::new();
                    i = consume_heredoc_bodies(
                        &chars,
                        i,
                        &specs,
                        remaining_depth,
                        &mut heredoc_subs,
                    )?;
                    if !heredoc_subs.is_empty() {
                        segments.push(CommandSegment {
                            tokens: Vec::new(),
                            subshells: heredoc_subs,
                        });
                    }
                }
            }
            ';' | '|' | '&' | '(' | ')' => {
                flush_token(&mut tok, &mut in_token, &mut has_unquoted_var, &mut current);
                flush_segment(&mut current, &mut segments);
                if (c == '|' || c == '&') && i + 1 < chars.len() && chars[i + 1] == c {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            _ => {
                in_token = true;
                tok.push(c);
                i += 1;
            }
        }
    }

    if !pending_heredocs.is_empty() {
        return Err(());
    }

    flush_token(&mut tok, &mut in_token, &mut has_unquoted_var, &mut current);
    flush_segment(&mut current, &mut segments);
    Ok(segments)
}

fn parse_heredoc_spec(chars: &[char], mut i: usize) -> Result<(HeredocSpec, usize), ()> {
    let strip_tabs = if chars.get(i) == Some(&'-') {
        i += 1;
        true
    } else {
        false
    };

    while i < chars.len() && matches!(chars[i], ' ' | '\t') {
        i += 1;
    }

    let mut delimiter = String::new();
    let mut quoted = false;
    let mut any = false;

    while i < chars.len() {
        let c = chars[i];
        if matches!(c, ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '(' | ')') {
            break;
        }
        any = true;
        match c {
            '\\' => {
                quoted = true;
                if i + 1 >= chars.len() || chars[i + 1] == '\n' {
                    return Err(());
                }
                delimiter.push(chars[i + 1]);
                i += 2;
            }
            '\'' => {
                quoted = true;
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    delimiter.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(());
                }
                i += 1;
            }
            '"' => {
                quoted = true;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        delimiter.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    delimiter.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(());
                }
                i += 1;
            }
            _ => {
                delimiter.push(c);
                i += 1;
            }
        }
    }

    if !any {
        return Err(());
    }

    Ok((
        HeredocSpec {
            delimiter,
            quoted,
            strip_tabs,
        },
        i,
    ))
}

fn consume_heredoc_bodies(
    chars: &[char],
    mut i: usize,
    specs: &[HeredocSpec],
    remaining_depth: usize,
    subshells: &mut Vec<String>,
) -> Result<usize, ()> {
    for spec in specs {
        let mut closed = false;
        while i <= chars.len() {
            let line_start = i;
            let mut line_end = i;
            while line_end < chars.len() && chars[line_end] != '\n' {
                line_end += 1;
            }

            let mut slice = &chars[line_start..line_end];
            if slice.last() == Some(&'\r') {
                slice = &slice[..slice.len() - 1];
            }
            let stripped: &[char] = if spec.strip_tabs {
                let first_non_tab = slice
                    .iter()
                    .position(|ch| *ch != '\t')
                    .unwrap_or(slice.len());
                &slice[first_non_tab..]
            } else {
                slice
            };

            let line_str: String = stripped.iter().collect();
            i = if line_end < chars.len() {
                line_end + 1
            } else {
                chars.len()
            };

            if line_str == spec.delimiter {
                closed = true;
                break;
            }

            if !spec.quoted {
                let mut j = line_start;
                while j < line_end {
                    if chars[j] == '\\' && j + 1 < line_end {
                        j += 2;
                        continue;
                    }
                    if chars[j] == '$' && chars.get(j + 1) == Some(&'(') && j + 1 < line_end {
                        if chars.get(j + 2) == Some(&'(') && j + 2 < line_end {
                            let (subs, next_j) = read_arithmetic(chars, j + 3, remaining_depth)?;
                            subshells.extend(subs);
                            j = next_j;
                            continue;
                        }
                        let (sub, next_j) = read_paren_subshell(chars, j + 2, remaining_depth)?;
                        subshells.push(sub);
                        j = next_j;
                        continue;
                    }
                    if chars[j] == '`' {
                        let (sub, next_j) =
                            read_backtick_subshell(chars, j + 1, false, remaining_depth)?;
                        subshells.push(sub);
                        j = next_j;
                        continue;
                    }
                    j += 1;
                }
            }

            if line_end == chars.len() {
                break;
            }
        }
        if !closed {
            return Err(());
        }
    }
    Ok(i)
}

/// Parses `$(( ... ))` arithmetic expressions, extracting any nested `$(...)` or `` `...` ``
/// substitutions without misclassifying arithmetic syntax as shell commands.
fn read_arithmetic(
    chars: &[char],
    start: usize,
    remaining_depth: usize,
) -> Result<(Vec<String>, usize), ()> {
    if remaining_depth == 0 {
        return Err(());
    }

    let mut i = start;
    let mut paren_depth = 0usize;
    let mut subs = Vec::new();
    let mut in_single = false;
    let mut in_double = false;

    while i < chars.len() {
        let c = chars[i];
        if in_single {
            if c == '\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if c == '\\' && i + 1 < chars.len() {
                i += 2;
                continue;
            }
            if c == '"' {
                in_double = false;
                i += 1;
                continue;
            }
            if c == '$' && chars.get(i + 1) == Some(&'(') {
                if chars.get(i + 2) == Some(&'(') {
                    let (nested, next_i) = read_arithmetic(chars, i + 3, remaining_depth - 1)?;
                    subs.extend(nested);
                    i = next_i;
                    continue;
                }
                let (nested, next_i) = read_paren_subshell(chars, i + 2, remaining_depth - 1)?;
                subs.push(nested);
                i = next_i;
                continue;
            }
            if c == '`' {
                let (nested, next_i) =
                    read_backtick_subshell(chars, i + 1, true, remaining_depth - 1)?;
                subs.push(nested);
                i = next_i;
                continue;
            }
            i += 1;
            continue;
        }

        match c {
            '\\' if i + 1 < chars.len() => i += 2,
            '\'' => {
                in_single = true;
                i += 1;
            }
            '"' => {
                in_double = true;
                i += 1;
            }
            '$' if chars.get(i + 1) == Some(&'(') => {
                if chars.get(i + 2) == Some(&'(') {
                    let (nested, next_i) = read_arithmetic(chars, i + 3, remaining_depth - 1)?;
                    subs.extend(nested);
                    i = next_i;
                } else {
                    let (nested, next_i) = read_paren_subshell(chars, i + 2, remaining_depth - 1)?;
                    subs.push(nested);
                    i = next_i;
                }
            }
            '`' => {
                let (nested, next_i) =
                    read_backtick_subshell(chars, i + 1, false, remaining_depth - 1)?;
                subs.push(nested);
                i = next_i;
            }
            '(' => {
                paren_depth += 1;
                i += 1;
            }
            ')' => {
                if paren_depth == 0 {
                    if chars.get(i + 1) == Some(&')') {
                        return Ok((subs, i + 2));
                    }
                    return Err(());
                }
                paren_depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    Err(())
}

/// Reads the body of `$(...)` up to its matching unquoted `)`, respecting single quotes,
/// double quotes, shell comments, backslash escapes, and a strict nesting bound before recursing.
fn read_paren_subshell(
    chars: &[char],
    start: usize,
    remaining_depth: usize,
) -> Result<(String, usize), ()> {
    if remaining_depth == 0 {
        return Err(());
    }

    let mut i = start;
    let mut depth = 1usize;
    let mut out = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut at_token_start = true;

    while i < chars.len() {
        let c = chars[i];
        if in_single {
            if c == '\'' {
                in_single = false;
            }
            out.push(c);
            i += 1;
            continue;
        }

        if in_double {
            if c == '\\' && i + 1 < chars.len() {
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_double = false;
                out.push(c);
                i += 1;
                continue;
            }
            if c == '$' && i + 1 < chars.len() && chars[i + 1] == '(' {
                let (nested, next_i) = read_paren_subshell(chars, i + 2, remaining_depth - 1)?;
                out.push_str("$(");
                out.push_str(&nested);
                out.push(')');
                i = next_i;
                continue;
            }
            if c == '`' {
                let (nested, next_i) =
                    read_backtick_subshell(chars, i + 1, true, remaining_depth - 1)?;
                out.push('`');
                out.push_str(&nested);
                out.push('`');
                i = next_i;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }

        match c {
            '#' if at_token_start => {
                while i < chars.len() && chars[i] != '\n' {
                    out.push(chars[i]);
                    i += 1;
                }
                at_token_start = true;
            }
            '\\' if i + 1 < chars.len() => {
                out.push(c);
                out.push(chars[i + 1]);
                at_token_start = false;
                i += 2;
            }
            '\'' => {
                in_single = true;
                at_token_start = false;
                out.push(c);
                i += 1;
            }
            '"' => {
                in_double = true;
                at_token_start = false;
                out.push(c);
                i += 1;
            }
            '$' if i + 1 < chars.len() && chars[i + 1] == '(' => {
                let (nested, next_i) = read_paren_subshell(chars, i + 2, remaining_depth - 1)?;
                out.push_str("$(");
                out.push_str(&nested);
                out.push(')');
                at_token_start = false;
                i = next_i;
            }
            '`' => {
                let (nested, next_i) =
                    read_backtick_subshell(chars, i + 1, false, remaining_depth - 1)?;
                out.push('`');
                out.push_str(&nested);
                out.push('`');
                at_token_start = false;
                i = next_i;
            }
            '(' => {
                depth += 1;
                out.push(c);
                at_token_start = true;
                i += 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((out, i + 1));
                }
                out.push(c);
                at_token_start = true;
                i += 1;
            }
            ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' => {
                out.push(c);
                at_token_start = true;
                i += 1;
            }
            _ => {
                out.push(c);
                at_token_start = false;
                i += 1;
            }
        }
    }
    Err(())
}

/// Reads legacy `` `...` `` substitution matching Bash escape rules: backslash escapes only
/// `$`, `` ` ``, `\`, and (when inside double quotes) `"`; line continuations are removed; all
/// other backslashes are preserved verbatim.
fn read_backtick_subshell(
    chars: &[char],
    start: usize,
    in_double: bool,
    remaining_depth: usize,
) -> Result<(String, usize), ()> {
    if remaining_depth == 0 {
        return Err(());
    }
    let mut i = start;
    let mut out = String::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            if next == '\n' {
                i += 2;
                continue;
            }
            if matches!(next, '$' | '`' | '\\') || (in_double && next == '"') {
                out.push(next);
            } else {
                out.push('\\');
                out.push(next);
            }
            i += 2;
            continue;
        }
        if c == '`' {
            return Ok((out, i + 1));
        }
        out.push(c);
        i += 1;
    }
    Err(())
}

fn is_env_assignment(s: &str) -> bool {
    let Some((name, _)) = s.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn is_segment_safe(tokens: &[Token], depth: usize) -> bool {
    let mut idx = 0;

    while idx < tokens.len() {
        let val = tokens[idx].value.as_str();
        if is_env_assignment(val) {
            idx += 1;
            continue;
        }
        let base = executable_basename(val);
        if base == "command" {
            idx += 1;
            let mut query_only = false;
            while idx < tokens.len() && tokens[idx].value.starts_with('-') {
                let flag = tokens[idx].value.as_str();
                if flag == "--" {
                    idx += 1;
                    break;
                }
                if has_short_flag(flag, 'v') || has_short_flag(flag, 'V') {
                    query_only = true;
                }
                idx += 1;
            }
            if query_only {
                return true;
            }
            continue;
        }
        if matches!(base.as_str(), "builtin" | "exec" | "nohup" | "time") {
            idx += 1;
            while idx < tokens.len() && tokens[idx].value.starts_with('-') {
                idx += 1;
            }
            continue;
        }
        if base == "env" {
            idx += 1;
            while idx < tokens.len()
                && (tokens[idx].value.starts_with('-') || is_env_assignment(&tokens[idx].value))
            {
                idx += 1;
            }
            continue;
        }
        break;
    }

    let Some(cmd_tok) = tokens.get(idx) else {
        return true;
    };

    if cmd_tok.has_unquoted_var {
        return false;
    }

    let cmd = executable_basename(&cmd_tok.value);
    let args = &tokens[idx + 1..];

    if matches!(
        cmd.as_str(),
        "sudo"
            | "su"
            | "doas"
            | "pkexec"
            | "run0"
            | "dzdo"
            | "pbrun"
            | "mkfs"
            | "dd"
            | "shred"
            | "wipefs"
            | "fdisk"
            | "parted"
            | "sfdisk"
            | "format"
    ) || cmd.starts_with("mkfs.")
    {
        return false;
    }

    if cmd == "eval" {
        let joined = args
            .iter()
            .map(|t| t.value.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        return validate_at_depth(&joined, depth + 1);
    }

    if matches!(cmd.as_str(), "sh" | "bash" | "dash" | "zsh") {
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].value.as_str();
            if arg == "--" {
                break;
            }
            if arg == "-o" || arg == "+o" {
                i += 2;
                continue;
            }
            if !arg.starts_with('-') && !arg.starts_with('+') {
                break;
            }
            if arg.starts_with('-') && has_short_flag(arg, 'c') {
                if let Some(script) = args.get(i + 1) {
                    if !validate_at_depth(&script.value, depth + 1) {
                        return false;
                    }
                }
                break;
            }
            i += 1;
        }
    }

    if cmd == "rm" {
        return !has_rm_recursive_flag(args);
    }

    if matches!(cmd.as_str(), "chmod" | "chown") {
        return !has_recursive_upper_r_flag(args);
    }

    true
}

fn executable_basename(raw: &str) -> String {
    Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(raw)
        .to_ascii_lowercase()
}

fn has_short_flag(arg: &str, needle: char) -> bool {
    arg.starts_with('-')
        && !arg.starts_with("--")
        && arg.len() > 1
        && arg[1..].chars().any(|ch| ch == needle)
}

fn has_rm_recursive_flag(args: &[Token]) -> bool {
    for arg in args {
        let s = arg.value.as_str();
        if s == "--" {
            break;
        }
        if s.eq_ignore_ascii_case("--recursive") {
            return true;
        }
        if s.starts_with('-')
            && !s.starts_with("--")
            && s[1..].chars().any(|c| c == 'r' || c == 'R')
        {
            return true;
        }
    }
    false
}

fn has_recursive_upper_r_flag(args: &[Token]) -> bool {
    for arg in args {
        let s = arg.value.as_str();
        if s == "--" {
            break;
        }
        if s.eq_ignore_ascii_case("--recursive") {
            return true;
        }
        if has_short_flag(s, 'R') {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_commands_and_arguments() {
        assert!(is_command_safe("ls -la"));
        assert!(is_command_safe("cat /etc/os-release"));
        assert!(is_command_safe("echo 'hello world' > test.txt"));
        assert!(is_command_safe("echo format"));
        assert!(is_command_safe("git diff --format=short"));
        assert!(is_command_safe("rm -- -rf"));
        assert!(is_command_safe(r#"echo "$(printf ')')""#));
        assert!(is_command_safe(r#"echo "$(echo "$(echo ok)")""#));
        assert!(is_command_safe(
            r#"bash -c 'printf "%s\n" "$1"' label -c format"#
        ));
        assert!(is_command_safe("bash script.sh -c format"));
        assert!(is_command_safe("echo $((1 + 2 * (3 + 4)))"));
        assert!(is_command_safe("command -v sudo"));
        assert!(is_command_safe("command -V mkfs"));
        assert!(is_command_safe("which sudo"));
        assert!(is_command_safe("echo ok # trailing ( comment"));
        assert!(is_command_safe("echo $(\n# comment with (\necho ok\n)"));
        assert!(is_command_safe("cat <<'EOF'\nsudo id\nunbalanced ' (\nEOF"));
        assert!(is_command_safe("echo `printf '%s' 'a\\\\b'`"));
    }

    #[test]
    fn test_destructive_and_bypass_commands() {
        assert!(!is_command_safe("sudo apt-get update"));
        assert!(!is_command_safe("s\\udo apt-get update"));
        assert!(!is_command_safe("command sudo apt-get update"));
        assert!(!is_command_safe("rm -rf /"));
        assert!(!is_command_safe("rm -fr disposable_dir"));
        assert!(!is_command_safe("rm -f -r disposable_dir"));
        assert!(!is_command_safe("rm -rfv disposable_dir"));
        assert!(!is_command_safe("rm --recursive disposable_dir"));
        assert!(!is_command_safe("r''m -rf /"));
        assert!(!is_command_safe("rm \\\n-fr /"));
        assert!(!is_command_safe("mkfs.ext4 /dev/sda1"));
        assert!(!is_command_safe("chmod 777 -R /"));
        assert!(!is_command_safe("bash -c 'rm -fr /'"));
        assert!(!is_command_safe("bash -o errexit -c 'rm -fr /'"));
        assert!(!is_command_safe("echo $(sudo id)"));
        assert!(!is_command_safe(r#"echo "$(printf ')'; sudo id)""#));
        assert!(!is_command_safe("echo $((1 + $(sudo id)))"));
        assert!(!is_command_safe("cat <<EOF\n$(sudo id)\nEOF"));
        assert!(!is_command_safe("format C:"));
        assert!(!is_command_safe(&format!(
            "echo {}",
            "a".repeat(MAX_COMMAND_LENGTH)
        )));

        let deeply_nested = format!("{}{}{}", "\"$(".repeat(500), "echo hi", ")\"".repeat(500));
        assert!(!is_command_safe(&deeply_nested));
    }
}
