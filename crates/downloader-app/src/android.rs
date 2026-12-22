//! Android 入口：由 `android-activity` 的 NativeActivity 调用 `android_main`。
//!
//! 数据目录使用应用私有目录，下载目录使用应用专属外部目录
//! （`Android/data/<包名>/files/Downloader`，无需存储权限）。
//! 另通过 JNI 查询系统栏（状态栏 / 导航栏）安全区，供界面避让。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use winit::platform::android::activity::AndroidApp;

use crate::{app_creator, AppContext};

/// JavaVM / Activity 的原始指针，供界面线程查询系统栏安全区
static VM_PTR: AtomicUsize = AtomicUsize::new(0);
static ACTIVITY_PTR: AtomicUsize = AtomicUsize::new(0);

#[no_mangle]
pub fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Downloader"),
    );

    VM_PTR.store(app.vm_as_ptr() as usize, Ordering::Release);
    ACTIVITY_PTR.store(app.activity_as_ptr() as usize, Ordering::Release);

    // 私有数据目录：存放 settings.json / tasks.json
    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("."));
    // 应用专属外部目录：文件管理器可访问，无需申请存储权限
    let external_root = app.external_data_path().unwrap_or_else(|| data_dir.clone());
    let download_dir = external_root.join("Downloader");
    // 让「恢复默认设置」时的默认下载目录与当前平台一致
    downloader_core::infrastructure::paths::set_default_download_dir(external_root);

    log::info!("data_dir={:?} download_dir={:?}", data_dir, download_dir);

    let ctx = AppContext::prepare(data_dir, download_dir);
    let AppContext {
        _runtime,
        handle,
        facade,
        rx,
        lang,
    } = ctx;

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(err) =
        eframe::run_native("Downloader", options, app_creator(facade, rx, handle, lang))
    {
        log::error!("eframe 运行失败: {err}");
    }
    drop(_runtime);
}

/// 系统栏安全区（物理像素）：返回 `(上, 下, 左, 右)`，查询失败时为 0。
pub(crate) fn insets_px() -> (f32, f32, f32, f32) {
    system_bars::insets_px()
}

/// 设置全面屏（edge-to-edge）布局与系统栏图标颜色（`dark` 为当前界面是否深色主题）。
pub(crate) fn apply_system_bars(dark: bool) {
    system_bars::apply_bars(dark);
}

/// 通过 JNI 操作系统栏：查询 insets、切换全面屏布局。
mod system_bars {
    use std::ffi::{c_void, CStr};
    use std::sync::atomic::Ordering;

    use jni_sys::*;

    use super::{ACTIVITY_PTR, VM_PTR};

    /// `WindowInsets.Type.systemBars()`：状态栏 | 导航栏 | 标题栏
    const SYSTEM_BARS_TYPE: jint = 0b111;
    /// 旧版全面屏标志：LAYOUT_STABLE | LAYOUT_HIDE_NAVIGATION | LAYOUT_FULLSCREEN
    const LEGACY_LAYOUT_FLAGS: jint = 0x0700;
    /// 浅色系统栏背景（深色图标）：APPEARANCE_LIGHT_STATUS_BARS | APPEARANCE_LIGHT_NAVIGATION_BARS
    const LIGHT_BARS_APPEARANCE: jint = 8 | 16;
    /// API 26 以下的旧版浅色系统栏标志：LIGHT_STATUS_BAR | LIGHT_NAVIGATION_BAR
    const LEGACY_LIGHT_BARS: jint = 0x2000 | 0x10;

    fn pointers() -> Option<(*const JNIInvokeInterface_, jobject)> {
        let vm = VM_PTR.load(Ordering::Acquire);
        let activity = ACTIVITY_PTR.load(Ordering::Acquire);
        if vm == 0 || activity == 0 {
            return None;
        }
        Some((vm as *const JNIInvokeInterface_, activity as jobject))
    }

    /// 查询系统栏占用的内边距（上、下、左、右，物理像素）
    pub(super) fn insets_px() -> (f32, f32, f32, f32) {
        let Some((vm, activity)) = pointers() else {
            return (0.0, 0.0, 0.0, 0.0);
        };
        // SAFETY: 指针由 android-activity 在进程生命周期内保持有效
        unsafe { with_env(vm, |env| query_insets(env, activity)).unwrap_or((0.0, 0.0, 0.0, 0.0)) }
    }

    /// 让窗口内容铺满整屏（状态栏 / 导航栏透明叠加在内容之上），并按主题设置栏图标明暗
    pub(super) fn apply_bars(dark: bool) {
        let Some((vm, activity)) = pointers() else {
            return;
        };
        // SAFETY: 指针由 android-activity 在进程生命周期内保持有效
        unsafe {
            let _ = with_env(vm, |env| setup_window(env, activity, dark));
        }
    }

