//! The visual math editor's model: a formula as rows of atoms and boxes, parsed from
//! LaTeX and written back to it, with a caret and the Word-style edits.
//!
//! Every structure is a [`Group`] whose slots are rows, so moving, Tab and Backspace
//! work the same for a fraction, a root, a script or a matrix cell. LaTeX the tree does
//! not model is kept as an opaque [`Node::Raw`] and written back unchanged.

/// A row of atoms: the content of the formula or of one box.
pub(super) type Row = Vec<Node>;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    /// One typed character: a letter, digit or plain operator.
    Char(char),
    /// A control symbol or word without arguments: `\alpha`, `\leq`, `\{`.
    Sym(String),
    /// LaTeX kept as written (a comment, a stray `}`), edited only as a whole.
    Raw(String),
    Group(Group),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    pub kind: Kind,
    pub slots: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    /// A bare `{…}`.
    Brace,
    Sup,
    Sub,
    /// `\name[opt]{…}{…}`; with `opt` the first slot is the bracketed index. `text`
    /// slots hold literal text, not math.
    Cmd {
        name: String,
        opt: bool,
        text: bool,
    },
    /// `\left( … \right)`.
    Delim {
        left: String,
        right: String,
    },
    /// `\begin{name} … \end{name}`, cells row-major, `cols` per row.
    Env {
        name: String,
        cols: usize,
    },
}

/// Where the caret is: the slots walked from the root (`(node index, slot index)`) and
/// the position in that row.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Cursor {
    pub path: Vec<(usize, usize)>,
    pub pos: usize,
}

/// What a click on the typeset formula hit.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Target {
    /// The atom at `index` in the row at `path`.
    Atom {
        path: Vec<(usize, usize)>,
        index: usize,
    },
    /// An empty box.
    Slot { path: Vec<(usize, usize)> },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Formula {
    pub root: Row,
    pub cursor: Cursor,
}

/// Commands with boxes: (argument count, takes `[index]`, text mode).
fn cmd_spec(name: &str) -> Option<(usize, bool, bool)> {
    Some(match name {
        "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" | "overset"
        | "underset" | "stackrel" => (2, false, false),
        "sqrt" => (1, true, false),
        "hat" | "bar" | "vec" | "dot" | "ddot" | "tilde" | "widehat" | "widetilde" | "overline"
        | "underline" | "overbrace" | "underbrace" | "overrightarrow" | "overleftarrow"
        | "mathbb" | "mathcal" | "mathbf" | "mathrm" | "mathit" | "mathsf" | "mathtt"
        | "mathfrak" | "boldsymbol" | "operatorname" | "cancel" | "boxed" => (1, false, false),
        "text" | "textrm" | "textbf" | "textit" | "textsf" | "texttt" | "mbox" => (1, false, true),
        _ => return None,
    })
}

/// Environments edited as a grid of boxes.
fn is_grid_env(name: &str) -> bool {
    matches!(
        name,
        "matrix"
            | "pmatrix"
            | "bmatrix"
            | "Bmatrix"
            | "vmatrix"
            | "Vmatrix"
            | "smallmatrix"
            | "cases"
            | "dcases"
            | "rcases"
            | "aligned"
            | "gathered"
            | "split"
            | "align"
            | "align*"
            | "gather"
            | "gather*"
    )
}

/// Symbols a `/` does not take into its numerator: operators, relations, arrows.
const STOP_SYMS: &[&str] = &[
    r"\pm",
    r"\mp",
    r"\times",
    r"\div",
    r"\cdot",
    r"\circ",
    r"\ast",
    r"\oplus",
    r"\otimes",
    r"\cup",
    r"\cap",
    r"\setminus",
    r"\wedge",
    r"\vee",
    r"\neg",
    r"\neq",
    r"\leq",
    r"\geq",
    r"\ll",
    r"\gg",
    r"\approx",
    r"\equiv",
    r"\sim",
    r"\simeq",
    r"\cong",
    r"\propto",
    r"\in",
    r"\notin",
    r"\subset",
    r"\subseteq",
    r"\supset",
    r"\supseteq",
    r"\mid",
    r"\parallel",
    r"\perp",
    r"\to",
    r"\leftarrow",
    r"\leftrightarrow",
    r"\longrightarrow",
    r"\mapsto",
    r"\Rightarrow",
    r"\Leftarrow",
    r"\Leftrightarrow",
    r"\implies",
    r"\iff",
    r"\quad",
    r"\qquad",
    r"\,",
    r"\;",
    r"\:",
    r"\!",
];

/// Two typed characters Word's math autocorrect turns into one symbol.
const PAIRS: &[(char, char, &str)] = &[
    ('<', '=', r"\leq"),
    ('>', '=', r"\geq"),
    ('!', '=', r"\neq"),
    ('-', '>', r"\to"),
    ('=', '>', r"\Rightarrow"),
    ('<', '-', r"\leftarrow"),
    ('+', '-', r"\pm"),
];

// ---------------------------------------------------------------- parsing

#[derive(Clone, Debug, PartialEq)]
enum Token {
    /// `\word` or `\` plus one non-letter.
    Ctrl(String),
    Char(char),
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    NewRow,
    Space,
    Comment(String),
}

fn lex(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        tokens.push(match ch {
            '\\' => {
                let mut name = String::from("\\");
                match chars.peek().copied() {
                    Some(next) if next.is_ascii_alphabetic() => {
                        while let Some(&next) = chars.peek() {
                            if !next.is_ascii_alphabetic() {
                                break;
                            }
                            name.push(next);
                            chars.next();
                        }
                        // `\align*`-style starred names only matter inside \begin{…}.
                    }
                    Some('\\') => {
                        chars.next();
                        tokens.push(Token::NewRow);
                        continue;
                    }
                    Some(next) => {
                        name.push(next);
                        chars.next();
                    }
                    // A trailing backslash is a command being typed.
                    None => {}
                }
                Token::Ctrl(name)
            }
            '{' => Token::Open,
            '}' => Token::Close,
            '^' => Token::Sup,
            '_' => Token::Sub,
            '&' => Token::Amp,
            '%' => {
                let mut comment = String::from("%");
                for next in chars.by_ref() {
                    comment.push(next);
                    if next == '\n' {
                        break;
                    }
                }
                Token::Comment(comment)
            }
            ch if ch.is_whitespace() => Token::Space,
            ch => Token::Char(ch),
        });
    }
    tokens
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

