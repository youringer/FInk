//! PPT 联动 Win32 COM/ROT 实现
//!
//! 端口自 ICC-CE PPTROTConnectionHelper / ComPPTLinkManager / PPTManager。
//! 通过 ROT（Running Object Table）查找正在运行的 PowerPoint/WPS，
//! 并通过 IDispatch 调用获取当前幻灯片和导航控制。
//!
//! - ComPptController：通过 CoCreateInstance 创建 PowerPoint 实例
//! - RotPptController：通过 ROT 枚举查找已运行的 PowerPoint 实例
//!
//! 注意：通过 GetProcAddress 动态加载 ole32/oleaut32 函数，避免 winapi
//! COM 接口定义不完整的问题。

use std::ffi::c_void;
use std::mem;
use std::ptr;

use anyhow::{bail, Result};
use tracing::warn;

use winapi::shared::guiddef::*;
use winapi::shared::minwindef::*;
use winapi::shared::wtypes::*;
use winapi::um::libloaderapi::*;
use winapi::um::oaidl::*;
use winapi::um::oleauto::*;
use winapi::um::winnt::*;

use fink_scene::ppt::{PptBackend, PptController, SlideInfo};

/// PowerPoint Application CLSID: {91493441-5A91-11CF-8700-00AA0060263B}
const CLSID_POWERPOINT: GUID = GUID {
    Data1: 0x91493441,
    Data2: 0x5A91,
    Data3: 0x11CF,
    Data4: [0x87, 0x00, 0x00, 0xAA, 0x00, 0x60, 0x26, 0x3B],
};

/// WPS Presentation Application CLSID: {44720441-94BF-4940-926D-4F38FECF2A48}
const CLSID_WPS: GUID = GUID {
    Data1: 0x44720441,
    Data2: 0x94BF,
    Data3: 0x4940,
    Data4: [0x92, 0x6D, 0x4F, 0x38, 0xFE, 0xCF, 0x2A, 0x48],
};

