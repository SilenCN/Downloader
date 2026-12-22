//! 多语言：从 assets/i18n.json 加载 17 种语言文案。
//!
//! 文案由 `android/scripts/gen_i18n.py` 从 Rust 端 locales 生成，
//! 占位符 `{}` 按参数顺序替换。

package com.silencn.downloader.i18n

import android.content.Context
import org.json.JSONObject
import java.util.Locale

/** 单语言的文案表 */
class Strings(
    val code: String,
    private val table: Map<String, String>,
    private val fallback: Map<String, String>,
) {
    /** 取文案；缺失时回退到简体中文 */
    fun t(key: String): String = table[key] ?: fallback[key] ?: key

    /** 取文案并依次替换 `{}` 占位符 */
    fun t(key: String, vararg args: Any?): String {
        var text = t(key)
        for (arg in args) {
            val index = text.indexOf("{}")
            if (index < 0) break
            text = text.substring(0, index) + (arg?.toString() ?: "") + text.substring(index + 2)
        }
        return text
    }
}

object I18n {
    /** 语言代码 -> 母语名称（顺序与 Rust `Language::ALL` 一致） */
    val LANGUAGES: List<Pair<String, String>> = listOf(
        "zh-Hans" to "简体中文",
        "zh-Hant" to "繁體中文",
        "en-US" to "English (US)",
        "en-GB" to "English (UK)",
        "ru" to "Русский",
        "ja" to "日本語",
        "ko" to "한국어",
        "ko-KP" to "조선말",
        "fr" to "Français",
        "vi" to "Tiếng Việt",
        "th" to "ไทย",
        "id" to "Bahasa Indonesia",
        "ms" to "Bahasa Melayu",
        "fil" to "Filipino",
        "my" to "မြန်မာ",
        "km" to "ខ្មែរ",
        "lo" to "ລາວ",
    )

    @Volatile
    private var tables: Map<String, Map<String, String>>? = null

    private fun load(context: Context): Map<String, Map<String, String>> {
        tables?.let { return it }
        synchronized(this) {
            tables?.let { return it }
            val result = mutableMapOf<String, Map<String, String>>()
            runCatching {
                val text = context.assets.open("i18n.json").bufferedReader().use { it.readText() }
                val root = JSONObject(text)
                val codes = root.keys()
                while (codes.hasNext()) {
                    val code = codes.next()
                    val obj = root.getJSONObject(code)
                    val map = mutableMapOf<String, String>()
                    val keys = obj.keys()
                    while (keys.hasNext()) {
                        val key = keys.next()
                        map[key] = obj.getString(key)
                    }
                    result[code] = map
                }
            }
            tables = result
            return result
        }
    }

    /** 按语言代码解析（支持 region / script 写法），无法识别返回 null */
    fun fromCode(raw: String): String? {
        val norm = raw.trim().replace('_', '-').lowercase()
        val parts = norm.split('-').filter { it.isNotEmpty() }
        val lang = parts.firstOrNull() ?: return null
        return when (lang) {
            "zh" -> {
                val second = parts.getOrNull(1) ?: ""
                if (second == "hant" || second == "tw" || second == "hk" || second == "mo" || parts.getOrNull(2) == "hant") {
                    "zh-Hant"
                } else {
                    "zh-Hans"
                }
            }
            "en" -> {
                val region = parts.getOrNull(1) ?: ""
                if (region in listOf("gb", "uk", "au", "nz", "ie", "in", "za")) "en-GB" else "en-US"
            }
            "ko" -> if (parts.getOrNull(1) == "kp") "ko-KP" else "ko"
            "ru" -> "ru"
            "ja" -> "ja"
            "fr" -> "fr"
            "vi" -> "vi"
            "th" -> "th"
            "id", "in" -> "id"
            "ms" -> "ms"
            "fil", "tl" -> "fil"
            "my" -> "my"
            "km" -> "km"
            "lo" -> "lo"
            else -> null
        }
    }

    /** 解析设置中的语言：空值跟随系统，无法识别时回退简体中文 */
    fun resolve(saved: String, systemLocale: Locale): String {
        if (saved.isNotBlank()) {
            return fromCode(saved) ?: "zh-Hans"
        }
        val tag = buildString {
            append(systemLocale.language)
            if (systemLocale.script.isNotEmpty()) append('-').append(systemLocale.script)
            if (systemLocale.country.isNotEmpty()) append('-').append(systemLocale.country)
        }
        return fromCode(tag) ?: "zh-Hans"
    }

    /** 获取指定设置 + 系统区域对应的文案对象 */
    fun strings(context: Context, saved: String, systemLocale: Locale = Locale.getDefault()): Strings {
        val map = load(context)
        val code = resolve(saved, systemLocale)
        val fallback = map["zh-Hans"] ?: emptyMap()
        return Strings(code, map[code] ?: fallback, fallback)
    }

    /** 当前生效语言代码 */
    fun resolveCode(saved: String, systemLocale: Locale = Locale.getDefault()): String =
        resolve(saved, systemLocale)
}