/// What ends the row being parsed.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    End,
    Close,
    Right,
    Bracket,
    Cell,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn skip_space(&mut self) {
        while self.peek() == Some(&Token::Space) {
            self.at += 1;
        }
    }

    /// Parse until `stop`, leaving the stop token unconsumed (except `}` and `]`).
    fn row(&mut self, stop: Stop) -> Row {
        let mut row = Row::new();
        loop {
            let Some(token) = self.peek().cloned() else {
                return row;
            };
            match (&token, stop) {
                (Token::Close, Stop::Close) => {
                    self.at += 1;
                    return row;
                }
                (Token::Char(']'), Stop::Bracket) => {
                    self.at += 1;
                    return row;
                }
                (Token::Ctrl(name), Stop::Right) if name == r"\right" => return row,
                (Token::Amp | Token::NewRow, Stop::Cell) => return row,
                (Token::Ctrl(name), Stop::Cell) if name == r"\end" => return row,
                _ => {}
            }
            self.at += 1;
            match token {
                Token::Space => {}
                Token::Char(ch) => row.push(Node::Char(ch)),
                Token::Comment(text) => row.push(Node::Raw(text)),
                Token::Open => row.push(Node::Group(Group {
                    kind: Kind::Brace,
                    slots: vec![self.row(Stop::Close)],
                })),
                Token::Close => row.push(Node::Raw("}".into())),
                Token::Amp => row.push(Node::Raw("&".into())),
                Token::NewRow => row.push(Node::Raw(r"\\".into())),
                Token::Sup | Token::Sub => {
                    let kind = if token == Token::Sup {
                        Kind::Sup
                    } else {
                        Kind::Sub
                    };
                    let slot = self.argument();
                    row.push(Node::Group(Group {
                        kind,
                        slots: vec![slot],
                    }));
                }
                Token::Ctrl(name) => row.push(self.control(name)),
            }
        }
    }

    /// A script or command argument: a `{…}` group's content, or one token.
    fn argument(&mut self) -> Row {
        self.skip_space();
        match self.next() {
            Some(Token::Open) => self.row(Stop::Close),
            Some(Token::Char(ch)) => vec![Node::Char(ch)],
            Some(Token::Ctrl(name)) => vec![self.control(name)],
            // A script with nothing after it: an empty box to fill.
            Some(_) => {
                self.at -= 1;
                Row::new()
            }
            None => Row::new(),
        }
    }

    fn control(&mut self, name: String) -> Node {
        let bare = &name[1..];
        if let Some((args, opt_allowed, text)) = cmd_spec(bare) {
            let mut slots = Vec::new();
            let mut opt = false;
            if opt_allowed {
                self.skip_space();
                if self.peek() == Some(&Token::Char('[')) {
                    self.at += 1;
                    let index = self.row(Stop::Bracket);
                    slots.push(unwrap_brace(index));
                    opt = true;
                }
            }
            for _ in 0..args {
                if text {
                    slots.push(self.text_argument());
                } else {
                    slots.push(self.argument());
                }
            }
            return Node::Group(Group {
                kind: Kind::Cmd {
                    name: bare.to_owned(),
                    opt,
                    text,
                },
                slots,
            });
        }
        match bare {
            "left" => {
                let left = self.delimiter();
                let inner = self.row(Stop::Right);
                // Consume `\right` if it is there; a missing one closes at the end.
                let right = if matches!(self.peek(), Some(Token::Ctrl(n)) if n == r"\right") {
                    self.at += 1;
                    self.delimiter()
                } else {
                    ".".to_owned()
                };
                Node::Group(Group {
                    kind: Kind::Delim { left, right },
                    slots: vec![inner],
                })
            }
            "begin" => self.environment(),
            _ => Node::Sym(name),
        }
    }

    fn delimiter(&mut self) -> String {
        self.skip_space();
        match self.next() {
            Some(Token::Char(ch)) => ch.to_string(),
            Some(Token::Ctrl(name)) => name,
            _ => ".".to_owned(),
        }
    }

    /// Text-mode content: characters (and spaces) as written.
    fn text_argument(&mut self) -> Row {
        self.skip_space();
        match self.next() {
            Some(Token::Open) => {
                let mut row = Row::new();
                let mut depth = 0usize;
                while let Some(token) = self.next() {
                    match token {
                        Token::Close if depth == 0 => break,
                        Token::Close => {
                            depth -= 1;
                            row.push(Node::Raw("}".into()));
                        }
                        Token::Open => {
                            depth += 1;
                            row.push(Node::Raw("{".into()));
                        }
                        Token::Space => row.push(Node::Char(' ')),
                        Token::Char(ch) => row.push(Node::Char(ch)),
                        Token::Ctrl(name) => row.push(Node::Sym(name)),
                        Token::Sup => row.push(Node::Raw("^".into())),
                        Token::Sub => row.push(Node::Raw("_".into())),
                        Token::Amp => row.push(Node::Raw("&".into())),
                        Token::NewRow => row.push(Node::Raw(r"\\".into())),
                        Token::Comment(text) => row.push(Node::Raw(text)),
                    }
                }
                row
            }
            Some(Token::Char(ch)) => vec![Node::Char(ch)],
            Some(_) => {
                self.at -= 1;
                Row::new()
            }
            None => Row::new(),
        }
    }

    /// `\begin{name}`: a grid of boxes for the known environments, else raw text up to
    /// the matching `\end{name}`.
    fn environment(&mut self) -> Node {
        let start = self.at;
        let name = self.env_name();
        let Some(name) = name.filter(|name| is_grid_env(name)) else {
            // Unknown or malformed: keep the source of the whole environment.
            self.at = start;
            let mut raw = String::from(r"\begin");
            let mut depth = 1usize;
            while let Some(token) = self.next() {
                if let Token::Ctrl(ctrl) = &token {
                    if ctrl == r"\begin" {
                        depth += 1;
                    } else if ctrl == r"\end" {
                        depth -= 1;
                        if depth == 0 {
                            raw.push_str(r"\end");
                            if let Some(name) = self.env_name() {
                                raw.push('{');
                                raw.push_str(&name);
                                raw.push('}');
                            }
                            break;
                        }
                    }
                }
                raw.push_str(&token_text(&token));
            }
            return Node::Raw(raw);
        };
        let mut rows: Vec<Vec<Row>> = vec![Vec::new()];
        loop {
            let cell = unwrap_brace(self.row(Stop::Cell));
            if let Some(last) = rows.last_mut() {
                last.push(cell);
            }
            match self.next() {
                Some(Token::Amp) => {}
                Some(Token::NewRow) => rows.push(Vec::new()),
                Some(Token::Ctrl(ctrl)) if ctrl == r"\end" => {
                    self.env_name();
                    break;
                }
                _ => break,
            }
        }
        // A trailing `\\` leaves one empty row behind; it carries nothing.
        if rows.len() > 1
            && rows
                .last()
                .is_some_and(|row| row.len() == 1 && row[0].is_empty())
        {
            rows.pop();
        }
        let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let mut slots = Vec::with_capacity(rows.len() * cols);
        for mut row in rows {
            row.resize(cols, Row::new());
            slots.extend(row);
        }
        Node::Group(Group {
            kind: Kind::Env { name, cols },
            slots,
        })
    }

    /// `{name}` after `\begin` / `\end`.
    fn env_name(&mut self) -> Option<String> {
        self.skip_space();
        if self.peek() != Some(&Token::Open) {
            return None;
        }
        self.at += 1;
        let mut name = String::new();
        while let Some(token) = self.next() {
            match token {
                Token::Close => return Some(name),
                Token::Char(ch) => name.push(ch),
                other => name.push_str(&token_text(&other)),
            }
        }
        Some(name)
    }
}