/// IID_IUnknown: {00000000-0000-0000-C000-000000000046}
const IID_IUNKNOWN: GUID = GUID {
    Data1: 0x00000000,
    Data2: 0x0000,
    Data3: 0x0000,
    Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// IID_IDispatch: {00020400-0000-0000-C000000000046}
const IID_IDISPATCH: GUID = GUID {
    Data1: 0x00020400,
    Data2: 0x0000,
    Data3: 0x0000,
    Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// IID_IRunningObjectTable: {00000010-0000-0000-C000-000000000046}
const IID_IROT: GUID = GUID {
    Data1: 0x00000010,
    Data2: 0x0000,
    Data3: 0x0000,
    Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// IID_IBindCtx: {0000000E-0000-0000-C000-000000000046}
const IID_IBC: GUID = GUID {
    Data1: 0x0000000E,
    Data2: 0x0000,
    Data3: 0x0000,
    Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// IID_IMoniker: {0000000F-0000-0000-C000-000000000046}
const IID_IMK: GUID = GUID {
    Data1: 0x0000000F,
    Data2: 0x0000,
    Data3: 0x0000,
    Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// DISPATCH 标志
const DISPATCH_METHOD: u16 = 0x1;
const DISPATCH_PROPERTYGET: u16 = 0x2;

/// CLSCTX_LOCAL_SERVER (winapi 中该常量为私有，使用数字值 0x4)
const CLSCTX_LOCAL_SERVER_VAL: DWORD = 0x4;

/// COM 函数指针类型
type CoInitializeFn = unsafe extern "system" fn(*mut c_void) -> HRESULT;
type CoUninitializeFn = unsafe extern "system" fn();
type CoCreateInstanceFn = unsafe extern "system" fn(
    *const GUID,
    *mut c_void,
    DWORD,
    *const IID,
    *mut *mut c_void,
) -> HRESULT;
type GetRunningObjectTableFn = unsafe extern "system" fn(DWORD, *mut *mut c_void) -> HRESULT;
type CreateBindCtxFn = unsafe extern "system" fn(DWORD, *mut *mut c_void) -> HRESULT;
type CLSIDFromProgIDFn = unsafe extern "system" fn(*mut u16, *mut GUID) -> HRESULT;

/// COM 库句柄
struct ComLib {
    ole32: HMODULE,
    oleaut32: HMODULE,
    co_initialize: CoInitializeFn,
    co_uninitialize: CoUninitializeFn,
    co_create_instance: CoCreateInstanceFn,
    get_rot: GetRunningObjectTableFn,
    create_bind_ctx: CreateBindCtxFn,
    clsid_from_progid: CLSIDFromProgIDFn,
}

impl ComLib {
    fn new() -> Result<Self> {
        unsafe {
            let ole32 = LoadLibraryA(b"ole32.dll\0".as_ptr() as *const i8);
            if ole32.is_null() {
                bail!("加载 ole32.dll 失败");
            }
            let oleaut32 = LoadLibraryA(b"oleaut32.dll\0".as_ptr() as *const i8);
            if oleaut32.is_null() {
                bail!("加载 oleaut32.dll 失败");
            }

            let co_initialize = transmute_fn::<CoInitializeFn>(get_proc(ole32, b"CoInitialize\0")?);
            let co_uninitialize = transmute_fn::<CoUninitializeFn>(get_proc(ole32, b"CoUninitialize\0")?);
            let co_create_instance = transmute_fn::<CoCreateInstanceFn>(get_proc(ole32, b"CoCreateInstance\0")?);
            let get_rot = transmute_fn::<GetRunningObjectTableFn>(get_proc(ole32, b"GetRunningObjectTable\0")?);
            let create_bind_ctx = transmute_fn::<CreateBindCtxFn>(get_proc(ole32, b"CreateBindCtx\0")?);
            let clsid_from_progid = transmute_fn::<CLSIDFromProgIDFn>(get_proc(ole32, b"CLSIDFromProgID\0")?);

            Ok(Self {
                ole32,
                oleaut32,
                co_initialize,
                co_uninitialize,
                co_create_instance,
                get_rot,
                create_bind_ctx,
                clsid_from_progid,
            })
        }
    }
}

impl Drop for ComLib {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.oleaut32);
            FreeLibrary(self.ole32);
        }
    }
}

fn transmute_fn<F>(ptr: *mut c_void) -> F {
    unsafe { mem::transmute_copy(&ptr) }
}

fn get_proc(module: HMODULE, name: &[u8]) -> Result<*mut c_void> {
    unsafe {
        let proc = GetProcAddress(module, name.as_ptr() as *const i8);
        if proc.is_null() {
            bail!("GetProcAddress({:?}) 失败", std::str::from_utf8(name));
        }
        Ok(proc as *mut c_void)
    }
}

/// COM 库初始化守护
struct ComInitializer {
    lib: ComLib,
    initialized: bool,
}

impl ComInitializer {
    fn new() -> Result<Self> {
        let lib = ComLib::new()?;
        unsafe {
            let hr = (lib.co_initialize)(ptr::null_mut());
            if hr == 0 || hr == 1 || hr == 0x80010106u32 as i32 {
                Ok(Self { lib, initialized: true })
            } else {
                bail!("CoInitialize 失败，hr=0x{:08X}", hr)
            }
        }
    }
}

impl Drop for ComInitializer {
    fn drop(&mut self) {
        if self.initialized {
            unsafe {
                (self.lib.co_uninitialize)();
            }
        }
        // lib 的 Drop 会处理 FreeLibrary
    }
}

/// 通过 CLSID 创建 COM 实例
fn create_com_instance(lib: &ComLib, clsid: &GUID) -> Result<*mut IDispatch> {
    unsafe {
        let mut dispatch: *mut IDispatch = ptr::null_mut();
        let hr = (lib.co_create_instance)(
            clsid as *const GUID,
            ptr::null_mut(),
            CLSCTX_LOCAL_SERVER_VAL,
            &IID_IDISPATCH as *const GUID,
            &mut dispatch as *mut *mut IDispatch as *mut *mut c_void,
        );
        if hr != 0 || dispatch.is_null() {
            bail!("CoCreateInstance 失败，hr=0x{:08X}", hr);
        }
        Ok(dispatch)
    }
}

/// 获取 Running Object Table
fn get_rot(lib: &ComLib) -> Result<*mut c_void> {
    unsafe {
        let mut rot: *mut c_void = ptr::null_mut();
        let hr = (lib.get_rot)(0, &mut rot);
        if hr != 0 || rot.is_null() {
            bail!("GetRunningObjectTable 失败，hr=0x{:08X}", hr);
        }
        Ok(rot)
    }
}

/// 创建绑定上下文
fn create_bind_ctx(lib: &ComLib) -> Result<*mut c_void> {
    unsafe {
        let mut ctx: *mut c_void = ptr::null_mut();
        let hr = (lib.create_bind_ctx)(0, &mut ctx);
        if hr != 0 || ctx.is_null() {
            bail!("CreateBindCtx 失败，hr=0x{:08X}", hr);
        }
        Ok(ctx)
    }
}

/// 将 Rust 字符串转换为 UTF-16 宽字符数组（以 0 结尾）
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0u16)).collect()
}

/// 将 VT_* 常量（u32）转为 u16 做比较
fn vt_u16(v: u32) -> u16 {
    v as u16
}

/// 安全读取 VARIANT 的 vt 字段（union 访问需要 unsafe）
fn variant_vt(var: &VARIANT) -> u16 {
    unsafe { var.n1.n2().vt }
}

/// 安全读取 VARIANT 的 pdispVal 字段
fn variant_pdisp(var: &VARIANT) -> *mut IDispatch {
    unsafe { *var.n1.n2().n3.pdispVal() }
}

/// 安全读取 VARIANT 的 lVal 字段（i32）
fn variant_lval(var: &VARIANT) -> i32 {
    unsafe { *var.n1.n2().n3.lVal() }
}

/// 安全读取 VARIANT 的 llVal 字段（i64）
fn variant_llval(var: &VARIANT) -> i64 {
    unsafe { *var.n1.n2().n3.llVal() }
}

/// 安全读取 VARIANT 的 ulVal 字段（u32）
fn variant_ulval(var: &VARIANT) -> u32 {
    unsafe { *var.n1.n2().n3.ulVal() }
}

