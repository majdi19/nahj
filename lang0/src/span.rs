//! Source files and spans. Spans are byte offsets into a file's text.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct FileId(pub u32);

#[derive(Clone, Copy, Debug, Eq, Hash, Default)]
pub struct Span {
    pub file: FileId,
    pub start: u32,
    pub end: u32,
}

thread_local! {
    static IGNORE_SPANS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` with every `Span` comparing equal to every other, so two ASTs compare equal when only positions differ
/// (the formatter's "same program" check). This replaces comparing `{:?}` dumps of the AST, which kept a Debug
/// implementation for every AST type in the binary.
pub fn ignoring_spans<R>(f: impl FnOnce() -> R) -> R {
    let old = IGNORE_SPANS.with(|c| c.replace(true));
    let r = f();
    IGNORE_SPANS.with(|c| c.set(old));
    r
}

impl PartialEq for Span {
    fn eq(&self, o: &Span) -> bool {
        (self.file == o.file && self.start == o.start && self.end == o.end) || IGNORE_SPANS.with(|c| c.get())
    }
}

impl Span {
    pub fn new(file: FileId, start: usize, end: usize) -> Self {
        Span { file, start: start as u32, end: end as u32 }
    }
    /// Smallest span covering both.
    pub fn to(self, other: Span) -> Span {
        Span { file: self.file, start: self.start.min(other.start), end: self.end.max(other.end) }
    }
}

pub struct SourceFile {
    pub name: String,
    pub text: String,
}

#[derive(Default)]
pub struct SourceMap {
    pub files: Vec<SourceFile>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> FileId {
        self.files.push(SourceFile { name: name.into(), text: text.into() });
        FileId(self.files.len() as u32 - 1)
    }
    pub fn get(&self, id: FileId) -> &SourceFile {
        // a span of a file this map does not have (a table of examples, a probe) reads as an empty file
        static EMPTY: SourceFile = SourceFile { name: String::new(), text: String::new() };
        self.files.get(id.0 as usize).unwrap_or(&EMPTY)
    }
    /// 1-based (line, column-in-chars) of a byte offset.
    pub fn line_col(&self, id: FileId, offset: u32) -> (usize, usize) {
        let text = &self.get(id).text;
        let off = (offset as usize).min(text.len());
        let before = &text[..off];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
        let col = text[line_start..off].chars().count() + 1;
        (line, col)
    }
    /// Text of a 1-based line (without the newline).
    pub fn line_text(&self, id: FileId, line: usize) -> &str {
        self.get(id).text.lines().nth(line - 1).unwrap_or("")
    }
}
