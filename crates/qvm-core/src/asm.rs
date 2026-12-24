//! The assembler: turns `.qvm` source into a checked program.

use crate::Word;
use crate::isa::{Instr, Op, Operand, Program, SPECS};
use serde::Serialize;
use std::collections::BTreeMap;

pub const MAX_SOURCE_BYTES: usize = 256 * 1024;

/// A problem in the source. Lines and columns count from 1; columns count characters.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub length: usize,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}, column {}: {}", self.line, self.column, self.message)
    }
}

/// A named slot of contract state and the value it starts with.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Slot {
    pub name: String,
    pub slot: Word,
    pub initial: Word,
}

#[derive(Clone, Debug)]
pub struct Assembled {
    pub program: Program,
    /// The source line of each instruction.
    pub lines: Vec<usize>,
    pub slots: Vec<Slot>,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    line: usize,
    column: usize,
}

impl Token<'_> {
    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic { line: self.line, column: self.column, length: self.text.chars().count().max(1), message: message.into() }
    }
}

/// Splits a line into words, quoted text, `:`, `,` and `=`. A `;` starts a comment.
fn tokens(text: &str, line: usize) -> Result<Vec<Token<'_>>, Diagnostic> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().enumerate().peekable();
    while let Some((column, (start, c))) = chars.next() {
        let mut end = start + c.len_utf8();
        match c {
            ';' => break,
            c if c.is_whitespace() => continue,
            ':' | '=' => {}
            '"' => {
                let mut closed = false;
                for (_, (i, c)) in chars.by_ref() {
                    end = i + c.len_utf8();
                    if c == '"' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(Token { text: &text[start..end], line, column: column + 1 }.error("this text has no closing quote"));
                }
            }
            _ => {
                while let Some((_, (i, c))) = chars.next_if(|(_, (_, c))| !c.is_whitespace() && !matches!(c, ';' | ':' | '=' | '"')) {
                    end = i + c.len_utf8();
                }
            }
        }
        out.push(Token { text: &text[start..end], line, column: column + 1 });
    }
    Ok(out)
}

fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The closest known word, if it is close enough to be a typo.
fn suggest<'a>(word: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    // Edit distance, counting two swapped neighbours as one mistake.
    let distance = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
        let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
        for i in 0..=a.len() {
            for j in 0..=b.len() {
                d[i][j] = if i == 0 || j == 0 {
                    i + j
                } else {
                    let replace = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                    let swap =
                        if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { d[i - 2][j - 2] + 1 } else { usize::MAX };
                    replace.min(swap).min(d[i - 1][j] + 1).min(d[i][j - 1] + 1)
                };
            }
        }
        d[a.len()][b.len()]
    };
    if word.len() > 40 {
        return String::new();
    }
    known
        .into_iter()
        .map(|k| (distance(word, k), k))
        .filter(|(d, k)| *d <= 2 && *d < k.len())
        .min()
        .map_or(String::new(), |(_, k)| format!(". Did you mean `{k}`?"))
}

struct Assembler<'a> {
    accounts: &'a BTreeMap<String, Word>,
    /// Constants and slots.
    names: BTreeMap<&'a str, Word>,
    labels: BTreeMap<&'a str, usize>,
    slots: Vec<Slot>,
    code: Vec<Instr>,
    lines: Vec<usize>,
    /// Jumps whose label is resolved once the whole source has been read.
    jumps: Vec<(usize, Token<'a>)>,
}

impl<'a> Assembler<'a> {
    fn value(&self, token: Token<'a>) -> Result<Word, Diagnostic> {
        let text = token.text;
        if let Some(name) = text.strip_prefix('@') {
            return self.accounts.get(name).copied().ok_or_else(|| {
                token.error(format!("there is no account named `{name}`{}", suggest(name, self.accounts.keys().map(String::as_str))))
            });
        }
        if let Some(quoted) = text.strip_prefix('"') {
            let quoted = quoted.strip_suffix('"').unwrap_or(quoted);
            return Word::from_slice(quoted.as_bytes()).ok_or_else(|| token.error("text can be at most 32 bytes"));
        }
        if text.starts_with(|c: char| c.is_ascii_digit()) {
            return Word::parse(text).map_err(|e| token.error(e));
        }
        if text.starts_with('-') {
            return Err(token.error("numbers cannot be negative"));
        }
        self.names
            .get(text)
            .copied()
            .ok_or_else(|| token.error(format!("`{text}` is not defined{}", suggest(text, self.names.keys().copied()))))
    }