/// 安全读取 VARIANT 的 dblVal 字段（f64）
fn variant_dblval(var: &VARIANT) -> f64 {
    unsafe { *var.n1.n2().n3.dblVal() }
}

/// 安全读取 VARIANT 的 bstrVal 字段
fn variant_bstr(var: &VARIANT) -> *mut u16 {
    unsafe { *var.n1.n2().n3.bstrVal() }
}

/// 安全设置 VARIANT 的 vt 字段
fn set_variant_vt(var: &mut VARIANT, vt: u16) {
    unsafe { var.n1.n2_mut().vt = vt; }
}

/// 安全设置 VARIANT 的 lVal 字段（i32）
fn set_variant_lval(var: &mut VARIANT, v: i32) {
    unsafe { *var.n1.n2_mut().n3.lVal_mut() = v; }
}

/// 将 VARIANT 转换为 i32
fn variant_to_i32(var: &VARIANT) -> Result<i32> {
    match variant_vt(var) {
        vt if vt == vt_u16(VT_I4) => Ok(variant_lval(var) as i32),
        vt if vt == vt_u16(VT_I8) => Ok(variant_llval(var) as i32),
        vt if vt == vt_u16(VT_UI4) => Ok(variant_ulval(var) as i32),
        vt if vt == vt_u16(VT_R8) => Ok(variant_dblval(var) as i32),
        _ => bail!("VARIANT 类型不支持转换为 i32，vt={}", variant_vt(var)),
    }
}

/// 将 VARIANT 转换为字符串（VT_BSTR）
fn variant_to_string(var: &VARIANT) -> Result<String> {
    if variant_vt(var) == vt_u16(VT_BSTR) {
        let bstr = variant_bstr(var);
        if bstr.is_null() {
            return Ok(String::new());
        }
        let len = unsafe { SysStringLen(bstr) };
        let slice = unsafe { std::slice::from_raw_parts(bstr as *const u16, len as usize) };
        Ok(String::from_utf16_lossy(slice))
    } else {
        bail!("VARIANT 不是 BSTR，vt={}", variant_vt(var))
    }
}

/// 安全清理 VARIANT
fn variant_clear(var: &mut VARIANT) {
    unsafe {
        let _ = VariantClear(var);
    }
}

/// 创建 i32 VARIANT
fn variant_i32(v: i32) -> VARIANT {
    unsafe {
        let mut var: VARIANT = mem::zeroed();
        set_variant_vt(&mut var, vt_u16(VT_I4));
        set_variant_lval(&mut var, v);
        var
    }
}

/// IDispatch 调用：通过 vtable 调用 GetIDsOfNames 和 Invoke
/// IDispatch vtable 布局：
///   [0] QueryInterface
///   [1] AddRef
///   [2] Release
///   [3] GetTypeInfoCount
///   [4] GetTypeInfo
///   [5] GetIDsOfNames
///   [6] Invoke
type GetIDsOfNamesFn = unsafe extern "system" fn(
    *mut c_void,
    *const IID,
    *mut *mut u16,
    UINT,
    DWORD,
    *mut i32,
) -> HRESULT;

type InvokeFn = unsafe extern "system" fn(
    *mut c_void,
    i32,
    *const IID,
    DWORD,
    u16,
    *mut DISPPARAMS,
    *mut VARIANT,
    *mut EXCEPINFO,
    *mut UINT,
) -> HRESULT;

/// 读取 COM 对象的 vtable 第 n 个条目（函数指针）
fn vtable_entry(obj: *mut c_void, index: usize) -> *mut c_void {
    unsafe {
        let vtable: *mut *mut c_void = *(obj as *const *mut *mut c_void);
        *vtable.add(index)
    }
}

/// 通过 vtable 调用 IDispatch::GetIDsOfNames
fn dispatch_get_ids_of_names(
    dispatch: *mut IDispatch,
    names: *mut *mut u16,
    count: UINT,
) -> Result<Vec<i32>> {
    unsafe {
        let entry = vtable_entry(dispatch as *mut c_void, 5);
        let get_ids_of_names: GetIDsOfNamesFn = mem::transmute_copy(&entry);
        let mut disp_ids: Vec<i32> = vec![0; count as usize];
        let iid_null = IID_NULL;
        let hr = get_ids_of_names(
            dispatch as *mut c_void,
            &iid_null as *const IID,
            names,
            count,
            LOCALE_USER_DEFAULT,
            disp_ids.as_mut_ptr(),
        );
        if hr != 0 {
            bail!("IDispatch::GetIDsOfNames 失败，hr=0x{:08X}", hr);
        }
        Ok(disp_ids)
    }
}

