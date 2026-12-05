package com.tracers.idea

import com.intellij.codeInsight.completion.CompletionContributor
import com.intellij.codeInsight.completion.CompletionParameters
import com.intellij.codeInsight.completion.CompletionProvider
import com.intellij.codeInsight.completion.CompletionResultSet
import com.intellij.codeInsight.completion.CompletionType
import com.intellij.codeInsight.lookup.LookupElementBuilder
import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.project.Project
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.patterns.PlatformPatterns
import com.intellij.util.ProcessingContext
import java.nio.charset.StandardCharsets
import java.util.concurrent.ConcurrentHashMap

private const val MAX_FILES = 100
private const val MAX_FILE_BYTES = 256 * 1024L

/** Same exclusions as the VS Code extension's ENV_EXCLUDES. */
private val EXCLUDED_DIRS = setOf(
    "node_modules", ".git", "dist", "out", "build", "coverage", ".next", "target",
)

/**
 * Suggest env var names collected from `.env*`/`*.env` files in the project —
 * port of `src/completion.ts`. Keys already defined in the current document
 * are excluded; open (possibly unsaved) env documents win over disk contents.
 * Values are never surfaced.
 */
class DotenvCompletionContributor : CompletionContributor(), DumbAware {

    init {
        extend(
            CompletionType.BASIC,
            PlatformPatterns.psiElement().withLanguage(DotenvLanguage.INSTANCE),
            DotenvCompletionProvider(),
        )
    }
}

private class DotenvCompletionProvider : CompletionProvider<CompletionParameters>() {

    /** path → (file timestamp, keys); refreshed when the file changes. */
    private val cache = ConcurrentHashMap<String, Pair<Long, List<String>>>()

    override fun addCompletions(
        parameters: CompletionParameters,
        context: ProcessingContext,
        resultSet: CompletionResultSet,
    ) {
        if (!DotenvSettings.completionEnabled) return
        val editor = parameters.editor
        val doc = editor.document
        val offset = parameters.offset
        val line = doc.getLineNumber(offset)
        val lineStart = doc.getLineStartOffset(line)
        val beforeCursor = doc.charsSequence.subSequence(lineStart, offset).toString()
        if (!DotenvKeys.isKeyPosition(beforeCursor)) return

        val ownKeys = DotenvKeys.extractKeys(doc.text).toSet()
        val sources = mutableListOf<Pair<String, List<String>>>()
        for (file in collectEnvFiles(parameters.originalFile.project)) {
            sources += file.name to keysFor(file)
            if (sources.size >= MAX_FILES) break
        }

        for ((key, source) in DotenvKeys.collectKeys(sources, ownKeys)) {
            resultSet.addElement(
                LookupElementBuilder.create(key).withTypeText("from $source"),
            )
        }
    }

    /** `.env*` or `*.env` — mirrors the VS Code dotenv globs. */
    private fun isEnvFileName(name: String): Boolean =
        name.startsWith(".env") || name.endsWith(".env")

    /** Depth-first walk of project content roots, pruning excluded dirs. */
    private fun collectEnvFiles(project: Project): List<VirtualFile> {
        val out = mutableListOf<VirtualFile>()
        val index = com.intellij.openapi.roots.ProjectFileIndex.getInstance(project)
        val stack = ArrayDeque<VirtualFile>()
        stack.addAll(
            com.intellij.openapi.roots.ProjectRootManager
                .getInstance(project).contentSourceRoots.toList(),
        )
        while (stack.isNotEmpty() && out.size < MAX_FILES) {
            val file = stack.removeFirst()
            if (file.isDirectory) {
                if (file.name !in EXCLUDED_DIRS && !index.isExcluded(file)) {
                    file.children?.let { stack.addAll(it.sortedBy { c -> c.name }) }
                }
            } else if (isEnvFileName(file.name)) {
                out += file
            }
        }
        return out
    }

    /** Keys for one env file; open documents win over disk, else timestamp cache. */
    private fun keysFor(file: VirtualFile): List<String> {
        val docText = com.intellij.openapi.fileEditor.FileDocumentManager
            .getInstance().getDocument(file)?.text
        if (docText != null) return DotenvKeys.extractKeys(docText)

        val cached = cache[file.path]
        if (cached != null && cached.first == file.timeStamp) return cached.second

        val keys = try {
            if (file.length > MAX_FILE_BYTES) {
                emptyList()
            } else {
                DotenvKeys.extractKeys(
                    String(file.contentsToByteArray(), StandardCharsets.UTF_8),
                )
            }
        } catch (_: Exception) {
            emptyList()
        }
        cache[file.path] = file.timeStamp to keys
        return keys
    }
}
