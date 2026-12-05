package com.tracers.idea

import com.intellij.codeInspection.LocalInspectionTool
import com.intellij.codeInspection.ProblemsHolder
import com.intellij.codeInspection.ProblemHighlightType
import com.intellij.openapi.util.TextRange
import com.intellij.psi.PsiElementVisitor
import com.intellij.psi.PsiFile

/**
 * On-the-fly inspection porting `src/diagnostics.ts`: runs [DotenvParser]
 * over the current buffer (including unsaved changes) and reports
 * structural issues as errors/warnings.
 */
open class DotenvInspection : LocalInspectionTool() {

    override fun getShortName() = "DotenvValidation"

    override fun buildVisitor(
        holder: ProblemsHolder,
        isOnTheFly: Boolean,
    ): PsiElementVisitor = object : PsiElementVisitor() {
        override fun visitFile(file: PsiFile) {
            if (file.language != DotenvLanguage.INSTANCE) return
            if (!DotenvSettings.validationEnabled) return
            val text = file.text
            for (issue in DotenvParser.parse(text).issues) {
                val highlight = when (issue.severity) {
                    DotenvSeverity.ERROR -> ProblemHighlightType.ERROR
                    DotenvSeverity.WARNING -> ProblemHighlightType.WARNING
                }
                val start = offsetAt(text, issue.span.line, issue.span.start)
                val end = offsetAt(text, issue.span.line, issue.span.end)
                    .coerceAtLeast(start)
                holder.registerProblem(
                    file,
                    issue.message,
                    highlight,
                    TextRange.from(start, end - start),
                )
            }
        }
    }

    companion object {
        /** 0-based line / 0-based column → absolute offset in [text]. */
        fun offsetAt(text: String, line: Int, column: Int): Int {
            var l = 0
            var i = 0
            while (i < text.length && l < line) {
                if (text[i] == '\n') l++
                i++
            }
            var col = 0
            while (i < text.length && col < column && text[i] != '\n') {
                i++
                col++
            }
            return i.coerceIn(0, text.length)
        }
    }
}