/// 通过 vtable 调用 IDispatch::Invoke
fn dispatch_invoke(
    dispatch: *mut IDispatch,
    disp_id: i32,
    flags: u16,
    args: &[*mut VARIANT],
) -> Result<VARIANT> {
    unsafe {
        let entry = vtable_entry(dispatch as *mut c_void, 6);
        let invoke: InvokeFn = mem::transmute_copy(&entry);
        let mut disp_params: DISPPARAMS = mem::zeroed();
        if args.is_empty() {
            disp_params.rgvarg = ptr::null_mut();
        } else {
            disp_params.rgvarg = *args.as_ptr();
        }
        disp_params.cArgs = args.len() as UINT;
        disp_params.rgdispidNamedArgs = ptr::null_mut();
        disp_params.cNamedArgs = 0;

        let mut var_result: VARIANT = mem::zeroed();
        VariantInit(&mut var_result);
        let mut excep_info: EXCEPINFO = mem::zeroed();
        let mut arg_err: UINT = 0;

        let hr = invoke(
            dispatch as *mut c_void,
            disp_id,
            &IID_NULL as *const IID,
            LOCALE_USER_DEFAULT,
            flags,
            &mut disp_params as *mut DISPPARAMS,
            &mut var_result as *mut VARIANT,
            &mut excep_info as *mut EXCEPINFO,
            &mut arg_err as *mut UINT,
        );

        if hr != 0 {
            VariantClear(&mut var_result);
            bail!("IDispatch::Invoke 失败，disp_id={}, hr=0x{:08X}", disp_id, hr);
        }

        Ok(var_result)
    }
}

/// 获取属性值（通过 IDispatch Invoke）
fn dispatch_get_property(dispatch: *mut IDispatch, name: &str) -> Result<VARIANT> {
    let wide = to_wide(name);
    let mut wide_ptr = wide.as_ptr() as *mut u16;
    let ids = dispatch_get_ids_of_names(dispatch, &mut wide_ptr, 1)?;
    let var_box = Box::new(variant_i32(0));
    let var_ptr = Box::into_raw(var_box);
    let result = dispatch_invoke(dispatch, ids[0], DISPATCH_PROPERTYGET, &[var_ptr]);
    unsafe {
        let _ = Box::from_raw(var_ptr);
    }
    result
}

/// 调用方法（无参数）
fn dispatch_call_method0(dispatch: *mut IDispatch, name: &str) -> Result<VARIANT> {
    let wide = to_wide(name);
    let mut wide_ptr = wide.as_ptr() as *mut u16;
    let ids = dispatch_get_ids_of_names(dispatch, &mut wide_ptr, 1)?;
    dispatch_invoke(dispatch, ids[0], DISPATCH_METHOD, &[])
}

/// 调用方法（1 个 i32 参数）
fn dispatch_call_method1_i32(dispatch: *mut IDispatch, name: &str, arg: i32) -> Result<VARIANT> {
    let wide = to_wide(name);
    let mut wide_ptr = wide.as_ptr() as *mut u16;
    let ids = dispatch_get_ids_of_names(dispatch, &mut wide_ptr, 1)?;
    let var_box = Box::new(variant_i32(arg));
    let var_ptr = Box::into_raw(var_box);
    let result = dispatch_invoke(dispatch, ids[0], DISPATCH_METHOD, &[var_ptr]);
    unsafe {
        let _ = Box::from_raw(var_ptr);
    }
    result
}

/// 通过 vtable 调用 IUnknown::Release
fn iunknown_release(unk: *mut c_void) {
    unsafe {
        let entry = vtable_entry(unk, 2);
        let release: unsafe extern "system" fn(*mut c_void) -> winapi::shared::minwindef::ULONG =
            mem::transmute_copy(&entry);
        let _ = release(unk);
    }
}

/// 通过 vtable 调用 IUnknown::QueryInterface
fn iunknown_query_interface(unk: *mut c_void, iid: *const GUID) -> Result<*mut c_void> {
    unsafe {
        let entry = vtable_entry(unk, 0);
        let qi: unsafe extern "system" fn(*mut c_void, *const IID, *mut *mut c_void) -> HRESULT =
            mem::transmute_copy(&entry);
        let mut out: *mut c_void = ptr::null_mut();
        let hr = qi(unk, iid, &mut out);
        if hr != 0 || out.is_null() {
            bail!("QueryInterface 失败，hr=0x{:08X}", hr);
        }
        Ok(out)
    }
}

/// 检查显示名称是否像演示文稿文件
fn looks_like_presentation_file(display_name: &str) -> bool {
    if display_name.is_empty() {
        return false;
    }
    let lower = display_name.to_lowercase();
    [".pptx", ".pptm", ".ppt", ".ppsx", ".ppsm", ".pps", ".potx", ".potm", ".pot", ".dps", ".dpt"]
        .iter()
        .any(|ext| lower.contains(ext))
}

/// 检查显示名称是否是 Application Moniker
fn is_application_moniker(display_name: &str) -> bool {
    if display_name.is_empty() {
        return false;
    }
    let app_monikers = [
        "!{91493441-5A91-11CF-8700-00AA0060263B}",
        "!{44720441-94BF-4940-926D-4F38FECF2A48}",
    ];
    app_monikers.iter().any(|m| display_name.eq_ignore_ascii_case(m))
}

/// 获取 Moniker 的显示名称（通过 vtable 调用 IMoniker::GetDisplayName）
type GetDisplayNameFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut *mut u16,
) -> HRESULT;

