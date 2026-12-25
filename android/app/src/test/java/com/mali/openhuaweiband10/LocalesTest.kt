package com.mali.openhuaweiband10

import com.mali.openhuaweiband10.storage.AppStrings
import com.mali.openhuaweiband10.storage.label
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class LocalesTest {
    @Test
    fun sharedLocalesLoadAndTranslateAllPopularLanguages() {
        val localesDir = listOf(File("../locales"), File("../../locales"), File("locales"))
            .firstOrNull { it.isDirectory && File(it, "en.json").isFile }
        assertTrue("Expected shared locales/ directory", localesDir != null)
        AppStrings.initFromDirectory(localesDir!!)

        val expected = listOf(
            "en" to "ltr",
            "tr" to "ltr",
            "de" to "ltr",
            "es" to "ltr",
            "fr" to "ltr",
            "it" to "ltr",
            "pt" to "ltr",
            "ru" to "ltr",
            "zh" to "ltr",
            "ja" to "ltr",
            "ko" to "ltr",
            "ar" to "rtl",
        )

        val loaded = AppStrings.availableLanguages().associateBy { it.code }
        val previous = AppStrings.languageChoice
        try {
            for ((code, dir) in expected) {
                val info = loaded[code]
                assertNotNull("Missing locale $code", info)
                assertEquals("Direction mismatch for $code", dir, info!!.direction)
                AppStrings.languageChoice = code
                assertEquals(code, AppStrings.currentCode())
                assertTrue("Empty 'Today' in $code", label("Today").isNotBlank())
                assertTrue("Empty 'theme.Light' in $code", label("theme.Light").isNotBlank())
                val formatted = label("Connected · {0}%", 85)
                assertTrue("Placeholder value missing in $code: $formatted", formatted.contains("85"))
                assertFalse("Unresolved placeholder in $code: $formatted", formatted.contains("{0}"))
            }

            AppStrings.languageChoice = "en"
            assertEquals("Today", label("Today"))
            assertEquals("Light", label("theme.Light"))
            assertEquals("Connected · 85%", label("Connected · {0}%", 85))

            AppStrings.languageChoice = "tr"
            assertEquals("Bugün", label("Today"))
            assertEquals("Açık", label("theme.Light"))
            assertEquals("Hafif", label("Light"))
            assertEquals("Bağlı · %85", label("Connected · {0}%", 85))
        } finally {
            AppStrings.languageChoice = previous
        }
    }
}
