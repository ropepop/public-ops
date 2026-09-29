use ::jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::{jboolean, jlong, jstring},
};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn text(env: &mut JNIEnv, value: &JString) -> Result<String, String> {
    env.get_string(value)
        .map(Into::into)
        .map_err(|_| "unable to read health bridge input".into())
}

fn bridge(
    mut env: JNIEnv,
    operation: impl FnOnce(&mut JNIEnv) -> Result<String, String>,
) -> jstring {
    let result = catch_unwind(AssertUnwindSafe(|| operation(&mut env)))
        .unwrap_or_else(|_| Err("native health evaluation failed".into()));
    match result {
        Ok(output) => match env.new_string(output) {
            Ok(output) => output.into_raw(),
            Err(_) => {
                let _ = env.throw_new(
                    "java/lang/IllegalStateException",
                    "unable to encode health bridge output",
                );
                std::ptr::null_mut()
            }
        },
        Err(error) => {
            // Errors contain field names only, never configuration values or
            // probe contents. A pending Java exception keeps failures visible.
            let _ = env.throw_new("java/lang/IllegalStateException", error);
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_lv_jolkins_pixelorchestrator_health_NativeHealth_buildProbe(
    env: JNIEnv,
    _class: JClass,
    config: JString,
) -> jstring {
    bridge(env, |env| crate::build_probe(&text(env, &config)?))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_lv_jolkins_pixelorchestrator_health_NativeHealth_interpretProbe(
    env: JNIEnv,
    _class: JClass,
    config: JString,
    ok: jboolean,
    stdout: JString,
    now_epoch: jlong,
) -> jstring {
    bridge(env, |env| {
        crate::interpret_probe(
            &text(env, &config)?,
            ok != 0,
            &text(env, &stdout)?,
            now_epoch,
        )
        .map(|snapshot| snapshot.to_string())
    })
}