fn moniker_display_name(
    moniker: *mut c_void,
    bind_ctx: *mut c_void,
) -> Result<String> {
    let entry = vtable_entry(moniker, 7); // IMoniker vtable [7] = GetDisplayName
    let get_display_name: GetDisplayNameFn = unsafe { mem::transmute_copy(&entry) };
    let mut display_name: *mut u16 = ptr::null_mut();
    let hr = unsafe {
        get_display_name(moniker, bind_ctx, ptr::null_mut(), &mut display_name)
    };
    if hr != 0 || display_name.is_null() {
        bail!("IMoniker::GetDisplayName 失败");
    }
    let mut len: usize = 0;
    unsafe {
        while *display_name.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(display_name as *const u16, len);
        let s = String::from_utf16_lossy(slice);
        winapi::um::combaseapi::CoTaskMemFree(display_name as *mut c_void);
        Ok(s)
    }
}

/// 处理单个 ROT moniker，返回 (dispatch_ptr, priority) 或 None
fn process_rot_moniker(
    moniker: *mut c_void,
    rot: *mut c_void,
    bind_ctx: *mut c_void,
    _lib: &ComLib,
) -> Option<(*mut IDispatch, i32)> {
    unsafe {
        let display_name = match moniker_display_name(moniker, bind_ctx) {
            Ok(s) => s,
            Err(_) => return None,
        };

        let is_app_moniker = is_application_moniker(&display_name);
        let is_pres_file = looks_like_presentation_file(&display_name);

        if !is_app_moniker && !is_pres_file {
            return None;
        }

        let mut com_object: *mut c_void = ptr::null_mut();
        // IRunningObjectTable::GetObject 在 vtable [4]
        let vtable_rot = *(rot as *const *mut *mut c_void);
        let get_object: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *mut *mut c_void,
        ) -> HRESULT = mem::transmute_copy(&*vtable_rot.add(4));
        let hr = get_object(rot, moniker, &mut com_object);
        if hr != 0 || com_object.is_null() {
            return None;
        }

        let candidate_dispatch: *mut IDispatch;
        let keep_alive: bool;

        if is_app_moniker {
            // 直接是 Application 对象，QueryInterface IDispatch
            match iunknown_query_interface(com_object, &IID_IDISPATCH) {
                Ok(disp_ptr) => {
                    keep_alive = true;
                    candidate_dispatch = disp_ptr as *mut IDispatch;
                }
                Err(_) => return None,
            }
        } else {
            // 是演示文稿文件，获取其 Application 属性
            match dispatch_get_property(com_object as *mut IDispatch, "Application") {
                Ok(var_app) => {
                    if variant_vt(&var_app) == vt_u16(VT_DISPATCH)
                        && !variant_pdisp(&var_app).is_null()
                    {
                        let app_ptr = variant_pdisp(&var_app);
                        keep_alive = true;
                        candidate_dispatch = app_ptr as *mut IDispatch;
                    } else {
                        let mut v = var_app;
                        variant_clear(&mut v);
                        return None;
                    }
                    let mut v = var_app;
                    variant_clear(&mut v);
                }
                Err(_) => return None,
            }
        }

        if candidate_dispatch.is_null() {
            return None;
        }

        let priority = compute_priority(candidate_dispatch);

        if !keep_alive {
            iunknown_release(candidate_dispatch as *mut c_void);
        }

        if priority > 0 {
            Some((candidate_dispatch, priority))
        } else {
            Some((candidate_dispatch, 0))
        }
    }
}

/// 遍历 ROT，查找最佳匹配的 PowerPoint Application 对象
fn find_best_powerpoint_in_rot(lib: &ComLib) -> Result<Option<(*mut IDispatch, i32)>> {
    let rot = get_rot(lib)?;
    let bind_ctx = create_bind_ctx(lib)?;

    unsafe {
        // IRunningObjectTable::EnumRunning 在 vtable [5]
        let vtable_rot = *(rot as *const *mut *mut c_void);
        let enum_running: unsafe extern "system" fn(
            *mut c_void,
            *mut *mut c_void,
        ) -> HRESULT = mem::transmute_copy(&*vtable_rot.add(5));
        let mut enum_moniker: *mut c_void = ptr::null_mut();
        let hr = enum_running(rot, &mut enum_moniker);
        if hr != 0 || enum_moniker.is_null() {
            warn!("IRunningObjectTable::EnumRunning 失败，hr=0x{:08X}", hr);
            return Ok(None);
        }

        // IEnumMoniker::Next 在 vtable [3]
        let vtable_enum = *(enum_moniker as *const *mut *mut c_void);
        let next: unsafe extern "system" fn(
            *mut c_void,
            winapi::shared::minwindef::ULONG,
            *mut *mut c_void,
            *mut winapi::shared::minwindef::ULONG,
        ) -> HRESULT = mem::transmute_copy(&*vtable_enum.add(3));

        let mut best_dispatch: *mut IDispatch = ptr::null_mut();
        let mut best_priority: i32 = 0;

        let mut moniker: *mut c_void = ptr::null_mut();
        let mut fetched: winapi::shared::minwindef::ULONG = 0;

        loop {
            let hr = next(enum_moniker, 1, &mut moniker, &mut fetched);
            if hr != 0 || fetched == 0 {
                break;
            }

            if let Some((dispatch, priority)) =
                process_rot_moniker(moniker, rot, bind_ctx, lib)
            {
                if priority > best_priority {
                    best_priority = priority;
                    best_dispatch = dispatch;
                }
            }

            if !moniker.is_null() {
                // IUnknown::Release 在 vtable [2]
                let vtable_mk = *(moniker as *const *mut *mut c_void);
                let release: unsafe extern "system" fn(*mut c_void) -> winapi::shared::minwindef::ULONG =
                    mem::transmute_copy(&*vtable_mk.add(2));
                let _ = release(moniker);
                moniker = ptr::null_mut();
            }
        }

        // IUnknown::Release for enum_moniker
        let vtable_enum2 = *(enum_moniker as *const *mut *mut c_void);
        let release_enum: unsafe extern "system" fn(*mut c_void) -> winapi::shared::minwindef::ULONG =
            mem::transmute_copy(&*vtable_enum2.add(2));
        let _ = release_enum(enum_moniker);

        // IUnknown::Release for rot
        let vtable_rot2 = *(rot as *const *mut *mut c_void);
        let release_rot: unsafe extern "system" fn(*mut c_void) -> winapi::shared::minwindef::ULONG =
            mem::transmute_copy(&*vtable_rot2.add(2));
        let _ = release_rot(rot);

        if best_dispatch.is_null() {
            Ok(None)
        } else {
            Ok(Some((best_dispatch, best_priority)))
        }
    }
}

