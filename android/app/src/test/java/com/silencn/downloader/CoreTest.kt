package com.silencn.downloader

import com.silencn.downloader.data.buildSegments
import com.silencn.downloader.data.deriveNameFromUrl
import com.silencn.downloader.data.formatBytes
import com.silencn.downloader.data.formatSpeed
import com.silencn.downloader.data.parseContentDisposition
import com.silencn.downloader.data.parseContentRange
import com.silencn.downloader.data.sanitizeFileName
import com.silencn.downloader.i18n.I18n
import com.silencn.downloader.i18n.Strings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreTest {
    @Test
    fun segments_coverWholeFileWithoutGaps() {
        val segments = buildSegments(1000, 8)
        assertEquals(8, segments.size)
        assertEquals(0L, segments.first().start)
        assertEquals(999L, segments.last().end)
        assertEquals(1000L, segments.sumOf { it.length })
        for (i in 0 until segments.size - 1) {
            assertEquals(segments[i].end + 1, segments[i + 1].start)
        }
    }

    @Test
    fun segments_neverExceedTotalSize() {
        val segments = buildSegments(3, 16)
        assertEquals(3, segments.size)
        assertEquals(3L, segments.sumOf { it.length })
    }

    @Test
    fun segments_unknownSizeFallsBackToSingleOpenSegment() {
        val segments = buildSegments(null, 8)
        assertEquals(1, segments.size)
        assertEquals(Long.MAX_VALUE, segments[0].end)
        val zero = buildSegments(0, 8)
        assertEquals(1, zero.size)
        assertEquals(Long.MAX_VALUE, zero[0].end)
    }

    @Test
    fun deriveNameFromUrl_stripsQueryAndFallback() {
        assertEquals("file.zip", deriveNameFromUrl("https://x.com/a/file.zip?token=1"))
        assertEquals("download", deriveNameFromUrl("https://x.com/"))
        assertEquals("download", deriveNameFromUrl("https://x.com"))
    }

    @Test
    fun sanitizeFileName_removesSeparatorsAndControlChars() {
        assertEquals("a_b_c.txt", sanitizeFileName("a/b\\c.txt"))
        assertEquals("download", sanitizeFileName("   "))
        assertFalse(sanitizeFileName("x\u0001y").contains('\u0001'))
    }

    @Test
    fun contentRange_parsesStartAndTotal() {
        val info = parseContentRange("bytes 0-0/12345")
        assertEquals(0L, info?.start)
        assertEquals(12345L, info?.total)
        val star = parseContentRange("bytes */500")
        assertNull(star?.start)
        assertEquals(500L, star?.total)
        assertNull(parseContentRange("garbage"))
        assertNull(parseContentRange(null))
    }

    @Test
    fun contentDisposition_supportsUtf8StarAndPlain() {
        assertEquals(
            "测试 文件.zip",
            parseContentDisposition("attachment; filename*=UTF-8''%E6%B5%8B%E8%AF%95%20%E6%96%87%E4%BB%B6.zip"),
        )
        assertEquals("plain.bin", parseContentDisposition("attachment; filename=\"plain.bin\""))
        assertNull(parseContentDisposition(null))
    }

    @Test
    fun formatBytes_andSpeed() {
        assertEquals("0 B", formatBytes(0))
        assertEquals("1023 B", formatBytes(1023))
        assertEquals("1.0 KB", formatBytes(1024))
        assertEquals("1.5 MB", formatBytes(1024L * 1024L * 3 / 2))
        assertEquals("1.0 KB/s", formatSpeed(1024))
    }

    @Test
    fun languageResolution_matchesRustRules() {
        assertEquals("zh-Hans", I18n.fromCode("zh_CN.UTF-8"))
        assertEquals("zh-Hant", I18n.fromCode("zh-TW"))
        assertEquals("zh-Hant", I18n.fromCode("zh-Hant-HK"))
        assertEquals("en-US", I18n.fromCode("en_US"))
        assertEquals("en-GB", I18n.fromCode("en_GB"))
        assertEquals("ko-KP", I18n.fromCode("ko-KP"))
        assertEquals("fil", I18n.fromCode("tl"))
        assertNull(I18n.fromCode("xx"))
        assertEquals(17, I18n.LANGUAGES.size)
    }

    @Test
    fun strings_replacePlaceholdersInOrder() {
        val s = Strings(
            "zh-Hans",
            mapOf("SubAll" to "共 {} 个任务 · {} 个进行中 · {} 个已完成"),
            emptyMap(),
        )
        assertEquals("共 3 个任务 · 1 个进行中 · 2 个已完成", s.t("SubAll", 3, 1, 2))
        assertEquals("missing", s.t("missing"))
    }
}
