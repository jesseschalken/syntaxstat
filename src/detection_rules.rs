use crate::metadata::Grammar;

#[derive(Clone, Copy)]
pub struct Rule {
    pub name: &'static str,
    pub file_types: &'static [&'static str],
    pub first_line_regex: Option<&'static str>,
    pub content_regex: Option<&'static str>,
}

impl Rule {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            file_types: &[],
            first_line_regex: None,
            content_regex: None,
        }
    }
    pub const fn files(mut self, types: &'static [&'static str]) -> Self {
        self.file_types = types;
        self
    }
    pub const fn first_line(mut self, regex: &'static str) -> Self {
        self.first_line_regex = Some(regex);
        self
    }
    pub const fn content(mut self, regex: &'static str) -> Self {
        self.content_regex = Some(regex);
        self
    }
    pub fn to_grammar(self) -> Grammar {
        Grammar {
            name: self.name.into(),
            file_types: Some(
                self.file_types
                    .iter()
                    .map(|value| (*value).into())
                    .collect(),
            ),
            first_line_regex: self.first_line_regex.map(str::to_owned),
            content_regex: self.content_regex.map(str::to_owned),
        }
    }
}

pub const FALLBACKS: &[Rule] = &[
    Rule::new("fsharp").files(&["fs", "fsx"]),
    Rule::new("fsharp_signature").files(&["fsi"]),
    Rule::new("starlark").files(&["bzl", "star", "bazel", "BUILD", "WORKSPACE"]),
    Rule::new("typescript").files(&["ts", "mts", "cts"]),
    Rule::new("tsx").files(&["tsx"]),
    Rule::new("swift").files(&["swift"]),
    Rule::new("perl").files(&["pl", "pm", "t", "psgi"]),
    Rule::new("objc").files(&["m", "h", "objc"]),
    Rule::new("sql").files(&["sql"]),
    Rule::new("elixir").files(&["ex", "exs"]),
    Rule::new("erlang").files(&["erl", "hrl", "escript"]),
    Rule::new("fortran").files(&["f", "for", "ftn", "f77", "f90", "f95", "f03", "f08", "f18"]),
    Rule::new("nix").files(&["nix"]),
    Rule::new("proto").files(&["proto"]),
];

pub const OVERRIDES: &[Rule] = &[
    Rule::new("python").files(&["pyi", "pyw"]).first_line(r"^#!.*\b(?:python|pypy)(?:[0-9]+(?:\.[0-9]+)*)?\b"),
    Rule::new("javascript").first_line(r"^#!.*\b(?:node|nodejs)\b"),
    Rule::new("cpp").files(&["c++", "hh", "h++", "C", "H"]).content(r"\b(?:namespace|template|class)\b|\bstd::"),
    Rule::new("fsharp").first_line(r"^#!.*\b(?:dotnet\s+fsi|fsi)\b"),
    Rule::new("c-sharp").files(&["csx"]),
    Rule::new("clojure_orchard").files(&["cljs", "cljc", "edn", "bb"]).first_line(r"^#!.*\b(?:clojure|bb)\b"),
    Rule::new("scala").files(&["sc"]).first_line(r"^#!.*\b(?:scala|amm)\b"),
    Rule::new("kotlin").first_line(r"^#!.*\b(?:kotlin|kscript)\b"),
    Rule::new("java").first_line(r"^#!.*\bjava\b"),
    Rule::new("xml").files(&["xaml", "axaml", "csproj", "fsproj", "vbproj", "props", "targets", "resx"]).first_line(r"^\s*<\?xml\b"),
    Rule::new("yaml").first_line(r"^%YAML(?:\s|$)"),
    Rule::new("ocaml").first_line(r"^#!.*\bocaml\b"),
    Rule::new("haskell").first_line(r"^#!.*\b(?:runhaskell|runghc)\b"),
    Rule::new("starlark").first_line(r"^#!.*\bstarlark\b"),
    Rule::new("swift").first_line(r"^#!.*\bswift\b"),
    Rule::new("dart").first_line(r"^#!.*\bdart\b"),
    Rule::new("perl").first_line(r"^#!.*\bperl(?:[0-9]+(?:\.[0-9]+)*)?\b"),
    Rule::new("objc").content(r"@(?:interface|implementation|protocol|class|property|end|autoreleasepool|selector|synthesize|dynamic|try|catch|finally|throw|synchronized)\b|(?m)^\s*#\s*import\b|\z"),
    Rule::new("objcpp").content(r"(?:@(?:interface|implementation|protocol|class|property)\b|#\s*import\b)[\s\S]*(?:\b(?:namespace|template)\b|\bstd::|[^@\w]class\b)|(?:\b(?:namespace|template)\b|\bstd::|(?:^|[^@\w])class\b)[\s\S]*(?:@(?:interface|implementation|protocol|class|property)\b|#\s*import\b)"),
    Rule::new("cmake").files(&["cmake.in"]),
    Rule::new("make").files(&["Makefile.am", "Makefile.in"]),
    Rule::new("lua").first_line(r"^#!.*\b(?:lua(?:[0-9]+(?:\.[0-9]+)*)?|luajit)\b"),
    Rule::new("ruby").files(&["rake", "gemspec", "Gemfile", "Rakefile", "Guardfile", "Vagrantfile", "Brewfile"]).first_line(r"^#!.*\b(?:ruby(?:[0-9]+(?:\.[0-9]+)*)?|jruby)\b"),
    Rule::new("php").files(&["php3", "php4", "php5", "php7", "php8", "phtml"]).first_line(r"^#!.*\bphp(?:[0-9]+(?:\.[0-9]+)*)?\b|^\s*<\?php\b"),
    Rule::new("bash").files(&[".profile", ".bash_login", ".bash_logout"]),
    Rule::new("powershell").files(&["psd1"]).first_line(r"^#!.*\b(?:pwsh|powershell)\b"),
    Rule::new("html").files(&["htm", "xhtml"]),
    Rule::new("r").first_line(r"^#!.*\bRscript\b"),
    Rule::new("julia").first_line(r"^#!.*\bjulia\b"),
    Rule::new("elixir").first_line(r"^#!.*\belixir\b"),
    Rule::new("erlang").first_line(r"^#!.*\bescript\b"),
    Rule::new("matlab").first_line(r"^#!.*\boctave(?:-cli)?\b").content(r"(?m)^\s*(?:%|function\b|classdef\b|(?:clear|clc|close)\b|[A-Za-z_]\w*\s*(?:=|\())|\b(?:end|endfunction)\s*$|\.[*^/]"),
    Rule::new("nix").first_line(r"^#!.*\bnix-shell\b"),
];
