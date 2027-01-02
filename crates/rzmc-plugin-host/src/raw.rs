use jni::sys::{JNIEnv, jboolean, jclass, jdoubleArray, jint, jlongArray, jobjectArray, jstring};
use std::ptr;

pub type RawEnv = *mut JNIEnv;

pub unsafe fn get_string(env: RawEnv, s: jstring) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe {
        let f = &(**env).v1_1;
        let len = (f.GetStringLength)(env, s) as usize;
        let chars = (f.GetStringChars)(env, s, ptr::null_mut());
        if chars.is_null() {
            return String::new();
        }
        let units = std::slice::from_raw_parts(chars, len);
        let out = String::from_utf16_lossy(units);
        (f.ReleaseStringChars)(env, s, chars);
        out
    }
}

pub unsafe fn new_string(env: RawEnv, s: &str) -> jstring {
    let units: Vec<u16> = s.encode_utf16().collect();
    unsafe { ((**env).v1_1.NewString)(env, units.as_ptr(), units.len() as jint) }
}

pub unsafe fn new_long_array(env: RawEnv, values: &[i64]) -> jlongArray {
    unsafe {
        let f = &(**env).v1_1;
        let arr = (f.NewLongArray)(env, values.len() as jint);
        if !arr.is_null() && !values.is_empty() {
            (f.SetLongArrayRegion)(env, arr, 0, values.len() as jint, values.as_ptr());
        }
        arr
    }
}

pub unsafe fn new_double_array(env: RawEnv, values: &[f64]) -> jdoubleArray {
    unsafe {
        let f = &(**env).v1_1;
        let arr = (f.NewDoubleArray)(env, values.len() as jint);
        if !arr.is_null() && !values.is_empty() {
            (f.SetDoubleArrayRegion)(env, arr, 0, values.len() as jint, values.as_ptr());
        }
        arr
    }
}

pub unsafe fn new_int_array(env: RawEnv, values: &[i32]) -> jni::sys::jintArray {
    unsafe {
        let f = &(**env).v1_1;
        let arr = (f.NewIntArray)(env, values.len() as jint);
        if !arr.is_null() && !values.is_empty() {
            (f.SetIntArrayRegion)(env, arr, 0, values.len() as jint, values.as_ptr());
        }
        arr
    }
}

pub unsafe fn set_doubles(env: RawEnv, arr: jdoubleArray, values: &[f64]) {
    if arr.is_null() {
        return;
    }
    unsafe {
        let len = ((**env).v1_1.GetArrayLength)(env, arr) as usize;
        let n = len.min(values.len());
        ((**env).v1_1.SetDoubleArrayRegion)(env, arr, 0, n as jint, values.as_ptr());
    }
}

pub unsafe fn new_string_array(env: RawEnv, string_class: jclass, values: &[String]) -> jobjectArray {
    unsafe {
        let f = &(**env).v1_1;
        let arr = (f.NewObjectArray)(env, values.len() as jint, string_class, ptr::null_mut());
        for (i, v) in values.iter().enumerate() {
            let s = new_string(env, v);
            (f.SetObjectArrayElement)(env, arr, i as jint, s);
            (f.DeleteLocalRef)(env, s);
        }
        arr
    }
}

pub unsafe fn read_string_array(env: RawEnv, arr: jobjectArray) -> Vec<String> {
    if arr.is_null() {
        return Vec::new();
    }
    unsafe {
        let f = &(**env).v1_1;
        let len = (f.GetArrayLength)(env, arr);
        let mut out = Vec::with_capacity(len as usize);
        for i in 0..len {
            let s = (f.GetObjectArrayElement)(env, arr, i);
            out.push(get_string(env, s));
            (f.DeleteLocalRef)(env, s);
        }
        out
    }
}

pub unsafe fn read_double_array(env: RawEnv, arr: jdoubleArray) -> Vec<f64> {
    if arr.is_null() {
        return Vec::new();
    }
    unsafe {
        let f = &(**env).v1_1;
        let len = (f.GetArrayLength)(env, arr) as usize;
        let mut out = vec![0f64; len];
        (f.GetDoubleArrayRegion)(env, arr, 0, len as jint, out.as_mut_ptr());
        out
    }
}

pub unsafe fn exception_pending(env: RawEnv) -> bool {
    unsafe { ((**env).v1_2.ExceptionCheck)(env) }
}

pub unsafe fn describe_and_clear(env: RawEnv) {
    unsafe {
        ((**env).v1_1.ExceptionDescribe)(env);
        ((**env).v1_1.ExceptionClear)(env);
    }
}

pub fn jbool(b: bool) -> jboolean {
    b
}

pub unsafe fn push_frame(env: RawEnv, capacity: jint) {
    unsafe { ((**env).v1_2.PushLocalFrame)(env, capacity) };
}

pub unsafe fn pop_frame(env: RawEnv) {
    unsafe { ((**env).v1_2.PopLocalFrame)(env, ptr::null_mut()) };
}

pub unsafe fn read_byte_array(env: RawEnv, arr: jni::sys::jbyteArray) -> Option<Vec<u8>> {
    if arr.is_null() {
        return None;
    }
    unsafe {
        let f = &(**env).v1_1;
        let len = (f.GetArrayLength)(env, arr) as usize;
        let mut out = vec![0u8; len];
        (f.GetByteArrayRegion)(env, arr, 0, len as jint, out.as_mut_ptr() as *mut jni::sys::jbyte);
        Some(out)
    }
}