/// 计算 PowerPoint Application 对象的优先级
/// 0: 未连接；1: 有 ActivePresentation；2: 有 SlideShowWindow；3: 活动放映窗口
fn compute_priority(dispatch: *mut IDispatch) -> i32 {
    match dispatch_get_property(dispatch, "ActivePresentation") {
        Ok(var_pres) => {
            if variant_vt(&var_pres) == vt_u16(VT_DISPATCH)
                && !variant_pdisp(&var_pres).is_null()
            {
                let pres_ptr = variant_pdisp(&var_pres) as *mut IDispatch;
                let mut v = var_pres;
                variant_clear(&mut v);

                match dispatch_get_property(pres_ptr, "SlideShowWindow") {
                    Ok(var_ssw) => {
                        if variant_vt(&var_ssw) == vt_u16(VT_DISPATCH)
                            && !variant_pdisp(&var_ssw).is_null()
                        {
                            let ssw_ptr =
                                variant_pdisp(&var_ssw) as *mut IDispatch;
                            let mut v1 = var_ssw;
                            variant_clear(&mut v1);

                            match dispatch_get_property(ssw_ptr, "Active") {
                                Ok(var_active) => {
                                    let is_active =
                                        match variant_to_i32(&var_active) {
                                            Ok(v) => v == -1,
                                            Err(_) => false,
                                        };
                                    let mut v = var_active;
                                    variant_clear(&mut v);
                                    let _ = iunknown_release(pres_ptr as *mut c_void);
                                    if is_active {
                                        3
                                    } else {
                                        2
                                    }
                                }
                                Err(_) => {
                                    let _ = iunknown_release(pres_ptr as *mut c_void);
                                    2
                                }
                            }
                        } else {
                            let _ = iunknown_release(pres_ptr as *mut c_void);
                            1
                        }
                    }
                    Err(_) => {
                        let _ = iunknown_release(pres_ptr as *mut c_void);
                        1
                    }
                }
            } else {
                let mut v = var_pres;
                variant_clear(&mut v);
                0
            }
        }
        Err(_) => 0,
    }
}

