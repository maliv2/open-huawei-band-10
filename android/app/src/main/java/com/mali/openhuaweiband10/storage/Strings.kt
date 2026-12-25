package com.mali.openhuaweiband10.storage

import android.content.Context
import org.json.JSONObject
import java.io.File
import java.util.Locale

data class LocaleInfo(
    val code: String,
    val name: String,
    val englishName: String,
    val direction: String = "ltr",
)

object AppStrings {
    @Volatile
    var languageChoice: String = "system"

    @Volatile
    private var languages: List<LocaleInfo> = listOf(
        LocaleInfo("en", "English", "English", "ltr"),
    )

    @Volatile
    private var catalogs: Map<String, Map<String, String>> = emptyMap()

    fun init(context: Context) {
        val loadedLanguages = mutableListOf<LocaleInfo>()
        val loadedCatalogs = mutableMapOf<String, Map<String, String>>()
        val files = runCatching { context.assets.list("locales")?.filter { it.endsWith(".json") } }
            .getOrNull()
            .orEmpty()
        for (fileName in files) {
            runCatching {
                val raw = context.assets.open("locales/$fileName").bufferedReader(Charsets.UTF_8).use { it.readText() }
                parseLocale(raw)
            }.getOrNull()?.let { (info, map) ->
                loadedLanguages.add(info)
                loadedCatalogs[info.code] = map
            }
        }
        applyLoaded(loadedLanguages, loadedCatalogs)
    }

    fun initFromDirectory(dir: File) {
        val loadedLanguages = mutableListOf<LocaleInfo>()
        val loadedCatalogs = mutableMapOf<String, Map<String, String>>()
        val files = dir.listFiles { f -> f.isFile && f.name.endsWith(".json") }.orEmpty()
        for (file in files) {
            runCatching { parseLocale(file.readText(Charsets.UTF_8)) }.getOrNull()?.let { (info, map) ->
                loadedLanguages.add(info)
                loadedCatalogs[info.code] = map
            }
        }
        applyLoaded(loadedLanguages, loadedCatalogs)
    }

    private fun parseLocale(raw: String): Pair<LocaleInfo, Map<String, String>>? {
        val root = JSONObject(raw)
        val meta = root.optJSONObject("_meta") ?: return null
        val stringsObj = root.optJSONObject("strings") ?: return null
        val code = meta.optString("code").trim()
        val name = meta.optString("name").trim()
        val englishName = meta.optString("english_name").trim().ifEmpty { name }
        val direction = meta.optString("direction", "ltr").trim().ifEmpty { "ltr" }
        if (code.isEmpty() || name.isEmpty()) return null

        val map = HashMap<String, String>(stringsObj.length())
        val keys = stringsObj.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            map[k] = stringsObj.optString(k, "")
        }
        return LocaleInfo(code, name, englishName, direction) to map
    }

    private fun applyLoaded(
        loadedLanguages: List<LocaleInfo>,
        loadedCatalogs: Map<String, Map<String, String>>,
    ) {
        if (loadedLanguages.isEmpty()) return
        languages = loadedLanguages.sortedWith(
            compareBy<LocaleInfo> { if (it.code == "en") 0 else 1 }.thenBy { it.code }
        )
        catalogs = loadedCatalogs
    }

    fun availableLanguages(): List<LocaleInfo> = languages

    fun currentCode(): String {
        val choice = languageChoice
        if (choice != "system" && catalogs.containsKey(choice)) {
            return choice
        }
        val sysTag = Locale.getDefault().toLanguageTag()
        if (catalogs.containsKey(sysTag)) return sysTag
        val sysLang = Locale.getDefault().language
        if (catalogs.containsKey(sysLang)) return sysLang
        return if (choice == "tr" || (choice == "system" && sysLang.startsWith("tr"))) "tr" else "en"
    }

    fun isTurkish(): Boolean = currentCode() == "tr"

    fun label(key: String): String {
        val code = currentCode()
        catalogs[code]?.get(key)?.takeIf { it.isNotEmpty() }?.let { return it }
        if (code != "en") {
            catalogs["en"]?.get(key)?.takeIf { it.isNotEmpty() }?.let { return it }
        }
        return key
    }

    fun label(key: String, vararg args: Any?): String {
        var result = label(key)
        args.forEachIndexed { idx, arg ->
            result = result.replace("{$idx}", arg?.toString().orEmpty())
        }
        return result
    }
}

fun label(key: String): String = AppStrings.label(key)

fun label(key: String, vararg args: Any?): String = AppStrings.label(key, *args)