    /// 在当前线程取到可用的 JNIEnv，执行 `f`；若临时附加了线程，结束后分离
    unsafe fn with_env<R>(
        vm: *const JNIInvokeInterface_,
        f: impl FnOnce(*mut JNIEnv) -> R,
    ) -> Option<R> {
        let handle: JavaVM = vm;
        let get_env = (*vm).GetEnv?;
        let mut env: *mut c_void = std::ptr::null_mut();
        let mut res = get_env(
            &handle as *const JavaVM as *mut JavaVM,
            &mut env as *mut _ as *mut *mut c_void,
            JNI_VERSION_1_6,
        );
        let mut attached = false;
        if res != JNI_OK || env.is_null() {
            let attach = (*vm).AttachCurrentThread?;
            res = attach(
                &handle as *const JavaVM as *mut JavaVM,
                &mut env as *mut _ as *mut *mut c_void,
                std::ptr::null_mut(),
            );
            if res != JNI_OK || env.is_null() {
                return None;
            }
            attached = true;
        }
        let out = f(env as *mut JNIEnv);
        if attached {
            if let Some(detach) = (*vm).DetachCurrentThread {
                detach(&handle as *const JavaVM as *mut JavaVM);
            }
        }
        Some(out)
    }

    unsafe fn clear_exception(env: *mut JNIEnv) {
        let Some(check) = (**env).ExceptionCheck else {
            return;
        };
        if check(env) != 0 {
            if let Some(clear) = (**env).ExceptionClear {
                clear(env);
            }
        }
    }

    unsafe fn delete_local(env: *mut JNIEnv, obj: jobject) {
        if !obj.is_null() {
            if let Some(delete) = (**env).DeleteLocalRef {
                delete(env, obj);
            }
        }
    }

    /// 查找实例方法；失败时清除挂起异常并返回空
    unsafe fn method_id(env: *mut JNIEnv, obj: jobject, name: &CStr, sig: &CStr) -> jmethodID {
        let (Some(get_class), Some(get_method)) = ((**env).GetObjectClass, (**env).GetMethodID)
        else {
            return std::ptr::null_mut();
        };
        let cls = get_class(env, obj);
        if cls.is_null() {
            return std::ptr::null_mut();
        }
        let mid = get_method(env, cls, name.as_ptr(), sig.as_ptr());
        delete_local(env, cls);
        if mid.is_null() {
            clear_exception(env);
        }
        mid
    }

    /// 无参对象方法调用
    unsafe fn call_object0(env: *mut JNIEnv, obj: jobject, name: &CStr, sig: &CStr) -> jobject {
        let mid = method_id(env, obj, name, sig);
        let Some(call) = (**env).CallObjectMethod else {
            return std::ptr::null_mut();
        };
        if mid.is_null() {
            return std::ptr::null_mut();
        }
        let result = call(env, obj, mid);
        clear_exception(env);
        result
    }

    /// 单 int 参数对象方法调用
    unsafe fn call_object1(
        env: *mut JNIEnv,
        obj: jobject,
        name: &CStr,
        sig: &CStr,
        arg: jint,
    ) -> jobject {
        let mid = method_id(env, obj, name, sig);
        let Some(call) = (**env).CallObjectMethod else {
            return std::ptr::null_mut();
        };
        if mid.is_null() {
            return std::ptr::null_mut();
        }
        let result = call(env, obj, mid, arg);
        clear_exception(env);
        result
    }

    /// 无参 int 方法调用；失败返回 `None`
    unsafe fn call_int0(env: *mut JNIEnv, obj: jobject, name: &CStr, sig: &CStr) -> Option<jint> {
        let mid = method_id(env, obj, name, sig);
        let call = (**env).CallIntMethod?;
        if mid.is_null() {
            return None;
        }
        let result = call(env, obj, mid);
        clear_exception(env);
        Some(result)
    }

    /// 单 int 参数 void 方法调用
    unsafe fn call_void1(env: *mut JNIEnv, obj: jobject, mid: jmethodID, arg: jint) {
        if let Some(call) = (**env).CallVoidMethod {
            call(env, obj, mid, arg);
            clear_exception(env);
        }
    }

    /// 两个 int 参数 void 方法调用
    unsafe fn call_void2(env: *mut JNIEnv, obj: jobject, mid: jmethodID, a: jint, b: jint) {
        if let Some(call) = (**env).CallVoidMethod {
            call(env, obj, mid, a, b);
            clear_exception(env);
        }
    }

    /// 读取 int 字段（字段不存在时返回 0）
    unsafe fn field_int(env: *mut JNIEnv, obj: jobject, name: &CStr) -> jint {
        let Some(get_class) = (**env).GetObjectClass else {
            return 0;
        };
        let Some(get_field_id) = (**env).GetFieldID else {
            return 0;
        };
        let Some(get_int) = (**env).GetIntField else {
            return 0;
        };
        let cls = get_class(env, obj);
        if cls.is_null() {
            return 0;
        }
        let fid = get_field_id(env, cls, name.as_ptr(), c"I".as_ptr());
        delete_local(env, cls);
        if fid.is_null() {
            clear_exception(env);
            return 0;
        }
        get_int(env, obj, fid)
    }