/// A box holding only `{…}` is that group's box: `{} & {}` cells and `\sqrt[{}]`
/// indexes are one box each, so Tab lands inside them.
fn unwrap_brace(mut row: Row) -> Row {
    loop {
        match <[Node; 1]>::try_from(row) {
            Ok(
                [
                    Node::Group(Group {
                        kind: Kind::Brace,
                        mut slots,
                    }),
                ],
            ) => row = slots.pop().unwrap_or_default(),
            Ok([node]) => return vec![node],
            Err(row) => return row,
        }
    }
}

fn token_text(token: &Token) -> String {
    match token {
        Token::Ctrl(name) => name.clone(),
        Token::Char(ch) => ch.to_string(),
        Token::Open => "{".into(),
        Token::Close => "}".into(),
        Token::Sup => "^".into(),
        Token::Sub => "_".into(),
        Token::Amp => "&".into(),
        Token::NewRow => r"\\".into(),
        Token::Space => " ".into(),
        Token::Comment(text) => text.clone(),
    }
}

/// Parse LaTeX into rows; never fails (what it cannot model stays raw).
pub(super) fn parse(source: &str) -> Row {
    let mut parser = Parser {
        tokens: lex(source),
        at: 0,
    };
    let mut row = parser.row(Stop::End);
    // Stray `\right`, `]` and the like were left unconsumed by nested rows only; at the
    // top level everything was consumed, so this is a safety net for a stuck parser.
    while parser.at < parser.tokens.len() {
        if let Some(token) = parser.next() {
            row.push(Node::Raw(token_text(&token)));
        }
    }
    row
}

// ---------------------------------------------------------------- writing

/// How [`Writer`] decorates the LaTeX: plain for the note, with a caret and boxes for
/// the screen, or with one colour per atom for hit-testing a click.
enum Decor<'a> {
    Plain,
    Visual {
        cursor: Option<&'a Cursor>,
        caret: &'a str,
        empty: &'a str,
    },
    Hit {
        targets: Vec<Target>,
    },
}

struct Writer<'a> {
    out: String,
    decor: Decor<'a>,
    /// The last thing written was a control word, so a letter must not follow directly.
    after_word: bool,
}

impl Writer<'_> {
    fn push(&mut self, text: &str) {
        if self.after_word && text.starts_with(|ch: char| ch.is_ascii_alphabetic()) {
            self.out.push(' ');
        }
        self.out.push_str(text);
        self.after_word = text.starts_with('\\')
            && text.len() > 1
            && text.ends_with(|ch: char| ch.is_ascii_alphabetic());
    }

    /// Colour switch for hit-testing: `\color` (not `\textcolor`) keeps the spacing.
    fn mark(&mut self, target: Target) {
        if let Decor::Hit { targets } = &mut self.decor {
            targets.push(target);
            let id = targets.len();
            let code = format!(r"\color{{#{id:06x}}}");
            self.out.push_str(&code);
            self.after_word = false;
        }
    }

    fn caret_here(&self, path: &[(usize, usize)], pos: usize) -> bool {
        matches!(&self.decor, Decor::Visual { cursor: Some(cursor), .. } if cursor.path == path && cursor.pos == pos)
    }

    /// Write a math-mode snippet; inside a text command, close it around the snippet.
    fn math(&mut self, snippet: &str, text: Option<&str>) {
        match text {
            Some(name) => {
                self.out.push('}');
                self.out.push_str(snippet);
                self.out.push_str(&format!("\\{name}{{"));
                self.after_word = false;
            }
            None => self.push(snippet),
        }
    }

    fn caret(&mut self, text: Option<&str>) {
        if let Decor::Visual { caret, .. } = &self.decor {
            let caret = caret.to_string();
            self.math(&caret, text);
            self.after_word = false;
        }
    }

    fn row(&mut self, row: &Row, path: &mut Vec<(usize, usize)>, text: Option<&str>) {
        if row.is_empty() {
            let empty = match &self.decor {
                Decor::Plain => return,
                Decor::Visual { empty, .. } => empty.to_string(),
                Decor::Hit { .. } => {
                    self.mark(Target::Slot { path: path.clone() });
                    r"\square".to_owned()
                }
            };
            if self.caret_here(path, 0) {
                self.caret(text);
            }
            self.math(&empty, text);
            return;
        }
        let mut pending_caret = false;
        for (index, node) in row.iter().enumerate() {
            let script = matches!(
                node,
                Node::Group(Group {
                    kind: Kind::Sup | Kind::Sub,
                    ..
                })
            );
            if self.caret_here(path, index) {
                // A caret between a base and its script would steal the script; draw
                // it after the scripts instead.
                if script {
                    pending_caret = true;
                } else {
                    self.caret(text);
                }
            }
            if pending_caret && !script {
                self.caret(text);
                pending_caret = false;
            }
            if !script {
                self.mark(Target::Atom {
                    path: path.clone(),
                    index,
                });
            }
            self.node(node, index, path, text);
        }
        if pending_caret || self.caret_here(path, row.len()) {
            self.caret(text);
        }
    }

    fn slot(
        &mut self,
        row: &Row,
        path: &mut Vec<(usize, usize)>,
        at: (usize, usize),
        text: Option<&str>,
    ) {
        path.push(at);
        self.row(row, path, text);
        path.pop();
    }

    fn node(
        &mut self,
        node: &Node,
        index: usize,
        path: &mut Vec<(usize, usize)>,
        text: Option<&str>,
    ) {
        match node {
            Node::Char(ch) => {
                let mut buf = [0u8; 4];
                self.push(ch.encode_utf8(&mut buf));
            }
            Node::Sym(name) => self.push(name),
            Node::Raw(raw) => {
                self.out.push_str(raw);
                self.after_word = false;
            }
            Node::Group(group) => match &group.kind {
                Kind::Brace => {
                    self.push("{");
                    self.slot(&group.slots[0], path, (index, 0), text);
                    self.push("}");
                }
                Kind::Sup | Kind::Sub => {
                    // A script needs a base; at the start of a row it gets an empty one.
                    if index == 0 {
                        self.push("{}");
                    }
                    self.push(if group.kind == Kind::Sup { "^" } else { "_" });
                    let single = matches!(group.slots[0].as_slice(), [Node::Char(ch)] if ch.is_ascii_alphanumeric());
                    if single && matches!(self.decor, Decor::Plain) {
                        self.slot(&group.slots[0], path, (index, 0), text);
                    } else {
                        self.out.push('{');
                        self.after_word = false;
                        self.slot(&group.slots[0], path, (index, 0), text);
                        self.push("}");
                    }
                }
                Kind::Cmd {
                    name,
                    opt,
                    text: text_mode,
                } => {
                    self.push(&format!("\\{name}"));
                    for (slot, row) in group.slots.iter().enumerate() {
                        if *opt && slot == 0 {
                            self.push("[");
                            self.slot(row, path, (index, slot), None);
                            self.push("]");
                        } else {
                            self.out.push('{');
                            self.after_word = false;
                            let mode = text_mode.then_some(name.as_str());
                            self.slot(row, path, (index, slot), mode);
                            self.push("}");
                        }
                    }
                }
                Kind::Delim { left, right } => {
                    self.push(r"\left");
                    self.push(left);
                    self.out.push(' ');
                    self.after_word = false;
                    self.slot(&group.slots[0], path, (index, 0), None);
                    self.push(r"\right");
                    self.push(right);
                }
                Kind::Env { name, cols } => {
                    let plain = matches!(self.decor, Decor::Plain);
                    self.push(&format!(r"\begin{{{name}}}"));
                    if plain {
                        self.out.push('\n');
                    }
                    let cols = (*cols).max(1);
                    for (slot, cell) in group.slots.iter().enumerate() {
                        if slot > 0 {
                            if slot % cols == 0 {
                                self.out.push_str(if plain { " \\\\\n" } else { r" \\ " });
                            } else {
                                self.out.push_str(" & ");
                            }
                            self.after_word = false;
                        }
                        if plain && cell.is_empty() {
                            // ratex drops a last row whose final cell is empty.
                            self.push("{}");
                        } else {
                            self.slot(cell, path, (index, slot), None);
                        }
                    }
                    if plain {
                        self.out.push('\n');
                    }
                    self.push(&format!(r"\end{{{name}}}"));
                }
            },
        }
    }
}

