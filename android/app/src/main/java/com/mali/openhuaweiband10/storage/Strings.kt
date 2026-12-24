package com.mali.openhuaweiband10.storage

import java.util.Locale

object AppStrings {
    @Volatile
    var languageChoice: String = "system"

    fun isTurkish(): Boolean {
        return languageChoice == "tr" ||
            (languageChoice == "system" && Locale.getDefault().language.startsWith("tr"))
    }

    fun label(en: String, tr: String): String = if (isTurkish()) tr else en
}

fun label(en: String, tr: String): String = AppStrings.label(en, tr)