    unsafe fn query_insets(env: *mut JNIEnv, activity: jobject) -> (f32, f32, f32, f32) {
        let zero = (0.0, 0.0, 0.0, 0.0);
        let window = call_object0(env, activity, c"getWindow", c"()Landroid/view/Window;");
        if window.is_null() {
            return zero;
        }
        let decor = call_object0(env, window, c"getDecorView", c"()Landroid/view/View;");
        delete_local(env, window);
        if decor.is_null() {
            return zero;
        }
        let insets = call_object0(
            env,
            decor,
            c"getRootWindowInsets",
            c"()Landroid/view/WindowInsets;",
        );
        delete_local(env, decor);
        if insets.is_null() {
            return zero;
        }
        let out = read_system_bars(env, insets);
        delete_local(env, insets);
        out
    }

    /// 优先用 Android 11+ 的 `getInsets(Type.systemBars())`，旧系统退回已废弃的 inset getter
    unsafe fn read_system_bars(env: *mut JNIEnv, insets: jobject) -> (f32, f32, f32, f32) {
        let bars = call_object1(
            env,
            insets,
            c"getInsets",
            c"(I)Landroid/graphics/Insets;",
            SYSTEM_BARS_TYPE,
        );
        if !bars.is_null() {
            let top = field_int(env, bars, c"top");
            let bottom = field_int(env, bars, c"bottom");
            let left = field_int(env, bars, c"left");
            let right = field_int(env, bars, c"right");
            delete_local(env, bars);
            return (top as f32, bottom as f32, left as f32, right as f32);
        }
        let top = call_int0(env, insets, c"getSystemWindowInsetTop", c"()I").unwrap_or(0);
        let bottom = call_int0(env, insets, c"getSystemWindowInsetBottom", c"()I").unwrap_or(0);
        let left = call_int0(env, insets, c"getSystemWindowInsetLeft", c"()I").unwrap_or(0);
        let right = call_int0(env, insets, c"getSystemWindowInsetRight", c"()I").unwrap_or(0);
        (top as f32, bottom as f32, left as f32, right as f32)
    }

    unsafe fn setup_window(env: *mut JNIEnv, activity: jobject, dark: bool) {
        let sdk = android_sdk_int(env);
        let window = call_object0(env, activity, c"getWindow", c"()Landroid/view/Window;");
        if window.is_null() {
            return;
        }
        if sdk >= 30 {
            // Window.setDecorFitsSystemWindows(false)：内容延伸到系统栏下方
            let mid = method_id(env, window, c"setDecorFitsSystemWindows", c"(Z)V");
            if !mid.is_null() {
                call_void1(env, window, mid, 0);
            }
            // 状态栏 / 导航栏图标：深色背景用浅色图标，浅色背景用深色图标
            let controller = call_object0(
                env,
                window,
                c"getInsetsController",
                c"()Landroid/view/WindowInsetsController;",
            );
            if !controller.is_null() {
                let mid = method_id(env, controller, c"setSystemBarsAppearance", c"(II)V");
                if !mid.is_null() {
                    let appearance = if dark { 0 } else { LIGHT_BARS_APPEARANCE };
                    call_void2(env, controller, mid, appearance, LIGHT_BARS_APPEARANCE);
                }
                delete_local(env, controller);
            }
        } else {
            let decor = call_object0(env, window, c"getDecorView", c"()Landroid/view/View;");
            if !decor.is_null() {
                let mid = method_id(env, decor, c"setSystemUiVisibility", c"(I)V");
                if !mid.is_null() {
                    let mut flags = LEGACY_LAYOUT_FLAGS;
                    if !dark {
                        flags |= LEGACY_LIGHT_BARS;
                    }
                    call_void1(env, decor, mid, flags);
                }
                delete_local(env, decor);
            }
        }
        delete_local(env, window);
    }

    unsafe fn android_sdk_int(env: *mut JNIEnv) -> jint {
        let Some(find_class) = (**env).FindClass else {
            return 0;
        };
        let cls = find_class(env, c"android/os/Build$VERSION".as_ptr());
        if cls.is_null() {
            clear_exception(env);
            return 0;
        }
        let Some(get_field_id) = (**env).GetStaticFieldID else {
            delete_local(env, cls);
            return 0;
        };
        let Some(get_int) = (**env).GetStaticIntField else {
            delete_local(env, cls);
            return 0;
        };
        let fid = get_field_id(env, cls, c"SDK_INT".as_ptr(), c"I".as_ptr());
        let sdk = if fid.is_null() {
            clear_exception(env);
            0
        } else {
            get_int(env, cls, fid)
        };
        delete_local(env, cls);
        sdk
    }
}
