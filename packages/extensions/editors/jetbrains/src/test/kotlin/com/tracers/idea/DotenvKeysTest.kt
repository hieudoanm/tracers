package com.tracers.idea

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Port of `src/__tests__/envKeys.test.ts` from the VS Code extension. */
class DotenvKeysTest {

    @Test
    fun extractKeysReturnsUniqueKeysInFileOrder() {
        assertEquals(listOf("B", "A"), DotenvKeys.extractKeys("B=2\nA=1\nB=3\n# C=9\n"))
    }

    @Test
    fun isKeyPositionAcceptsEmptyAndPartialKeyPrefixes() {
        assertTrue(DotenvKeys.isKeyPosition(""))
        assertTrue(DotenvKeys.isKeyPosition("  "))
        assertTrue(DotenvKeys.isKeyPosition("FOO"))
        assertTrue(DotenvKeys.isKeyPosition("export "))
        assertTrue(DotenvKeys.isKeyPosition("export MY_"))
        assertTrue(DotenvKeys.isKeyPosition("my.key-name_9"))
    }

    @Test
    fun isKeyPositionRejectsPositionsInsideOrAfterValues() {
        assertFalse(DotenvKeys.isKeyPosition("FOO=bar"))
        assertFalse(DotenvKeys.isKeyPosition("FOO="))
        assertFalse(DotenvKeys.isKeyPosition("FOO bar"))
        assertFalse(DotenvKeys.isKeyPosition("export FOO=1"))
        assertFalse(DotenvKeys.isKeyPosition("# comment"))
    }

    @Test
    fun collectKeysMapsKeysToFirstSourceAndHonoursExclude() {
        val merged = DotenvKeys.collectKeys(
            listOf(
                ".env" to listOf("A", "B"),
                ".env.prod" to listOf("B", "C"),
            ),
            exclude = setOf("C"),
        )
        assertEquals(
            listOf("A" to ".env", "B" to ".env"),
            merged.entries.map { it.key to it.value },
        )
    }
}
