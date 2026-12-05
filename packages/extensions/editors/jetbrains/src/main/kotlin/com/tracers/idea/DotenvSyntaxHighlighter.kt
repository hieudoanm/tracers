package com.tracers.idea

import com.intellij.openapi.editor.DefaultLanguageHighlighterColors
import com.intellij.openapi.editor.HighlighterColors
import com.intellij.openapi.editor.colors.TextAttributesKey
import com.intellij.openapi.fileTypes.SyntaxHighlighter
import com.intellij.openapi.fileTypes.SyntaxHighlighterBase
import com.intellij.openapi.fileTypes.SyntaxHighlighterFactory
import com.intellij.lexer.Lexer
import com.intellij.psi.tree.IElementType

private val COMMENT = TextAttributesKey.createTextAttributesKey(
    "DOTENV_COMMENT", DefaultLanguageHighlighterColors.LINE_COMMENT)
private val EXPORT = TextAttributesKey.createTextAttributesKey(
    "DOTENV_EXPORT", DefaultLanguageHighlighterColors.KEYWORD)
private val KEY = TextAttributesKey.createTextAttributesKey(
    "DOTENV_KEY", DefaultLanguageHighlighterColors.IDENTIFIER)
private val EQUALS = TextAttributesKey.createTextAttributesKey(
    "DOTENV_EQUALS", DefaultLanguageHighlighterColors.OPERATION_SIGN)
private val STRING = TextAttributesKey.createTextAttributesKey(
    "DOTENV_STRING", DefaultLanguageHighlighterColors.STRING)
private val VALUE = TextAttributesKey.createTextAttributesKey(
    "DOTENV_VALUE", HighlighterColors.TEXT)
private val NUMBER = TextAttributesKey.createTextAttributesKey(
    "DOTENV_NUMBER", DefaultLanguageHighlighterColors.NUMBER)
private val BAD = TextAttributesKey.createTextAttributesKey(
    "DOTENV_BAD_CHARACTER", DefaultLanguageHighlighterColors.INVALID_STRING_ESCAPE)

private val HIGHLIGHTS: Map<IElementType, Array<TextAttributesKey>> = mapOf(
    DotenvTokens.COMMENT to arrayOf(COMMENT),
    DotenvTokens.EXPORT to arrayOf(EXPORT),
    DotenvTokens.KEY to arrayOf(KEY),
    DotenvTokens.EQUALS to arrayOf(EQUALS),
    DotenvTokens.STRING to arrayOf(STRING),
    DotenvTokens.VALUE to arrayOf(VALUE),
    DotenvTokens.NUMBER to arrayOf(NUMBER),
    DotenvTokens.BAD_CHARACTER to arrayOf(BAD),
)

private class DotenvHighlighter : SyntaxHighlighterBase() {
    // A fresh lexer per call: the platform start()s it with the real buffer.
    override fun getHighlightingLexer(): Lexer = DotenvLexer("")

    override fun getTokenHighlights(tokenType: IElementType?): Array<TextAttributesKey> =
        tokenType?.let { HIGHLIGHTS[it] } ?: emptyArray()
}

class DotenvSyntaxHighlighterFactory : SyntaxHighlighterFactory() {
    private val highlighter = DotenvHighlighter()

    override fun getSyntaxHighlighter(
        project: com.intellij.openapi.project.Project?,
        virtualFile: com.intellij.openapi.vfs.VirtualFile?,
    ): SyntaxHighlighter = highlighter
}
