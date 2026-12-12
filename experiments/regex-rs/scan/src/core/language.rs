//! `core/scan/language.ts` and the comment specs of `core/scan/lines.ts`.

use super::pathx::extname;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lang {
    Javascript,
    Python,
    Ruby,
    Go,
    Php,
    Rust,
    Java,
    Csharp,
    C,
    Cpp,
    Kotlin,
    Swift,
    Scala,
    Dart,
    Powershell,
    Elixir,
    Objc,
    R,
    Julia,
    Clojure,
    Crystal,
    Nim,
    Vlang,
    Dlang,
    Perl,
}

impl Lang {
    /// The language's id, as `LanguageId` spells it.
    pub fn id(self) -> &'static str {
        match self {
            Lang::Javascript => "javascript",
            Lang::Python => "python",
            Lang::Ruby => "ruby",
            Lang::Go => "go",
            Lang::Php => "php",
            Lang::Rust => "rust",
            Lang::Java => "java",
            Lang::Csharp => "csharp",
            Lang::C => "c",
            Lang::Cpp => "cpp",
            Lang::Kotlin => "kotlin",
            Lang::Swift => "swift",
            Lang::Scala => "scala",
            Lang::Dart => "dart",
            Lang::Powershell => "powershell",
            Lang::Elixir => "elixir",
            Lang::Objc => "objc",
            Lang::R => "r",
            Lang::Julia => "julia",
            Lang::Clojure => "clojure",
            Lang::Crystal => "crystal",
            Lang::Nim => "nim",
            Lang::Vlang => "vlang",
            Lang::Dlang => "dlang",
            Lang::Perl => "perl",
        }
    }
}

/// `languageOf`: the language a file's extension names, lowercased the way `toLowerCase` does.
pub fn language_of(file: &str) -> Option<Lang> {
    let extension = extname(file).to_lowercase();

    Some(match extension.as_str() {
        ".js" | ".jsx" | ".mjs" | ".cjs" | ".ts" | ".tsx" | ".mts" | ".cts" | ".astro" | ".vue"
        | ".svelte" | ".marko" | ".riot" => Lang::Javascript,
        ".py" | ".pyi" => Lang::Python,
        ".rb" => Lang::Ruby,
        ".go" => Lang::Go,
        ".php" => Lang::Php,
        ".rs" => Lang::Rust,
        ".java" => Lang::Java,
        ".cs" => Lang::Csharp,
        ".c" | ".h" => Lang::C,
        ".cc" | ".cpp" | ".cxx" | ".hpp" | ".hh" | ".hxx" => Lang::Cpp,
        ".kt" | ".kts" => Lang::Kotlin,
        ".swift" => Lang::Swift,
        ".scala" | ".sc" => Lang::Scala,
        ".dart" => Lang::Dart,
        ".ps1" | ".psm1" | ".psd1" => Lang::Powershell,
        ".ex" | ".exs" => Lang::Elixir,
        ".m" | ".mm" => Lang::Objc,
        ".r" => Lang::R,
        ".jl" => Lang::Julia,
        ".clj" | ".cljs" | ".cljc" | ".edn" => Lang::Clojure,
        ".cr" => Lang::Crystal,
        ".nim" | ".nims" => Lang::Nim,
        ".v" => Lang::Vlang,
        ".d" => Lang::Dlang,
        ".pl" | ".pm" => Lang::Perl,
        _ => return None,
    })
}

/// A language's comment leaders and block delimiters.
pub struct CommentSpec {
    pub line: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
}

const C_STYLE: CommentSpec = CommentSpec {
    line: &["//"],
    block: Some(("/*", "*/")),
};
const HASH: CommentSpec = CommentSpec {
    line: &["#"],
    block: None,
};
const PHP: CommentSpec = CommentSpec {
    line: &["//", "#"],
    block: Some(("/*", "*/")),
};
const CLOJURE: CommentSpec = CommentSpec {
    line: &[";"],
    block: None,
};

/// `commentSpec`.
pub fn comment_spec(language: Lang) -> &'static CommentSpec {
    match language {
        Lang::Php => &PHP,
        Lang::Python
        | Lang::Ruby
        | Lang::Perl
        | Lang::Elixir
        | Lang::R
        | Lang::Julia
        | Lang::Crystal
        | Lang::Nim
        | Lang::Powershell => &HASH,
        Lang::Clojure => &CLOJURE,
        _ => &C_STYLE,
    }
}