/// 从 PowerPoint Application 获取当前幻灯片信息
fn get_slide_info_from_app(dispatch: *mut IDispatch) -> Result<SlideInfo> {
    let var_pres = dispatch_get_property(dispatch, "ActivePresentation")?;
    if variant_vt(&var_pres) != vt_u16(VT_DISPATCH)
        || variant_pdisp(&var_pres).is_null()
    {
        bail!("没有活跃的演示文稿");
    }
    let pres_ptr = variant_pdisp(&var_pres) as *mut IDispatch;

    // 获取 Slides.Count
    let var_slides = dispatch_get_property(pres_ptr, "Slides")?;
    let slides_ptr = if variant_vt(&var_slides) == vt_u16(VT_DISPATCH) {
        variant_pdisp(&var_slides) as *mut IDispatch
    } else {
        let mut v = var_slides;
        variant_clear(&mut v);
        bail!("Slides 不是对象");
    };
    let mut v1 = var_slides;
    variant_clear(&mut v1);

    let var_count = dispatch_get_property(slides_ptr, "Count")?;
    let total = variant_to_i32(&var_count)?.max(0) as usize;
    let mut v = var_count;
    variant_clear(&mut v);

    // 获取当前放映页索引
    let mut current_index: usize = 0;

    let var_pres2 = dispatch_get_property(dispatch, "ActivePresentation")?;
    let pres_ptr2 = if variant_vt(&var_pres2) == vt_u16(VT_DISPATCH) {
        variant_pdisp(&var_pres2) as *mut IDispatch
    } else {
        let mut v = var_pres2;
        variant_clear(&mut v);
        bail!("ActivePresentation 不是对象");
    };

    if let Ok(var_ssw) = dispatch_get_property(pres_ptr2, "SlideShowWindow") {
        if variant_vt(&var_ssw) == vt_u16(VT_DISPATCH)
            && !variant_pdisp(&var_ssw).is_null()
        {
            let ssw_ptr = variant_pdisp(&var_ssw) as *mut IDispatch;
            if let Ok(var_view) = dispatch_get_property(ssw_ptr, "View") {
                if variant_vt(&var_view) == vt_u16(VT_DISPATCH)
                    && !variant_pdisp(&var_view).is_null()
                {
                    let view_ptr = variant_pdisp(&var_view) as *mut IDispatch;
                    if let Ok(var_slide) = dispatch_get_property(view_ptr, "Slide") {
                        if variant_vt(&var_slide) == vt_u16(VT_DISPATCH)
                            && !variant_pdisp(&var_slide).is_null()
                        {
                            let slide_ptr =
                                variant_pdisp(&var_slide) as *mut IDispatch;
                            if let Ok(var_index) =
                                dispatch_get_property(slide_ptr, "SlideIndex")
                            {
                                current_index =
                                    variant_to_i32(&var_index)?.max(1) as usize;
                                let mut v = var_index;
                                variant_clear(&mut v);
                            }
                            let mut v = var_slide;
                            variant_clear(&mut v);
                        }
                    }
                    let mut v = var_view;
                    variant_clear(&mut v);
                }
            }
            let mut v = var_ssw;
            variant_clear(&mut v);
        }
    }
    let mut v = var_pres2;
    variant_clear(&mut v);

    if current_index == 0 {
        current_index = 1;
    }
    if current_index > total && total > 0 {
        current_index = total;
    }

    // 获取演示文稿名称作为 key
    let var_pres3 = dispatch_get_property(dispatch, "ActivePresentation")?;
    let key = match dispatch_get_property(pres_ptr, "Name") {
        Ok(var_name) => {
            let s = variant_to_string(&var_name).unwrap_or_else(|_| "Unknown".to_string());
            let mut v = var_name;
            variant_clear(&mut v);
            s
        }
        Err(_) => "Unknown".to_string(),
    };
    let mut v = var_pres3;
    variant_clear(&mut v);

    // 释放 pres_ptr
    let _ = iunknown_release(pres_ptr as *mut c_void);

    Ok(SlideInfo {
        index: current_index.saturating_sub(1),
        total,
        key,
    })
}

/// 导航到指定幻灯片（1-based）
fn navigate_to_slide(dispatch: *mut IDispatch, slide_number: i32) -> Result<()> {
    let var_pres = dispatch_get_property(dispatch, "ActivePresentation")?;
    let pres_ptr = if variant_vt(&var_pres) == vt_u16(VT_DISPATCH) {
        variant_pdisp(&var_pres) as *mut IDispatch
    } else {
        let mut v = var_pres;
        variant_clear(&mut v);
        bail!("ActivePresentation 不是对象");
    };
    let mut v = var_pres;
    variant_clear(&mut v);

    let var_slides = dispatch_get_property(pres_ptr, "Slides")?;
    let slides_ptr = if variant_vt(&var_slides) == vt_u16(VT_DISPATCH) {
        variant_pdisp(&var_slides) as *mut IDispatch
    } else {
        let mut v = var_slides;
        variant_clear(&mut v);
        bail!("Slides 不是对象");
    };
    let mut v1 = var_slides;
    variant_clear(&mut v1);

    let var_item = dispatch_call_method1_i32(slides_ptr, "Item", slide_number)?;
    let slide_ptr = if variant_vt(&var_item) == vt_u16(VT_DISPATCH) {
        variant_pdisp(&var_item) as *mut IDispatch
    } else {
        let mut v = var_item;
        variant_clear(&mut v);
        bail!("Slides.Item 返回非对象");
    };
    let mut v2 = var_item;
    variant_clear(&mut v2);

    dispatch_call_method0(slide_ptr, "Select")?;

    let _ = iunknown_release(slide_ptr as *mut c_void);
    let _ = iunknown_release(slides_ptr as *mut c_void);
    let _ = iunknown_release(pres_ptr as *mut c_void);

    Ok(())
}

// ============================================================================
// ComPptController：通过 CoCreateInstance 创建 PowerPoint 实例
// ============================================================================

pub struct ComPptController {
    com: ComInitializer,
    dispatch: Option<*mut IDispatch>,
}

impl ComPptController {
    pub fn new() -> Result<Self> {
        let com = ComInitializer::new()?;
        let lib = &com.lib;
        let dispatch = create_com_instance(lib, &CLSID_POWERPOINT)
            .map(Some)
            .or_else(|e| {
                warn!("创建 PowerPoint 实例失败：{}，尝试 WPS", e);
                create_com_instance(lib, &CLSID_WPS).map(Some)
            })?;
        Ok(Self { com, dispatch })
    }
}