    fn define(&mut self, token: Token<'a>) -> Result<&'a str, Diagnostic> {
        if !is_name(token.text) {
            return Err(token.error("a name can use letters, digits and _, and cannot start with a digit"));
        }
        if Op::from_name(token.text).is_some() {
            return Err(token.error(format!("`{}` is an instruction and cannot be a name", token.text)));
        }
        if self.names.contains_key(token.text) || self.labels.contains_key(token.text) {
            return Err(token.error(format!("`{}` is already defined", token.text)));
        }
        Ok(token.text)
    }

    fn directive(&mut self, line: &[Token<'a>]) -> Result<(), Diagnostic> {
        match line {
            [Token { text: ".const", .. }, name, value] => {
                let (name, value) = (self.define(*name)?, self.value(*value)?);
                self.names.insert(name, value);
            }
            [Token { text: ".slot", .. }, name, rest @ ..] => {
                let initial = match rest {
                    [] => Word::ZERO,
                    [Token { text: "=", .. }, value] => self.value(*value)?,
                    _ => return Err(rest[0].error("write `.slot name` or `.slot name = value`")),
                };
                let (name, slot) = (self.define(*name)?, Word::from(self.slots.len() as u64));
                self.names.insert(name, slot);
                self.slots.push(Slot { name: name.into(), slot, initial });
            }
            [t @ Token { text: ".const", .. }, ..] => return Err(t.error("write `.const name value`")),
            [t @ Token { text: ".slot", .. }, ..] => return Err(t.error("write `.slot name` or `.slot name = value`")),
            [t, ..] => return Err(t.error(format!("unknown directive `{}`{}", t.text, suggest(t.text, [".const", ".slot"])))),
            [] => {}
        }
        Ok(())
    }

    fn emit(&mut self, op: Op, arg: Word, line: usize) {
        self.code.push(Instr { op, arg });
        self.lines.push(line);
    }

    fn line(&mut self, mut line: &[Token<'a>]) -> Result<(), Diagnostic> {
        while let [name, Token { text: ":", .. }, rest @ ..] = line {
            let label = self.define(*name)?;
            self.labels.insert(label, self.code.len());
            line = rest;
        }
        let [head, operands @ ..] = line else { return Ok(()) };
        if head.text.starts_with('.') {
            return self.directive(line);
        }
        let Some(op) = Op::from_name(head.text) else {
            return Err(head.error(format!("unknown instruction `{}`{}", head.text, suggest(head.text, SPECS.iter().map(|s| s.name)))));
        };
        let spec = op.spec();
        if let [_, extra, ..] = operands {
            return Err(extra.error(format!("{} takes at most one operand", spec.name)));
        }
        let operand = operands.first().copied();
        match (spec.operand, operand) {
            (Operand::None, None) => self.emit(op, Word::ZERO, head.line),
            (Operand::None, Some(value)) if spec.shorthand => {
                let value = self.value(value)?;
                self.emit(Op::Push, value, head.line);
                self.emit(op, Word::ZERO, head.line);
            }
            (Operand::None, Some(extra)) => return Err(extra.error(format!("{} takes no operand", spec.name))),
            (Operand::Label, Some(target)) => {
                self.jumps.push((self.code.len(), target));
                self.emit(op, Word::ZERO, head.line);
            }
            (Operand::Word, Some(value)) => {
                let value = self.value(value)?;
                self.emit(op, value, head.line);
            }
            (Operand::Small { min, max }, Some(token)) => {
                let value = self.value(token)?;
                if !value.to_u64().is_some_and(|n| (min.into()..=max.into()).contains(&n)) {
                    return Err(token.error(format!("{} takes a number from {min} to {max}", spec.name)));
                }
                self.emit(op, value, head.line);
            }
            (Operand::Label, None) => return Err(head.error(format!("{} needs a label", spec.name))),
            (Operand::Word, None) => return Err(head.error(format!("{} needs a value", spec.name))),
            (Operand::Small { min, max }, None) => {
                return Err(head.error(format!("{} needs a number from {min} to {max}", spec.name)));
            }
        }
        Ok(())
    }
}

/// Assembles source text. `accounts` gives a meaning to names written as `@alice`.
pub fn assemble(source: &str, accounts: &BTreeMap<String, Word>) -> Result<Assembled, Vec<Diagnostic>> {
    let whole = |message: String| Diagnostic { line: 1, column: 1, length: 1, message };
    if source.len() > MAX_SOURCE_BYTES {
        return Err(vec![whole(format!("the source is larger than {} KB", MAX_SOURCE_BYTES / 1024))]);
    }
    let mut a = Assembler {
        accounts,
        names: BTreeMap::new(),
        labels: BTreeMap::new(),
        slots: Vec::new(),
        code: Vec::new(),
        lines: Vec::new(),
        jumps: Vec::new(),
    };
    let mut errors = Vec::new();
    for (i, text) in source.lines().enumerate() {
        if let Err(e) = tokens(text, i + 1).and_then(|t| a.line(&t)) {
            errors.push(e);
        }
    }
    for (at, target) in std::mem::take(&mut a.jumps) {
        match a.labels.get(target.text) {
            Some(&index) if index < a.code.len() => a.code[at].arg = Word::from(index as u64),
            Some(_) => errors.push(target.error(format!("nothing follows the label `{}`", target.text))),
            None => {
                errors.push(target.error(format!("there is no label `{}`{}", target.text, suggest(target.text, a.labels.keys().copied()))))
            }
        }
    }
    if !errors.is_empty() {
        errors.sort_by_key(|e| (e.line, e.column));
        return Err(errors);
    }
    let program = Program::new(a.code).map_err(|e| vec![whole(e)])?;
    Ok(Assembled { program, lines: a.lines, slots: a.slots })
}