// ---------------------------------------------------------------- the formula

impl Formula {
    /// Parse `source`, with the caret at the end.
    pub(super) fn parse(source: &str) -> Self {
        let root = parse(source);
        let pos = root.len();
        Self {
            root,
            cursor: Cursor {
                path: Vec::new(),
                pos,
            },
        }
    }

    /// The LaTeX for the note.
    pub(super) fn latex(&self) -> String {
        self.write(Decor::Plain).0
    }

    /// The LaTeX for the screen: `caret` at the cursor (when shown) and `empty` in each
    /// empty box. Both are LaTeX snippets.
    pub(super) fn visual_latex(&self, show_caret: bool, caret: &str, empty: &str) -> String {
        self.write(Decor::Visual {
            cursor: show_caret.then_some(&self.cursor),
            caret,
            empty,
        })
        .0
    }

    /// The LaTeX for hit-testing: atom `n` is drawn in colour `#n` (1-based).
    pub(super) fn hit_latex(&self) -> (String, Vec<Target>) {
        let (out, decor) = self.write(Decor::Hit {
            targets: Vec::new(),
        });
        match decor {
            Decor::Hit { targets } => (out, targets),
            _ => (out, Vec::new()),
        }
    }

    fn write<'a>(&self, decor: Decor<'a>) -> (String, Decor<'a>) {
        let mut writer = Writer {
            out: String::new(),
            decor,
            after_word: false,
        };
        let mut path = Vec::new();
        writer.row(&self.root, &mut path, None);
        (writer.out, writer.decor)
    }

    /// Put the caret where a click landed: before or after an atom, or in an empty box.
    pub(super) fn place(&mut self, target: &Target, after: bool) {
        let cursor = match target {
            Target::Atom { path, index } => Cursor {
                path: path.clone(),
                pos: index + usize::from(after),
            },
            Target::Slot { path } => Cursor {
                path: path.clone(),
                pos: 0,
            },
        };
        if self
            .row_at(&cursor.path)
            .is_some_and(|row| cursor.pos <= row.len())
        {
            self.cursor = cursor;
        }
    }

    fn row_at(&self, path: &[(usize, usize)]) -> Option<&Row> {
        let mut row = &self.root;
        for &(index, slot) in path {
            match row.get(index)? {
                Node::Group(group) => row = group.slots.get(slot)?,
                _ => return None,
            }
        }
        Some(row)
    }

    fn row_at_mut(&mut self, path: &[(usize, usize)]) -> Option<&mut Row> {
        let mut row = &mut self.root;
        for &(index, slot) in path {
            match row.get_mut(index)? {
                Node::Group(group) => row = group.slots.get_mut(slot)?,
                _ => return None,
            }
        }
        Some(row)
    }

    fn group_at(&self, parent: &[(usize, usize)], index: usize) -> Option<&Group> {
        match self.row_at(parent)?.get(index)? {
            Node::Group(group) => Some(group),
            _ => None,
        }
    }

    fn group_at_mut(&mut self, parent: &[(usize, usize)], index: usize) -> Option<&mut Group> {
        match self.row_at_mut(parent)?.get_mut(index)? {
            Node::Group(group) => Some(group),
            _ => None,
        }
    }

    fn row_len(&self) -> usize {
        self.row_at(&self.cursor.path).map_or(0, Vec::len)
    }

    /// The caret's row holds text, not math.
    fn in_text(&self) -> bool {
        let Some((&(index, _), parent)) = self.cursor.path.split_last() else {
            return false;
        };
        matches!(
            self.group_at(parent, index),
            Some(Group {
                kind: Kind::Cmd { text: true, .. },
                ..
            })
        )
    }

    fn insert_nodes(&mut self, nodes: Vec<Node>) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let count = nodes.len();
        if let Some(row) = self.row_at_mut(&path) {
            let at = pos.min(row.len());
            row.splice(at..at, nodes);
            self.cursor.pos = at + count;
        }
    }

    /// Insert LaTeX (a gallery item) at the caret; the caret goes to its first empty box.
    pub(super) fn insert_latex(&mut self, latex: &str) {
        let nodes = parse(latex);
        let start = self.cursor.pos.min(self.row_len());
        let count = nodes.len();
        self.insert_nodes(nodes);
        let path = self.cursor.path.clone();
        for index in start..start + count {
            let mut at = path.clone();
            if let Some(found) = self.first_empty_slot(&mut at, index) {
                self.cursor = found;
                return;
            }
        }
    }

    /// The first empty box inside the node at `index` of the row at `path`.
    fn first_empty_slot(&self, path: &mut Vec<(usize, usize)>, index: usize) -> Option<Cursor> {
        let group = self.group_at(path, index)?.clone();
        for (slot, row) in group.slots.iter().enumerate() {
            path.push((index, slot));
            if row.is_empty() {
                return Some(Cursor {
                    path: path.clone(),
                    pos: 0,
                });
            }
            for inner in 0..row.len() {
                if let Some(found) = self.first_empty_slot(path, inner) {
                    return Some(found);
                }
            }
            path.pop();
        }
        None
    }

    /// One typed character, with Word's shortcuts: `/` fraction, `^` `_` scripts,
    /// `\name` + space, and the two-character symbols.
    pub(super) fn type_char(&mut self, ch: char) {
        let text = self.in_text();
        if text {
            self.insert_nodes(vec![Node::Char(ch)]);
            return;
        }
        if !ch.is_ascii_alphabetic() {
            self.autocorrect_word();
        }
        match ch {
            ' ' => {}
            '/' => self.fraction(),
            '^' => self.script(Kind::Sup),
            '_' => self.script(Kind::Sub),
            '{' | '}' | '%' | '#' | '&' | '$' => {
                self.insert_nodes(vec![Node::Sym(format!("\\{ch}"))])
            }
            '~' => self.insert_nodes(vec![Node::Sym(r"\sim".into())]),
            ch => {
                self.insert_nodes(vec![Node::Char(ch)]);
                self.autocorrect_pair();
            }
        }
    }

    /// `<` then `=` becomes `≤`, and the other pairs in [`PAIRS`].
    fn autocorrect_pair(&mut self) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let Some(row) = self.row_at_mut(&path) else {
            return;
        };
        if pos < 2 {
            return;
        }
        let (Node::Char(first), Node::Char(second)) = (&row[pos - 2], &row[pos - 1]) else {
            return;
        };
        if let Some((_, _, sym)) = PAIRS.iter().find(|(a, b, _)| a == first && b == second) {
            row.splice(pos - 2..pos, [Node::Sym((*sym).to_owned())]);
            self.cursor.pos = pos - 1;
        }
    }

    /// `\name` just typed: a structure with empty boxes, or a symbol when LaTeX knows it.
    fn autocorrect_word(&mut self) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let Some(row) = self.row_at(&path) else {
            return;
        };
        let mut start = pos;
        while start > 0 && matches!(row[start - 1], Node::Char(ch) if ch.is_ascii_alphabetic()) {
            start -= 1;
        }
        if start == 0 || start == pos || row[start - 1] != Node::Char('\\') {
            return;
        }
        let name: String = row[start..pos]
            .iter()
            .filter_map(|node| match node {
                Node::Char(ch) => Some(*ch),
                _ => None,
            })
            .collect();
        let replacement = if let Some((args, _, text)) = cmd_spec(&name) {
            Node::Group(Group {
                kind: Kind::Cmd {
                    name: name.clone(),
                    opt: false,
                    text,
                },
                slots: vec![Row::new(); args],
            })
        } else if ratex_parser::parser::parse(&format!("\\{name}")).is_ok() {
            Node::Sym(format!("\\{name}"))
        } else {
            return;
        };
        let group = matches!(replacement, Node::Group(_));
        if let Some(row) = self.row_at_mut(&path) {
            row.splice(start - 1..pos, [replacement]);
        }
        self.cursor.pos = start;
        if group {
            self.cursor.path.push((start - 1, 0));
            self.cursor.pos = 0;
        }
    }

    /// `/`: the term before the caret becomes the numerator; the caret goes below.
    fn fraction(&mut self) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let Some(row) = self.row_at_mut(&path) else {
            return;
        };
        let pos = pos.min(row.len());
        let mut start = pos;
        let mut strip = false;
        if pos > 0 && row[pos - 1] == Node::Char(')') {
            // Word takes a whole parenthesised term and drops its parentheses: (a+b)/2.
            let mut depth = 0usize;
            for at in (0..pos).rev() {
                match row[at] {
                    Node::Char(')') => depth += 1,
                    Node::Char('(') => {
                        depth -= 1;
                        if depth == 0 {
                            start = at;
                            strip = true;
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        if !strip {
            while start > 0 && is_operand(&row[start - 1]) {
                start -= 1;
            }
        }
        let mut numerator: Row = row.drain(start..pos).collect();
        if strip {
            numerator.remove(0);
            numerator.pop();
        }
        // Word drops the parentheses around a numerator: (a+b)/2.
        if let [
            Node::Group(Group {
                kind: Kind::Delim { left, right },
                slots,
            }),
        ] = numerator.as_slice()
            && left == "("
            && right == ")"
        {
            numerator = slots[0].clone();
        }
        row.insert(
            start,
            Node::Group(Group {
                kind: Kind::Cmd {
                    name: "frac".into(),
                    opt: false,
                    text: false,
                },
                slots: vec![numerator, Row::new()],
            }),
        );
        let numerator_empty = matches!(&row[start], Node::Group(g) if g.slots[0].is_empty());
        self.cursor
            .path
            .push((start, usize::from(!numerator_empty)));
        self.cursor.pos = 0;
    }

    /// `^` / `_`: a script box after the caret (or into the one already there).
    fn script(&mut self, kind: Kind) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let Some(row) = self.row_at_mut(&path) else {
            return;
        };
        let pos = pos.min(row.len());
        // `x_i` then `^`: both scripts sit after the base; reuse a matching one.
        for at in [pos, pos.wrapping_sub(1)] {
            if let Some(Node::Group(group)) = row.get(at)
                && group.kind == kind
            {
                let len = group.slots[0].len();
                self.cursor.path.push((at, 0));
                self.cursor.pos = len;
                return;
            }
        }
        row.insert(
            pos,
            Node::Group(Group {
                kind,
                slots: vec![Row::new()],
            }),
        );
        self.cursor.path.push((pos, 0));
        self.cursor.pos = 0;
    }

    pub(super) fn move_end(&mut self) {
        self.cursor.pos = self.row_len();
    }

    pub(super) fn move_right(&mut self) {
        let pos = self.cursor.pos;
        let len = self.row_len();
        if pos < len {
            let path = self.cursor.path.clone();
            if self
                .group_at(&path, pos)
                .is_some_and(|g| !g.slots.is_empty())
            {
                self.cursor.path.push((pos, 0));
                self.cursor.pos = 0;
            } else {
                self.cursor.pos += 1;
            }
            return;
        }
        let Some((index, slot)) = self.cursor.path.pop() else {
            return;
        };
        let slots = self
            .group_at(&self.cursor.path, index)
            .map_or(0, |g| g.slots.len());
        if slot + 1 < slots {
            self.cursor.path.push((index, slot + 1));
            self.cursor.pos = 0;
        } else {
            self.cursor.pos = index + 1;
        }
    }

    pub(super) fn move_left(&mut self) {
        let pos = self.cursor.pos;
        if pos > 0 {
            let path = self.cursor.path.clone();
            if let Some(group) = self
                .group_at(&path, pos - 1)
                .filter(|g| !g.slots.is_empty())
            {
                let last = group.slots.len() - 1;
                let len = group.slots[last].len();
                self.cursor.path.push((pos - 1, last));
                self.cursor.pos = len;
            } else {
                self.cursor.pos -= 1;
            }
            return;
        }
        let Some((index, slot)) = self.cursor.path.pop() else {
            return;
        };
        if slot > 0 {
            let len = self
                .group_at(&self.cursor.path, index)
                .map_or(0, |g| g.slots[slot - 1].len());
            self.cursor.path.push((index, slot - 1));
            self.cursor.pos = len;
        } else {
            self.cursor.pos = index;
        }
    }

    /// Up / Down between stacked boxes: numerator and denominator, root index and
    /// radicand, matrix rows. Returns whether the caret moved.
    pub(super) fn move_vertical(&mut self, down: bool) -> bool {
        for level in (0..self.cursor.path.len()).rev() {
            let (index, slot) = self.cursor.path[level];
            let Some(group) = self.group_at(&self.cursor.path[..level], index) else {
                continue;
            };
            let target = match &group.kind {
                Kind::Cmd { name, opt, .. } if group.slots.len() == 2 => {
                    let stacked = *opt || name != "sqrt";
                    match (stacked, down, slot) {
                        (true, true, 0) => Some(1),
                        (true, false, 1) => Some(0),
                        _ => None,
                    }
                }
                Kind::Env { cols, .. } => {
                    let cols = (*cols).max(1);
                    if down && slot + cols < group.slots.len() {
                        Some(slot + cols)
                    } else if !down && slot >= cols {
                        Some(slot - cols)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(target) = target {
                let len = group.slots[target].len();
                let pos = if level + 1 == self.cursor.path.len() {
                    self.cursor.pos.min(len)
                } else {
                    len
                };
                self.cursor.path.truncate(level);
                self.cursor.path.push((index, target));
                self.cursor.pos = pos;
                return true;
            }
        }
        false
    }

    /// Every box in document order, as paths.
    fn all_slots(&self) -> Vec<Vec<(usize, usize)>> {
        fn walk(row: &Row, path: &mut Vec<(usize, usize)>, out: &mut Vec<Vec<(usize, usize)>>) {
            for (index, node) in row.iter().enumerate() {
                if let Node::Group(group) = node {
                    for (slot, inner) in group.slots.iter().enumerate() {
                        path.push((index, slot));
                        out.push(path.clone());
                        walk(inner, path, out);
                        path.pop();
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// Tab / Shift+Tab: the next or previous box, caret at its end. Tab past the last
    /// box leaves the structures; returns false when there was nowhere to go.
    pub(super) fn next_box(&mut self, back: bool) -> bool {
        let key = |path: &[(usize, usize)], pos: usize| -> Vec<usize> {
            let mut key: Vec<usize> = path.iter().flat_map(|&(i, s)| [i, s]).collect();
            key.push(pos);
            key
        };
        let here = key(&self.cursor.path, self.cursor.pos);
        let slots = self.all_slots();
        let pick = if back {
            slots.iter().rev().find(|path| {
                key(path, 0) < here
                    && **path != self.cursor.path
                    && !self.cursor.path.starts_with(path)
            })
        } else {
            slots.iter().find(|path| key(path, 0) > here)
        };
        match pick {
            Some(path) => {
                let len = self.row_at(path).map_or(0, Vec::len);
                self.cursor = Cursor {
                    path: path.clone(),
                    pos: len,
                };
                true
            }
            None if !back && !self.cursor.path.is_empty() => {
                let index = self.cursor.path[0].0;
                self.cursor = Cursor {
                    path: Vec::new(),
                    pos: index + 1,
                };
                true
            }
            None => false,
        }
    }

    pub(super) fn backspace(&mut self) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        if pos > 0 {
            match self.group_at(&path, pos - 1) {
                Some(group) if !group_is_empty(group) => self.move_left(),
                _ => {
                    if let Some(row) = self.row_at_mut(&path) {
                        row.remove(pos - 1);
                    }
                    self.cursor.pos -= 1;
                }
            }
            return;
        }
        let Some((&(index, _), parent)) = path.split_last() else {
            return;
        };
        if self.group_at(parent, index).is_some_and(group_is_empty) {
            if let Some(row) = self.row_at_mut(parent) {
                row.remove(index);
            }
            self.cursor = Cursor {
                path: parent.to_vec(),
                pos: index,
            };
        } else {
            self.move_left();
        }
    }

    pub(super) fn delete(&mut self) {
        let pos = self.cursor.pos;
        let path = self.cursor.path.clone();
        let len = self.row_len();
        if pos < len {
            match self.group_at(&path, pos) {
                Some(group) if !group_is_empty(group) => self.move_right(),
                _ => {
                    if let Some(row) = self.row_at_mut(&path) {
                        row.remove(pos);
                    }
                }
            }
            return;
        }
        let Some((&(index, _), parent)) = path.split_last() else {
            return;
        };
        if self.group_at(parent, index).is_some_and(group_is_empty) {
            if let Some(row) = self.row_at_mut(parent) {
                row.remove(index);
            }
            self.cursor = Cursor {
                path: parent.to_vec(),
                pos: index,
            };
        } else {
            self.move_right();
        }
    }

    /// The innermost grid around the caret: its level in the path, rows, cols, and the
    /// caret's cell.
    fn grid(&self) -> Option<(usize, usize, usize, usize, usize)> {
        for level in (0..self.cursor.path.len()).rev() {
            let (index, slot) = self.cursor.path[level];
            if let Some(Group {
                kind: Kind::Env { cols, .. },
                slots,
            }) = self.group_at(&self.cursor.path[..level], index)
            {
                let cols = (*cols).max(1);
                return Some((level, slots.len() / cols, cols, slot / cols, slot % cols));
            }
        }
        None
    }

    pub(super) fn in_grid(&self) -> bool {
        self.grid().is_some()
    }

    /// Change the caret's grid: add or remove a row or column next to the caret's cell.
    pub(super) fn grid_edit(&mut self, edit: GridEdit) -> bool {
        let Some((level, rows, cols, row, col)) = self.grid() else {
            return false;
        };
        let index = self.cursor.path[level].0;
        let parent = self.cursor.path[..level].to_vec();
        let Some(group) = self.group_at_mut(&parent, index) else {
            return false;
        };
        let Kind::Env { cols: stored, .. } = &mut group.kind else {
            return false;
        };
        let (target_row, target_col, new_cols) = match edit {
            GridEdit::AddRow => {
                let at = (row + 1) * cols;
                group.slots.splice(at..at, vec![Row::new(); cols]);
                (row + 1, 0, cols)
            }
            GridEdit::AddColumn => {
                for r in (0..rows).rev() {
                    group.slots.insert(r * cols + col + 1, Row::new());
                }
                *stored = cols + 1;
                (row, col + 1, cols + 1)
            }
            GridEdit::RemoveRow if rows > 1 => {
                group.slots.drain(row * cols..(row + 1) * cols);
                (row.min(rows - 2), col, cols)
            }
            GridEdit::RemoveColumn if cols > 1 => {
                for r in (0..rows).rev() {
                    group.slots.remove(r * cols + col);
                }
                *stored = cols - 1;
                (row, col.min(cols - 2), cols - 1)
            }
            _ => return false,
        };
        let slot = target_row * new_cols + target_col;
        let len = group.slots.get(slot).map_or(0, Vec::len);
        self.cursor.path.truncate(level);
        self.cursor.path.push((index, slot));
        self.cursor.pos = len;
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum GridEdit {
    AddRow,
    AddColumn,
    RemoveRow,
    RemoveColumn,
}

fn group_is_empty(group: &Group) -> bool {
    group.slots.iter().all(Vec::is_empty)
}

/// Whether `/` takes this atom into its numerator.
fn is_operand(node: &Node) -> bool {
    match node {
        Node::Char(ch) => ch.is_alphanumeric() || matches!(ch, '.' | '\'' | '!'),
        Node::Sym(name) => !STOP_SYMS.contains(&name.as_str()),
        Node::Raw(_) => false,
        Node::Group(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn typed(keys: &str) -> Formula {
        let mut formula = Formula::default();
        for ch in keys.chars() {
            formula.type_char(ch);
        }
        formula
    }

    #[test]
    fn typing_builds_fractions_scripts_and_symbols() {
        let mut f = typed("1/2");
        assert_eq!(f.latex(), r"\frac{1}{2}");
        f.move_right();
        f.type_char('+');
        assert_eq!(f.latex(), r"\frac{1}{2}+");

        assert_eq!(typed("x^2").latex(), "x^2");
        assert_eq!(typed("a_i").latex(), "a_i");
        assert_eq!(typed("(a+b)/2").latex(), r"\frac{a+b}{2}");
        assert_eq!(typed("a+b/2").latex(), r"a+\frac{b}{2}");
        assert_eq!(typed("/").latex(), r"\frac{}{}");
        assert_eq!(typed(r"\alpha x").latex(), r"\alpha x");
        assert_eq!(typed("a<=b").latex(), r"a\leq b");
        assert_eq!(typed("x->y").latex(), r"x\to y");
        assert_eq!(typed(r"\sqrt x").latex(), r"\sqrt{x}");
        assert_eq!(typed(r"\nosuch ").latex(), r"\nosuch");
    }

    #[test]
    fn gallery_structures_put_the_caret_in_their_first_box() {
        let mut f = Formula::default();
        f.insert_latex(r"\frac{}{}");
        f.type_char('a');
        assert!(f.move_vertical(true), "Down goes to the denominator");
        f.type_char('b');
        f.move_right();
        f.type_char('c');
        assert_eq!(f.latex(), r"\frac{a}{b}c");

        let mut f = Formula::default();
        f.insert_latex(r"\sum_{}^{}");
        f.type_char('i');
        assert!(f.next_box(false));
        f.type_char('n');
        assert_eq!(f.latex(), r"\sum_i^n");
    }

    #[test]
    fn tab_walks_boxes_and_leaves_at_the_end() {
        let mut f = Formula::default();
        f.insert_latex(r"\frac{}{}");
        f.type_char('a');
        assert!(f.next_box(false));
        f.type_char('b');
        assert!(f.next_box(false), "Tab leaves the fraction");
        assert!(f.cursor.path.is_empty());
        f.type_char('=');
        assert_eq!(f.latex(), r"\frac{a}{b}=");
        assert!(f.next_box(true), "Shift+Tab goes back into the denominator");
        assert_eq!(f.cursor.path, vec![(0, 1)]);
        assert!(f.next_box(true));
        assert_eq!(f.cursor.path, vec![(0, 0)]);
    }

    #[test]
    fn arrows_enter_and_leave_structures() {
        let mut f = Formula::parse(r"a\frac{b}{c}d");
        f.cursor = Cursor {
            path: vec![],
            pos: 1,
        };
        f.move_right();
        assert_eq!(
            f.cursor,
            Cursor {
                path: vec![(1, 0)],
                pos: 0
            }
        );
        f.move_right();
        f.move_right();
        assert_eq!(
            f.cursor,
            Cursor {
                path: vec![(1, 1)],
                pos: 0
            }
        );
        f.move_right();
        f.move_right();
        assert_eq!(
            f.cursor,
            Cursor {
                path: vec![],
                pos: 2
            }
        );
        f.move_left();
        assert_eq!(
            f.cursor,
            Cursor {
                path: vec![(1, 1)],
                pos: 1
            }
        );
        assert!(f.move_vertical(false));
        assert_eq!(
            f.cursor,
            Cursor {
                path: vec![(1, 0)],
                pos: 1
            }
        );
    }

    #[test]
    fn backspace_removes_empty_structures_and_steps_into_full_ones() {
        let mut f = Formula::default();
        f.insert_latex(r"\frac{}{}");
        f.backspace();
        assert!(f.root.is_empty(), "an empty fraction goes");

        let mut f = typed("1/2");
        f.move_right();
        f.backspace();
        assert_eq!(
            f.cursor.path,
            vec![(0, 1)],
            "a full fraction is stepped into"
        );
        f.backspace();
        f.backspace();
        f.backspace();
        f.backspace();
        assert_eq!(f.latex(), "", "emptied, it goes too");
    }

    #[test]
    fn tab_fills_a_gallery_matrix_cell_by_cell() {
        let mut f = Formula::default();
        f.insert_latex("\\begin{pmatrix}\n{} & {} \\\\\n{} & {}\n\\end{pmatrix}");
        for ch in ['a', 'b', 'c', 'd'] {
            f.type_char(ch);
            f.next_box(false);
        }
        assert_eq!(
            f.latex(),
            "\\begin{pmatrix}\na & b \\\\\nc & d\n\\end{pmatrix}"
        );
    }

    #[test]
    fn grids_grow_and_shrink() {
        let mut f = Formula::default();
        f.insert_latex("\\begin{pmatrix}\n{} & {} \\\\\n{} & {}\n\\end{pmatrix}");
        assert!(f.in_grid());
        assert!(f.grid_edit(GridEdit::AddColumn));
        assert!(f.grid_edit(GridEdit::AddRow));
        let Node::Group(group) = &f.root[0] else {
            panic!("a matrix");
        };
        assert_eq!(group.slots.len(), 9);
        assert_eq!(
            group.kind,
            Kind::Env {
                name: "pmatrix".into(),
                cols: 3
            }
        );
        assert!(f.grid_edit(GridEdit::RemoveRow));
        assert!(f.grid_edit(GridEdit::RemoveColumn));
        let Node::Group(group) = &f.root[0] else {
            panic!("a matrix");
        };
        assert_eq!(group.slots.len(), 4);
        assert!(f.latex().starts_with("\\begin{pmatrix}\n"));
    }

    #[test]
    fn unknown_latex_round_trips_as_raw() {
        for source in [
            r"\begin{array}{cc} a & b \end{array}",
            r"x % note",
            r"\color{red}{x}",
            r"\mathbb{R}^n",
            r"\left( \frac{a}{b} \right)",
            r"\sqrt[3]{x}",
            r"\text{if } x",
        ] {
            let latex = Formula::parse(source).latex();
            assert_eq!(Formula::parse(&latex).latex(), latex, "{source}");
            assert!(
                ratex_parser::parser::parse(&latex).is_ok(),
                "{source} -> {latex}"
            );
        }
        assert_eq!(Formula::parse(r"\text{if } x").latex(), r"\text{if }x");
    }

    #[test]
    fn decorated_latex_typesets() {
        let mut f = Formula::default();
        f.insert_latex("\\begin{pmatrix}\n{} & {} \\\\\n{} & {}\n\\end{pmatrix}");
        f.type_char('1');
        let visual = f.visual_latex(true, r"\mathrlap{\rule{0.05em}{1em}}", r"\square");
        assert!(ratex_parser::parser::parse(&visual).is_ok(), "{visual}");
        let (hit, targets) = f.hit_latex();
        assert!(ratex_parser::parser::parse(&hit).is_ok(), "{hit}");
        assert!(targets.iter().any(|t| matches!(t, Target::Slot { .. })));
        let mut f = typed("x^2");
        f.cursor = Cursor {
            path: vec![],
            pos: 1,
        };
        let visual = f.visual_latex(true, "|", r"\square");
        assert!(
            visual.starts_with("x^"),
            "the caret does not split base and script: {visual}"
        );
    }

    fn arb_row(depth: u32) -> impl Strategy<Value = Row> {
        let leaf = prop_oneof![
            prop::char::range('a', 'z').prop_map(Node::Char),
            prop::char::range('0', '9').prop_map(Node::Char),
            prop::sample::select(vec!['+', '-', '=', '<', '(', ')']).prop_map(Node::Char),
            prop::sample::select(vec![r"\alpha", r"\pi", r"\leq", r"\infty"])
                .prop_map(|s| Node::Sym(s.to_owned())),
        ];
        let node = leaf.prop_recursive(depth, 24, 3, |inner| {
            let row = prop::collection::vec(inner, 0..3);
            prop_oneof![
                (row.clone(), row.clone()).prop_map(|(a, b)| Node::Group(Group {
                    kind: Kind::Cmd {
                        name: "frac".into(),
                        opt: false,
                        text: false
                    },
                    slots: vec![a, b],
                })),
                row.clone().prop_map(|a| Node::Group(Group {
                    kind: Kind::Cmd {
                        name: "sqrt".into(),
                        opt: false,
                        text: false
                    },
                    slots: vec![a],
                })),
                row.clone().prop_map(|a| Node::Group(Group {
                    kind: Kind::Brace,
                    slots: vec![a]
                })),
                prop::collection::vec(row, 4).prop_map(|cells| Node::Group(Group {
                    kind: Kind::Env {
                        name: "pmatrix".into(),
                        cols: 2
                    },
                    slots: cells,
                })),
            ]
        });
        prop::collection::vec(node, 0..5)
    }

    proptest! {
        #[test]
        fn written_latex_parses_back_to_the_same_latex(row in arb_row(3)) {
            // One parse may drop a redundant `{…}` around a whole box; after that the
            // LaTeX is a fixed point, and it always typesets.
            let formula = Formula { root: row, cursor: Cursor::default() };
            let latex = Formula::parse(&formula.latex()).latex();
            prop_assert_eq!(Formula::parse(&latex).latex(), latex.clone());
            prop_assert!(ratex_parser::parser::parse(&latex).is_ok(), "{}", latex);
        }

        #[test]
        fn edits_never_panic_and_keep_a_valid_caret(keys in prop::collection::vec(0u8..12, 0..40)) {
            let mut f = Formula::default();
            for key in keys {
                match key {
                    0 => f.type_char('x'),
                    1 => f.type_char('/'),
                    2 => f.type_char('^'),
                    3 => f.type_char('+'),
                    4 => f.move_left(),
                    5 => f.move_right(),
                    6 => { f.move_vertical(key % 2 == 0); }
                    7 => { f.next_box(false); }
                    8 => { f.next_box(true); }
                    9 => f.backspace(),
                    10 => f.delete(),
                    _ => f.insert_latex(r"\begin{pmatrix}{} & {} \\ {} & {}\end{pmatrix}"),
                }
                prop_assert!(f.row_at(&f.cursor.path).is_some_and(|row| f.cursor.pos <= row.len()));
            }
        }
    }
}