impl Drop for ComPptController {
    fn drop(&mut self) {
        if let Some(dispatch) = self.dispatch {
            iunknown_release(dispatch as *mut c_void);
        }
    }
}

impl PptController for ComPptController {
    fn backend(&self) -> PptBackend {
        PptBackend::Com
    }

    fn detect(&self) -> Result<bool> {
        match self.dispatch {
            Some(dispatch) => {
                let result = dispatch_get_property(dispatch, "ActivePresentation");
                Ok(result.is_ok())
            }
            None => Ok(false),
        }
    }

    fn current_slide(&self) -> Result<SlideInfo> {
        match self.dispatch {
            Some(dispatch) => get_slide_info_from_app(dispatch),
            None => bail!("PowerPoint 未连接"),
        }
    }

    fn navigate(&self, delta: i32) -> Result<()> {
        match self.dispatch {
            Some(dispatch) => {
                let info = get_slide_info_from_app(dispatch)?;
                let target = (info.index as i32 + delta + 1).max(1);
                navigate_to_slide(dispatch, target)
            }
            None => bail!("PowerPoint 未连接"),
        }
    }
}

// ============================================================================
// RotPptController：通过 ROT 查找已运行的 PowerPoint/WPS 实例
// ============================================================================

// 默认 COM 函数（用于 Default 实现的占位符）
unsafe extern "system" fn null_co_initialize(_: *mut c_void) -> HRESULT { 0 }
unsafe extern "system" fn null_co_uninitialize() {}
unsafe extern "system" fn null_co_create_instance(
    _: *const GUID, _: *mut c_void, _: DWORD, _: *const IID, _: *mut *mut c_void,
) -> HRESULT { -1 }
unsafe extern "system" fn null_get_rot(_: DWORD, _: *mut *mut c_void) -> HRESULT { -1 }
unsafe extern "system" fn null_create_bind_ctx(_: DWORD, _: *mut *mut c_void) -> HRESULT { -1 }
unsafe extern "system" fn null_clsid_from_progid(_: *mut u16, _: *mut GUID) -> HRESULT { -1 }

pub struct RotPptController {
    com: ComInitializer,
}

impl RotPptController {
    pub fn new() -> Result<Self> {
        let com = ComInitializer::new()?;
        Ok(Self { com })
    }

    fn find_powerpoint(&self) -> Result<Option<*mut IDispatch>> {
        match find_best_powerpoint_in_rot(&self.com.lib) {
            Ok(Some((dispatch, _priority))) => Ok(Some(dispatch)),
            Ok(None) => Ok(None),
            Err(e) => {
                warn!("ROT 查找 PowerPoint 失败：{}", e);
                Ok(None)
            }
        }
    }
}

impl Default for RotPptController {
    fn default() -> Self {
        Self {
            com: ComInitializer {
                lib: ComLib {
                    ole32: ptr::null_mut(),
                    oleaut32: ptr::null_mut(),
                    co_initialize: null_co_initialize,
                    co_uninitialize: null_co_uninitialize,
                    co_create_instance: null_co_create_instance,
                    get_rot: null_get_rot,
                    create_bind_ctx: null_create_bind_ctx,
                    clsid_from_progid: null_clsid_from_progid,
                },
                initialized: false,
            },
        }
    }
}

impl PptController for RotPptController {
    fn backend(&self) -> PptBackend {
        PptBackend::Rot
    }

    fn detect(&self) -> Result<bool> {
        match self.find_powerpoint()? {
            Some(_dispatch) => Ok(true),
            None => Ok(false),
        }
    }

    fn current_slide(&self) -> Result<SlideInfo> {
        match self.find_powerpoint()? {
            Some(dispatch) => get_slide_info_from_app(dispatch),
            None => bail!("未在 ROT 中找到运行的 PowerPoint"),
        }
    }

    fn navigate(&self, delta: i32) -> Result<()> {
        match self.find_powerpoint()? {
            Some(dispatch) => {
                let info = get_slide_info_from_app(dispatch)?;
                let target = (info.index as i32 + delta + 1).max(1);
                navigate_to_slide(dispatch, target)
            }
            None => bail!("未在 ROT 中找到运行的 PowerPoint"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clsid_bytes() {
        assert_eq!(CLSID_POWERPOINT.Data1, 0x91493441);
        assert_eq!(CLSID_POWERPOINT.Data2, 0x5A91);
        assert_eq!(CLSID_POWERPOINT.Data3, 0x11CF);
        assert_eq!(
            CLSID_POWERPOINT.Data4,
            [0x87, 0x00, 0x00, 0xAA, 0x00, 0x60, 0x26, 0x3B]
        );
    }

    #[test]
    fn test_variant_to_i32() {
        unsafe {
            let mut var: VARIANT = mem::zeroed();
            set_variant_vt(&mut var, vt_u16(VT_I4));
            set_variant_lval(&mut var, 42);
            assert_eq!(variant_to_i32(&var).unwrap(), 42);
        }
    }

    #[test]
    fn test_to_wide() {
        let wide = to_wide("test");
        assert_eq!(wide.last(), Some(&0));
        assert_eq!(&wide[..4], &[116, 101, 115, 116]);
    }
}
