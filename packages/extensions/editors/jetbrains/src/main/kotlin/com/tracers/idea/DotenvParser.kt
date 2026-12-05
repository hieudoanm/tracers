package com.tracers.idea

/**
 * Pure dotenv parser — Kotlin port of `src/dotenv.ts` in the VS Code
 * extension. No IntelliJ imports so it runs under plain JUnit.
 *
 * A "document" is a sequence of lines; each line is blank, a `#` comment,
 * an optional `export ` prefix followed by `KEY=VALUE`, or malformed.
 * Quotes follow dotenv conventions: `'...'` is literal, `"..."` allows
 * escapes and `${VAR}` interpolation. Diagnostics only flag structural
 * problems — value semantics are left to the user's dotenv library.
 */

/** Zero-based line and half-open column span within that line. */
data class DotenvSpan(val line: Int, val start: Int, val end: Int)

data class DotenvEntry(val key: String, val line: Int, val keySpan: DotenvSpan)

enum class DotenvSeverity { ERROR, WARNING }

data class DotenvIssue(val span: DotenvSpan, val message: String, val severity: DotenvSeverity)

data class DotenvParseResult(val entries: List<DotenvEntry>, val issues: List<DotenvIssue>)

private val EXPORT_RE = Regex("""^\s*export[ \t]+""")
private val KEY_VALUE_RE = Regex("""^\s*(?:export[ \t]+)?(.*?)\s*=\s*(.*)$""")
private val BLANK_OR_COMMENT_RE = Regex("""^\s*(#|$)""")
private val WHITESPACE_RE = Regex("""\s""")

private fun isBlankOrComment(line: String): Boolean = BLANK_OR_COMMENT_RE.containsMatchIn(line)

/** Returns (quoted, closed) — see the TS `unquote` for the tail rule. */
private fun unquote(value: String): Pair<Boolean, Boolean> {
    val trimmed = value.trim()
    if (trimmed.length < 2) return false to true
    val quote = trimmed[0]
    if (quote != '"' && quote != '\'') return false to true
    // A quote only counts when the closing quote is the last non-space char;
    // `"a" # comment` is closed, `"a" trailing` is not.
    val rest = trimmed.substring(1)
    val close = rest.lastIndexOf(quote)
    val tail = if (close >= 0) rest.substring(close + 1).trim() else rest.trim()
    return true to (close >= 0 && (tail.isEmpty() || tail.startsWith("#")))
}

object DotenvParser {

    /** Parse dotenv text into entries and structural issues. */
    fun parse(text: String): DotenvParseResult {
        val entries = mutableListOf<DotenvEntry>()
        val issues = mutableListOf<DotenvIssue>()
        val seen = mutableMapOf<String, Int>()

        val lines = text.removePrefix("\uFEFF").split('\n')
        lines.forEachIndexed { line, raw ->
            val body = raw.removeSuffix("\r")
            if (isBlankOrComment(body)) return@forEachIndexed

            fun lineSpan(start: Int, end: Int) = DotenvSpan(
                line = line,
                start = maxOf(0, start),
                end = minOf(body.length, maxOf(start, end)),
            )

            val m = KEY_VALUE_RE.find(body) ?: run {
                issues += DotenvIssue(
                    span = lineSpan(0, body.length),
                    message = "expected `KEY=VALUE` — comments start with # and entries need `=`",
                    severity = DotenvSeverity.ERROR,
                )
                return@forEachIndexed
            }

            val key = (m.groupValues[1]).trim()
            val eqIndex = body.indexOf('=')
            val exportLen = EXPORT_RE.find(body)?.value?.length ?: 0
            val keyStart = body.indexOf(key, exportLen)
            val value = m.groupValues[2]

            if (key.isEmpty()) {
                issues += DotenvIssue(
                    span = lineSpan(eqIndex, eqIndex + 1),
                    message = "missing variable name before `=`",
                    severity = DotenvSeverity.ERROR,
                )
                return@forEachIndexed
            }
            if (WHITESPACE_RE.containsMatchIn(key)) {
                issues += DotenvIssue(
                    span = lineSpan(keyStart, keyStart + key.length),
                    message = "key contains whitespace — loaders may read it differently: \"$key\"",
                    severity = DotenvSeverity.WARNING,
                )
            }

            val (quoted, closed) = unquote(value)
            if (quoted && !closed) {
                issues += DotenvIssue(
                    span = lineSpan(eqIndex + 1, body.length),
                    message = "unterminated quoted value",
                    severity = DotenvSeverity.ERROR,
                )
            }

            val firstLine = seen[key]
            if (firstLine != null) {
                issues += DotenvIssue(
                    span = lineSpan(keyStart, keyStart + key.length),
                    message = "duplicate key \"$key\" — first defined on line ${firstLine + 1}; dotenv loaders keep the first value",
                    severity = DotenvSeverity.WARNING,
                )
            } else {
                seen[key] = line
            }

            entries += DotenvEntry(
                key = key,
                line = line,
                keySpan = lineSpan(keyStart, keyStart + key.length),
            )
        }

        return DotenvParseResult(entries, issues)
    }
}
