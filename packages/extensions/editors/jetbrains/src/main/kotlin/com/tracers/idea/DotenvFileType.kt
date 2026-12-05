package com.tracers.idea

import com.intellij.openapi.fileTypes.LanguageFileType
import com.intellij.openapi.util.IconLoader
import javax.swing.Icon

class DotenvFileType private constructor() : LanguageFileType(DotenvLanguage.INSTANCE) {

    override fun getName() = "Dotenv"
    override fun getDescription() = "Dotenv environment file"
    override fun getDefaultExtension() = "env"
    override fun getIcon(): Icon = ICON

    companion object {
        @JvmField
        val DOTENV_FILE_TYPE = DotenvFileType()
        private val ICON: Icon =
            IconLoader.getIcon("/icons/dotenv.png", DotenvFileType::class.java)
    }
}
