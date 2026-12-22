//! 存储位置解析与权限辅助：把系统文件夹选择器返回的 SAF 目录树 URI
//! 映射为本机路径，并判断 / 申请写入所需权限。

package com.silencn.downloader.data

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.DocumentsContract
import android.provider.Settings
import androidx.core.content.ContextCompat
import java.io.File

object StorageAccess {
    /** 将 ACTION_OPEN_DOCUMENT_TREE 返回的目录树 URI 转为本机绝对路径；无法映射时返回 null */
    fun pickerUriToPath(context: Context, uri: Uri): String? {
        val docId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull() ?: return null
        if (docId.startsWith("raw:")) {
            return docId.removePrefix("raw:").takeIf { it.isNotBlank() }
        }
        val sep = docId.indexOf(':')
        if (sep < 0) return null
        val volume = docId.substring(0, sep)
        val rel = docId.substring(sep + 1)
        val base = when {
            volume.equals("primary", ignoreCase = true) ->
                Environment.getExternalStorageDirectory().absolutePath
            else -> {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    val sm = context.getSystemService(Context.STORAGE_SERVICE) as? StorageManager
                    sm?.storageVolumes
                        ?.firstOrNull { it.uuid?.equals(volume, ignoreCase = true) == true }
                        ?.directory
                        ?.absolutePath
                } else {
                    null
                }
            }
        } ?: return null
        return if (rel.isBlank()) base else "$base/$rel"
    }

    /** 目录是否位于应用私有 / 专属目录（无需额外存储权限） */
    fun isAppOwned(context: Context, dir: File): Boolean {
        val path = dir.absolutePath.trimEnd('/') + "/"
        val roots = listOfNotNull(
            context.filesDir,
            context.cacheDir,
            context.getExternalFilesDir(null),
        ).map { it.absolutePath.trimEnd('/') + "/" }
        return roots.any { path.startsWith(it) }
    }

    /** 是否已具备写入公共目录的权限 */
    fun hasStoragePermission(context: Context): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.WRITE_EXTERNAL_STORAGE,
            ) == PackageManager.PERMISSION_GRANTED
        }
    }

    /** 该目录是否需要额外申请存储权限 */
    fun needsPermission(context: Context, path: String): Boolean {
        if (path.isBlank()) return false
        val dir = File(path)
        if (isAppOwned(context, dir)) return false
        return !hasStoragePermission(context)
    }

    /** 尝试创建目录并写入探针文件，确认目录真实可写 */
    fun ensureWritable(context: Context, path: String): Boolean {
        val trimmed = path.trim()
        if (trimmed.isEmpty()) return false
        val dir = File(trimmed)
        if (!isAppOwned(context, dir) && !hasStoragePermission(context)) return false
        return runCatching {
            if (!dir.exists() && !dir.mkdirs()) return false
            if (!dir.isDirectory) return false
            val probe = File(dir, ".downloader_probe_${System.nanoTime()}")
            val ok = probe.createNewFile()
            probe.delete()
            ok
        }.getOrDefault(false)
    }

    /** Android 11+ 的「所有文件访问权限」设置页 Intent */
    fun allFilesAccessIntent(context: Context): Intent? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return null
        val uri = Uri.parse("package:${context.packageName}")
        val appIntent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, uri)
        return if (context.packageManager.resolveActivity(appIntent, PackageManager.MATCH_DEFAULT_ONLY) != null) {
            appIntent
        } else {
            Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)
        }
    }
}
