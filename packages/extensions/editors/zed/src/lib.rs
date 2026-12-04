use zed_extension_api as zed;

/// Tracers Dotenv is a declarative Zed extension: a tree-sitter grammar
/// (`grammars/tree-sitter-dotenv`) plus a language configuration
/// (`languages/dotenv`) registered through `extension.toml`. There is no
/// Rust-side behaviour — every Zed extension still needs a wasm entry
/// point, so this is a minimal `Extension` impl.
pub struct DotenvExtension;

impl zed::Extension for DotenvExtension {
    fn new() -> Self {
        Self
    }
}

zed::register_extension!(DotenvExtension);
