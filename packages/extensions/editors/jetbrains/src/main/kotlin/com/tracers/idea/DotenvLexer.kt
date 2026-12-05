package com.tracers.idea

import com.intellij.lexer.LexerBase
import com.intellij.psi.TokenType
import com.intellij.psi.tree.IElementType

/**
 * Hand-written lexer for dotenv files (`.env`, `.env.*`, `*.env`).
 *
 * Line-oriented, mirroring `syntaxes/dotenv.tmLanguage.json` in the VS Code
 * extension: `#` comments, optional `export ` prefix, `KEY`, `=`, and a
 * value that may be single/double quoted, numeric, or bare. Permissive —
 * structural problems are reported by [DotenvInspection], not here.
 *
 * States: [LINE_START] before the key, [AFTER_KEY] between key and `=`,
 * [VALUE] after `=`. Any newline returns to [LINE_START].
 */
class DotenvLexer(initialBuffer: CharSequence) : LexerBase() {

    private var myBuffer: CharSequence = initialBuffer
    private var myOffset = 0
    private var myEndOffset = 0
    private var myTokenStart = 0
    private var myTokenEnd = 0
    private var myState = LINE_START
    private var myTokenType: IElementType? = null

    final override fun start(
        buffer: CharSequence,
        startOffset: Int,
        endOffset: Int,
        initialState: Int,
    ) {
        myBuffer = buffer
        myOffset = startOffset
        myEndOffset = endOffset
        myTokenStart = startOffset
        myTokenEnd = startOffset
        myState = if (initialState == VALUE || initialState == AFTER_KEY) initialState else LINE_START
        myTokenType = null
        advance()
    }

    override fun getState(): Int = myState
    override fun getTokenType(): IElementType? = myTokenType
    override fun getTokenStart(): Int = myTokenStart
    override fun getTokenEnd(): Int = myTokenEnd
    override fun getBufferSequence(): CharSequence = myBuffer
    override fun getBufferEnd(): Int = myEndOffset

    override fun advance() {
        myTokenStart = myOffset
        myTokenType = findToken()
        myTokenEnd = myOffset
    }

    // ----- cursor helpers -----

    private val offset: Int get() = myOffset
    private val endOffset: Int get() = myEndOffset

    private fun eof(): Boolean = myOffset >= myEndOffset

    private fun peekAt(i: Int): Char? =
        if (myOffset + i < myEndOffset) myBuffer[myOffset + i] else null

    private fun startsWith(s: String): Boolean {
        if (myOffset + s.length > myEndOffset) return false
        for (i in s.indices) {
            if (myBuffer[myOffset + i] != s[i]) return false
        }
        return true
    }

    private fun bump() {
        if (myOffset < myEndOffset) myOffset++
    }

    private fun takeWhile(pred: (Char) -> Boolean) {
        while (!eof() && pred(myBuffer[myOffset])) myOffset++
    }

    // ----- token scanners -----

    private fun findToken(): IElementType? {
        if (eof()) return null
        val c = peekAt(0)!!
        return when {
            c == '\n' || c == '\r' -> {
                bump()
                if (c == '\r' && peekAt(0) == '\n') bump()
                myState = LINE_START
                TokenType.WHITE_SPACE
            }
            c == ' ' || c == '\t' -> {
                takeWhile { it == ' ' || it == '\t' }
                TokenType.WHITE_SPACE
            }
            c == '#' -> scanComment()
            myState == VALUE -> scanValue()
            myState == AFTER_KEY && c == '=' -> {
                bump()
                myState = VALUE
                DotenvTokens.EQUALS
            }
            isKeyChar(c) -> {
                val type = scanKey()
                if (type == DotenvTokens.KEY && myState == LINE_START) myState = AFTER_KEY
                type
            }
            else -> {
                bump()
                DotenvTokens.BAD_CHARACTER
            }
        }
    }

    /** `export` only counts as a keyword when followed by space/tab. */
    private fun isExportPrefix(): Boolean {
        val next = peekAt(6)
        return startsWith("export") && (next == ' ' || next == '\t')
    }

    private fun scanKey(): IElementType {
        if (isExportPrefix()) {
            repeat(6) { bump() }
            return DotenvTokens.EXPORT
        }
        takeWhile { isKeyChar(it) }
        return DotenvTokens.KEY
    }

    private fun scanComment(): IElementType {
        takeWhile { it != '\n' && it != '\r' }
        return DotenvTokens.COMMENT
    }

    private fun scanValue(): IElementType {
        return when (peekAt(0)) {
            '"' -> scanQuoted('"', escape = true)
            '\'' -> scanQuoted('\'', escape = false)
            else -> scanBareValue()
        }
    }

    /** Quoted value: opening quote through the matching close (or EOL). */
    private fun scanQuoted(quote: Char, escape: Boolean): IElementType {
        bump() // opening quote
        while (!eof()) {
            val c = peekAt(0)!!
            if (c == '\n' || c == '\r') break
            bump()
            if (escape && c == '\\') {
                if (!eof() && peekAt(0) != '\n' && peekAt(0) != '\r') bump()
            } else if (c == quote) {
                break
            }
        }
        return DotenvTokens.STRING
    }

    /** Bare value: everything up to `#` or end of line; numeric → NUMBER. */
    private fun scanBareValue(): IElementType {
        val start = offset
        while (!eof()) {
            val c = peekAt(0)!!
            if (c == '#' || c == '\n' || c == '\r') break
            bump()
        }
        val text = myBuffer.subSequence(start, offset).toString().trim()
        return if (NUMERIC_RE.matches(text)) DotenvTokens.NUMBER else DotenvTokens.VALUE
    }

    companion object {
        private const val LINE_START = 0
        private const val AFTER_KEY = 1
        private const val VALUE = 2

        /** Mirrors the numeric alternative of the tmLanguage grammar. */
        private val NUMERIC_RE =
            Regex("""^[+-]?[0-9](?:[0-9_]*[0-9])?(?:\.[0-9](?:[0-9_]*[0-9])?)?$""")

        /** Key characters: anything that is not whitespace, `=`, `#` or EOL. */
        private fun isKeyChar(c: Char): Boolean =
            c != ' ' && c != '\t' && c != '=' && c != '#' && c != '\n' && c != '\r'
    }
}
