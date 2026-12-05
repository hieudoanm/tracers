package com.tracers.idea

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Port of `src/__tests__/dotenv.test.ts` from the VS Code extension. */
class DotenvParserTest {

    @Test
    fun parsesPlainKeyValueEntries() {
        val result = DotenvParser.parse("FOO=bar\nBAZ = qux \n")
        assertEquals(listOf("FOO", "BAZ"), result.entries.map { it.key })
        assertTrue(result.issues.isEmpty())
    }

    @Test
    fun skipsBlankLinesAndComments() {
        val result = DotenvParser.parse("# comment\n   # indented\n\nA=1\n")
        assertEquals(listOf("A"), result.entries.map { it.key })
        assertTrue(result.issues.isEmpty())
    }

    @Test
    fun handlesExportPrefix() {
        val result = DotenvParser.parse("export FOO=bar\n  export   BAZ=qux\n")
        assertEquals(listOf("FOO", "BAZ"), result.entries.map { it.key })
    }

    @Test
    fun reportsLinesWithoutEquals() {
        val result = DotenvParser.parse("FOO=bar\nJUST_A_WORD\n")
        assertEquals(1, result.issues.size)
        assertEquals(DotenvSeverity.ERROR, result.issues[0].severity)
        assertEquals(1, result.issues[0].span.line)
    }

    @Test
    fun reportsEmptyKeys() {
        val result = DotenvParser.parse("=orphan\n")
        assertTrue(result.issues.any { it.message.contains("missing variable name") })
    }

    @Test
    fun warnsOnKeysContainingWhitespace() {
        val result = DotenvParser.parse("MY KEY=value\n")
        assertTrue(
            result.issues.any {
                it.severity == DotenvSeverity.WARNING && it.message.contains("whitespace")
            },
        )
    }

    @Test
    fun warnsOnDuplicateKeysAndKeepsBothEntries() {
        val result = DotenvParser.parse("A=1\nB=2\nA=3\n")
        assertEquals(listOf("A", "B", "A"), result.entries.map { it.key })
        assertEquals(1, result.issues.size)
        assertEquals(DotenvSeverity.WARNING, result.issues[0].severity)
        assertTrue(result.issues[0].message.contains("line 1"))
    }

    @Test
    fun acceptsQuotedValuesIncludingInlineComments() {
        val result = DotenvParser.parse("A=\"hello world\" # note\nB='literal # not comment'\n")
        assertTrue(result.issues.isEmpty())
    }

    @Test
    fun reportsUnterminatedQuotes() {
        val result = DotenvParser.parse("A=\"never closed\nB=ok\n")
        assertTrue(result.issues.any { it.message == "unterminated quoted value" })
    }

    @Test
    fun treatsQuoteFollowedByTrailingTextAsUnterminated() {
        val result = DotenvParser.parse("A=\"x\" trailing\n")
        assertTrue(result.issues.any { it.message == "unterminated quoted value" })
    }

    @Test
    fun stripsBomAndCrlf() {
        val result = DotenvParser.parse("\uFEFFA=1\r\nB=2\r\n")
        assertEquals(listOf("A", "B"), result.entries.map { it.key })
        assertTrue(result.issues.isEmpty())
    }

    @Test
    fun keySpanCoversOnlyTheKeyText() {
        val result = DotenvParser.parse("  export MY_KEY =v\n")
        assertEquals(DotenvSpan(line = 0, start = 9, end = 15), result.entries[0].keySpan)
    }
}
