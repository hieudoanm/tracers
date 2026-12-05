package com.tracers.idea

/**
 * Pure helpers for env-key completion — Kotlin port of `src/envKeys.ts`.
 * No IntelliJ imports so it runs under plain JUnit.
 */
object DotenvKeys {

    /** Keys defined in [text], in file order, deduplicated. */
    fun extractKeys(text: String): List<String> {
        val keys = mutableListOf<String>()
        val seen = mutableSetOf<String>()
        for (entry in DotenvParser.parse(text).entries) {
            if (seen.add(entry.key)) keys += entry.key
        }
        return keys
    }

    private val KEY_POSITION_RE = Regex("""^\s*(?:export\s+)?[A-Za-z0-9_.-]*$""")

    /**
     * True when the cursor sits where a variable name is expected: only key
     * characters (plus an optional `export ` prefix) before it on the line,
     * and no `=` yet. `FOO=…`, `FOO bar`, and positions inside values are
     * false.
     */
    fun isKeyPosition(lineBeforeCursor: String): Boolean =
        KEY_POSITION_RE.matches(lineBeforeCursor)

    /**
     * Merge per-file key lists into `key → source file name` (first wins).
     * [exclude] drops keys already defined in the document being edited.
     */
    fun collectKeys(
        files: Iterable<Pair<String, List<String>>>,
        exclude: Set<String>? = null,
    ): Map<String, String> {
        val out = linkedMapOf<String, String>()
        for ((name, keys) in files) {
            for (key in keys) {
                if (exclude?.contains(key) == true || out.containsKey(key)) continue
                out[key] = name
            }
        }
        return out
    }
}
