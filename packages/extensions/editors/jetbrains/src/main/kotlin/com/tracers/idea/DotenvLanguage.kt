package com.tracers.idea

import com.intellij.lang.Language

class DotenvLanguage private constructor() : Language("Dotenv") {
    companion object {
        @JvmField
        val INSTANCE = DotenvLanguage()
    }
}
