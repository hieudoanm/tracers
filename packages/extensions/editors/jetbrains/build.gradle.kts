import org.jetbrains.intellij.platform.gradle.IntelliJPlatformType

plugins {
    kotlin("jvm") version "2.5.0"
    id("org.jetbrains.intellij.platform") version "2.20.1"
    id("org.jetbrains.kotlinx.kover") version "0.9.11"
}

group = "io.github.hieudoanm.tracers.idea"
version = "0.0.1"

repositories {
    mavenCentral()
    intellijPlatform {
        defaultRepositories()
    }
}

kotlin {
    jvmToolchain(21)
}

dependencies {
    intellijPlatform {
        create(IntelliJPlatformType.IntellijIdeaCommunity, "2024.3")
    }
    testImplementation("junit:junit:4.13.2")
}

tasks.test {
    useJUnit()
}

// Coverage is gated on the pure-Kotlin parser, key helpers and lexer;
// IDE-bound classes (settings, inspection, completion, file type) require
// the IDE test framework and are excluded from the gate.
kover {
    reports {
        filters {
            excludes {
                classes(
                    "com.tracers.idea.DotenvSettings*",
                    "com.tracers.idea.DotenvInspection*",
                    "com.tracers.idea.DotenvCompletion*",
                    "com.tracers.idea.DotenvFileType",
                    "com.tracers.idea.DotenvHighlighter",
                    "com.tracers.idea.DotenvSyntaxHighlighter*",
                    "com.tracers.idea.DotenvLanguage*",
                )
            }
        }
        verify {
            rule {
                minBound(80, coverageUnits = kotlinx.kover.gradle.plugin.dsl.CoverageUnit.LINE)
                minBound(80, coverageUnits = kotlinx.kover.gradle.plugin.dsl.CoverageUnit.BRANCH)
            }
        }
    }
}

intellijPlatform {
    pluginConfiguration {
        id = "io.github.hieudoanm.tracers.idea"
        name = "Tracers Dotenv"
        version = "0.0.1"
        description = """
            Dotenv (.env) support for JetBrains IDEs: file type, syntax
            highlighting, structural validation and environment-variable
            name completion — a port of the tracers-vscode extension.
        """.trimIndent()
        vendor {
            name = "hieudoanm"
        }
    }
}
