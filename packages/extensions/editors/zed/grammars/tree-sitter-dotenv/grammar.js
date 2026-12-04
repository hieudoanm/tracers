/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

/**
 * Tree-sitter grammar for dotenv files.
 *
 * Line-oriented: `#` comments, optional `export ` prefix, `KEY=VALUE`
 * entries, single/double-quoted values (double quotes allow `\` escapes and
 * `${VAR}` interpolation) and bare values running to end-of-line. An inline
 * `#` inside a bare value stays part of the value — matching how most
 * dotenv loaders treat unquoted text.
 */
module.exports = grammar({
  name: 'dotenv',

  extras: ($) => [/[ \t]/],

  rules: {
    source_file: ($) => repeat(choice($.comment, $.entry, /[ \t]*\r?\n/)),

    comment: (_) => /#.*/,

    entry: ($) =>
      seq(
        optional(alias(/export[ \t]+/, $.keyword)),
        field('key', $.key),
        '=',
        optional(field('value', choice($.string, $.bare_value)))
      ),

    key: (_) => /[A-Za-z_][A-Za-z0-9_.-]*/,

    string: ($) => choice($.double_quoted_string, $.single_quoted_string),

    // `$` is excluded from the plain chunk so `${...}` reaches the
    // interpolation rule; a lone `$` falls back to the anonymous token.
    double_quoted_string: ($) =>
      seq(
        '"',
        repeat(choice(/[^"\\$\n]+/, /\$/, $.escape_sequence, $.interpolation)),
        '"'
      ),

    single_quoted_string: ($) => seq("'", repeat(/[^'\n]+/), "'"),

    escape_sequence: (_) => /\\./,

    interpolation: (_) => /\$\{[^}\n]*\}/,

    // token(prec(1)) so a bare value wins the tie against `key` (both are
    // valid right after `=` — the entry may end and a new one begin).
    // Quotes are excluded as the first char so `"..."`/`'...'` reach the
    // string rules instead of being eaten whole by the longest match.
    bare_value: (_) => token(prec(1, /[^\s#\"'\n][^\n]*/))
  }
});
