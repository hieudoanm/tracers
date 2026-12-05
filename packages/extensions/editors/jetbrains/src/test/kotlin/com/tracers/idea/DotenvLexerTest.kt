package com.tracers.idea

import com.intellij.psi.TokenType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DotenvLexerTest {

    private fun lexAll(src: String): List<Pair<String, String>> {
        val lexer = DotenvLexer(src)
        lexer.start(src, 0, src.length, 0)
        val out = mutableListOf<Pair<String, String>>()
        while (lexer.tokenType != null) {
            out += (lexer.tokenType.toString()) to
                src.substring(lexer.tokenStart, lexer.tokenEnd)
            lexer.advance()
        }
        return out
    }

    @Test
    fun lexesKeyEqualsValue() {
        val toks = lexAll("FOO=bar")
        assertTrue(toks.any { it.first.contains("DOTENV_KEY") && it.second == "FOO" })
        assertTrue(toks.any { it.first.contains("DOTENV_EQUALS") && it.second == "=" })
        assertTrue(toks.any { it.first.contains("DOTENV_VALUE") && it.second == "bar" })
    }

    @Test
    fun lexesExportPrefixAsKeyword() {
        val toks = lexAll("export FOO=1")
        assertTrue(toks.any { it.first.contains("DOTENV_EXPORT") && it.second == "export" })
        assertTrue(toks.any { it.first.contains("DOTENV_KEY") && it.second == "FOO" })
    }

    @Test
    fun exportWithoutFollowingSpaceIsAKey() {
        val toks = lexAll("exported=1")
        assertTrue(toks.any { it.first.contains("DOTENV_KEY") && it.second == "exported" })
        assertTrue(toks.none { it.first.contains("DOTENV_EXPORT") })
    }

    @Test
    fun lexesComments() {
        val toks = lexAll("# hello\nA=1 # tail")
        assertTrue(toks.any { it.first.contains("DOTENV_COMMENT") && it.second == "# hello" })
        assertTrue(toks.any { it.first.contains("DOTENV_COMMENT") && it.second == "# tail" })
    }

    @Test
    fun lexesQuotedAndNumericValues() {
        val toks = lexAll("A=\"x y\"\nB='lit'\nC=42\nD=-1.5")
        assertTrue(toks.any { it.first.contains("DOTENV_STRING") && it.second == "\"x y\"" })
        assertTrue(toks.any { it.first.contains("DOTENV_STRING") && it.second == "'lit'" })
        assertTrue(toks.any { it.first.contains("DOTENV_NUMBER") && it.second.trim() == "42" })
        assertTrue(toks.any { it.first.contains("DOTENV_NUMBER") && it.second.trim() == "-1.5" })
    }

    @Test
    fun unterminatedQuoteStillLexesAsString() {
        val toks = lexAll("A=\"never closed")
        assertTrue(toks.any { it.first.contains("DOTENV_STRING") })
    }

    @Test
    fun lexesWhitespace() {
        val toks = lexAll("A = 1")
        assertTrue(toks.any { it.first == TokenType.WHITE_SPACE.toString() })
    }

    @Test
    fun stateResetsAtNewline() {
        // After a newline the lexer must accept a new key, not stay in VALUE.
        val toks = lexAll("A=1\nB=2")
        val keys = toks.filter { it.first.contains("DOTENV_KEY") }.map { it.second }
        assertEquals(listOf("A", "B"), keys)
    }

    @Test
    fun exportAloneOnLineIsAKey() {
        val toks = lexAll("export\nexport=1")
        val keys = toks.filter { it.first.contains("DOTENV_KEY") }.map { it.second }
        assertTrue(keys.contains("export"))
        assertTrue(toks.none { it.first.contains("DOTENV_EXPORT") })
    }

    @Test
    fun exportFollowedByTabIsKeyword() {
        val toks = lexAll("export\tFOO=1")
        assertTrue(toks.any { it.first.contains("DOTENV_EXPORT") && it.second == "export" })
    }

    @Test
    fun equalsAtLineStartIsBadCharacter() {
        val toks = lexAll("=orphan")
        assertTrue(toks.any { it.first.contains("BAD_CHARACTER") && it.second == "=" })
    }

    @Test
    fun handlesCrlf() {
        val toks = lexAll("A=1\r\nB=2")
        val ws = toks.filter { it.first == TokenType.WHITE_SPACE.toString() }.map { it.second }
        assertTrue(ws.any { it.contains("\r\n") })
        val keys = toks.filter { it.first.contains("DOTENV_KEY") }.map { it.second }
        assertEquals(listOf("A", "B"), keys)
    }

    @Test
    fun doubleQuotedStringHonoursEscapes() {
        val toks = lexAll("A=\"a\\\"b\"")
        val strings = toks.filter { it.first.contains("DOTENV_STRING") }.map { it.second }
        assertEquals(listOf("\"a\\\"b\""), strings)
    }

    @Test
    fun singleQuotedStringHasNoEscapes() {
        val toks = lexAll("A='it\\'s'")
        assertTrue(toks.any { it.first.contains("DOTENV_STRING") })
    }

    @Test
    fun equalsInsideBareValueIsPartOfValue() {
        val toks = lexAll("A=b=c")
        assertTrue(toks.any { it.first.contains("DOTENV_VALUE") && it.second == "b=c" })
        assertEquals(1, toks.count { it.first.contains("DOTENV_EQUALS") })
    }

    @Test
    fun hashInsideBareValueStartsComment() {
        val toks = lexAll("A=b#c")
        assertTrue(toks.any { it.first.contains("DOTENV_VALUE") && it.second == "b" })
        assertTrue(toks.any { it.first.contains("DOTENV_COMMENT") && it.second == "#c" })
    }

    @Test
    fun emptyValueProducesNoValueToken() {
        val toks = lexAll("A=\n")
        assertTrue(toks.none { it.first.contains("DOTENV_VALUE") || it.first.contains("DOTENV_STRING") })
    }

    @Test
    fun numberVariants() {
        fun valueOf(src: String): String? =
            lexAll(src).firstOrNull {
                it.first.contains("DOTENV_NUMBER") || it.first.contains("DOTENV_VALUE")
            }?.let { if (it.first.contains("DOTENV_NUMBER")) "num" else "val" }
        assertEquals("num", valueOf("A=+12"))
        assertEquals("num", valueOf("A=1_000"))
        assertEquals("num", valueOf("A=0.5"))
        assertEquals("val", valueOf("A=1a"))
        assertEquals("val", valueOf("A=.5"))
        assertEquals("val", valueOf("A=1."))
        assertEquals("val", valueOf("A=-"))
    }

    @Test
    fun resumesInValueState() {
        // State 2 == VALUE: a restart mid-line must keep scanning values.
        val lexer = DotenvLexer("A=1")
        lexer.start("A=1", 2, 3, 2)
        assertEquals(DotenvTokens.NUMBER, lexer.tokenType)
    }

    @Test
    fun resumesInAfterKeyState() {
        // State 1 == AFTER_KEY: `=` still produces EQUALS.
        val lexer = DotenvLexer("A=1")
        lexer.start("A=1", 1, 3, 1)
        assertEquals(DotenvTokens.EQUALS, lexer.tokenType)
    }

    @Test
    fun partialExportAtEndOfInputIsKey() {
        val toks = lexAll("expo")
        assertTrue(toks.any { it.first.contains("DOTENV_KEY") && it.second == "expo" })
        assertTrue(toks.none { it.first.contains("DOTENV_EXPORT") })
    }
}
