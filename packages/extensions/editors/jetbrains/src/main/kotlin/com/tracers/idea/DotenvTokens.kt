package com.tracers.idea

import com.intellij.psi.TokenType
import com.intellij.psi.tree.IElementType

/** Token types produced by [DotenvLexer]. */
object DotenvTokens {
    val COMMENT = IElementType("DOTENV_COMMENT", DotenvLanguage.INSTANCE)
    val EXPORT = IElementType("DOTENV_EXPORT", DotenvLanguage.INSTANCE)
    val KEY = IElementType("DOTENV_KEY", DotenvLanguage.INSTANCE)
    val EQUALS = IElementType("DOTENV_EQUALS", DotenvLanguage.INSTANCE)
    val STRING = IElementType("DOTENV_STRING", DotenvLanguage.INSTANCE)
    val VALUE = IElementType("DOTENV_VALUE", DotenvLanguage.INSTANCE)
    val NUMBER = IElementType("DOTENV_NUMBER", DotenvLanguage.INSTANCE)
    val BAD_CHARACTER = IElementType("DOTENV_BAD_CHARACTER", DotenvLanguage.INSTANCE)

    /** Whitespace and newlines use the platform token so editors indent correctly. */
    val WHITE_SPACE: IElementType = TokenType.WHITE_SPACE
}
