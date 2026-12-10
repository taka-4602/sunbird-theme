//! Renders a Unicode emoji sequence to a PNG with Android's `Canvas`/`Paint`
//! over JNI — the system emoji font (`"system"`) or a custom font file — and
//! answers a `data:image/png;base64,...` URI for Phoenix's image loader.

use std::{
   ffi::CString,
   fs,
   path::Path,
   ptr,
};

use base64::{
   Engine,
   engine::general_purpose::STANDARD,
};
use jni_sys::{
   JNIEnv,
   jclass,
   jobject,
   jvalue,
};

use crate::jvm::{
   Class,
   STRING,
   class,
   clear_exception,
   env,
   jni,
   method,
   read_bytes,
   signature,
   static_method,
};

const TYPEFACE: Class = class!(android::graphics::Typeface);
const BITMAP: Class = class!(android::graphics::Bitmap);
const BITMAP_CONFIG: Class = class!(android::graphics::Bitmap.Config);
const COMPRESS_FORMAT: Class = class!(android::graphics::Bitmap.CompressFormat);
const CANVAS: Class = class!(android::graphics::Canvas);
const PAINT: Class = class!(android::graphics::Paint);
const PAINT_ALIGN: Class = class!(android::graphics::Paint.Align);
const RECT: Class = class!(android::graphics::Rect);
const BAOS: Class = class!(java::io::ByteArrayOutputStream);
const OUTPUT_STREAM: Class = class!(java::io::OutputStream);

const SIZE: i32 = 128;
const ANTI_ALIAS: i32 = 1;

/// Renders `codepoints` (dash-separated hex) with `font` into `out_path` and
/// returns a `data:` URI. The rendered PNG is cached at `out_path`, so a hit
/// only reads the file.
pub fn draw_emoji(codepoints: &str, font: &str, out_path: &str) -> Option<String> {
   let out = Path::new(out_path);
   if let Ok(png) = fs::read(out)
      && !png.is_empty()
   {
      return Some(data_uri(&png));
   }
   let text = decode_codepoints(codepoints)?;
   let env = env()?;
   // SAFETY: `env` belongs to the current thread, and PushLocalFrame frees the
   // local references the block creates.
   unsafe {
      if jni!(env, PushLocalFrame, 64) != 0 {
         clear_exception(env);
         return None;
      }
      let result = draw_in_frame(env, &text, font);
      jni!(env, PopLocalFrame, ptr::null_mut());
      let png = result?;
      write_atomic(out, &png)?;
      Some(data_uri(&png))
   }
}

fn data_uri(png: &[u8]) -> String {
   format!("data:image/png;base64,{}", STANDARD.encode(png))
}

/// `"1f44d-1f3fd-fe0f"` into the emoji text it names.
fn decode_codepoints(codepoints: &str) -> Option<String> {
   let mut out = String::new();
   for part in codepoints.split('-') {
      let cp = u32::from_str_radix(part, 16).ok()?;
      out.push(char::from_u32(cp)?);
   }
   (!out.is_empty()).then_some(out)
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Option<()> {
   let parent = target.parent()?;
   fs::create_dir_all(parent).ok()?;
   let tmp = parent.join(format!(
      ".emoji-{:08x}.tmp",
      crc32fast::hash(bytes)
   ));
   fs::write(&tmp, bytes).ok()?;
   if fs::rename(&tmp, target).is_err() {
      let _ = fs::remove_file(&tmp);
      return None;
   }
   Some(())
}

fn jstring(env: *mut JNIEnv, text: &str) -> Option<jobject> {
   let text = CString::new(text).ok()?;
   // SAFETY: env is current, the text is NUL-terminated.
   let string = unsafe { jni!(env, NewStringUTF, text.as_ptr()) };
   if string.is_null() {
      // SAFETY: env is current.
      unsafe { clear_exception(env) };
      return None;
   }
   Some(string)
}

/// # Safety
///
/// `env` is the current thread's `JNIEnv` inside a local frame.
unsafe fn typeface(env: *mut JNIEnv, font: &str) -> Option<jobject> {
   // SAFETY: forwarded from the caller.
   unsafe {
      let class = TYPEFACE.find(env).ok()?;
      if font.is_empty() || font == "system" {
         let field = jni!(
            env,
            GetStaticFieldID,
            class,
            c"DEFAULT".as_ptr(),
            c"Landroid/graphics/Typeface;".as_ptr()
         );
         if field.is_null() {
            clear_exception(env);
            return None;
         }
         return Some(jni!(env, GetStaticObjectField, class, field));
      }
      if !Path::new(font).is_file() {
         return None;
      }
      let create = static_method(
         env,
         class,
         c"createFromFile",
         signature!((STRING) -> TYPEFACE),
      )
      .ok()?;
      let path = jstring(env, font)?;
      let face = jni!(
         env,
         CallStaticObjectMethodA,
         class,
         create,
         [jvalue { l: path }].as_ptr()
      );
      if face.is_null() || jni!(env, ExceptionCheck) {
         clear_exception(env);
         return None;
      }
      Some(face)
   }
}

/// A class's enum-like static field holding an object of that same class
/// (`Bitmap.Config.ARGB_8888`, `Paint.Align.CENTER`, `CompressFormat.PNG`).
///
/// # Safety
///
/// `env` is current, `class` is live.
unsafe fn static_value(
   env: *mut JNIEnv,
   class: jclass,
   class_sig: Class,
   name: &CString,
) -> Option<jobject> {
   let descriptor = [b"L", class_sig.slashed(), b";", b"\0"].concat();
   // SAFETY: forwarded from the caller; the descriptor names the class itself.
   unsafe {
      let field = jni!(
         env,
         GetStaticFieldID,
         class,
         name.as_ptr(),
         descriptor.as_ptr().cast()
      );
      if field.is_null() {
         clear_exception(env);
         return None;
      }
      let value = jni!(env, GetStaticObjectField, class, field);
      if value.is_null() {
         clear_exception(env);
         return None;
      }
      Some(value)
   }
}

/// # Safety
///
/// `env` is the current thread's `JNIEnv` inside a local frame.
unsafe fn draw_in_frame(env: *mut JNIEnv, text: &str, font: &str) -> Option<Vec<u8>> {
   // SAFETY: every class and method ID is looked up before use, and each call
   // that can throw is checked before its result is used.
   unsafe {
      let face = typeface(env, font)?;

      let bitmap_class = BITMAP.find(env).ok()?;
      let config = static_value(env, BITMAP_CONFIG.find(env).ok()?, BITMAP_CONFIG, &CString::new("ARGB_8888").ok()?)?;
      let create_bitmap = static_method(
         env,
         bitmap_class,
         c"createBitmap",
         signature!((int, int, BITMAP_CONFIG) -> BITMAP),
      )
      .ok()?;
      let bitmap = jni!(
         env,
         CallStaticObjectMethodA,
         bitmap_class,
         create_bitmap,
         [jvalue { i: SIZE }, jvalue { i: SIZE }, jvalue { l: config }].as_ptr()
      );
      if bitmap.is_null() {
         clear_exception(env);
         return None;
      }

      let canvas_class = CANVAS.find(env).ok()?;
      let canvas_new = method(env, canvas_class, c"<init>", signature!((BITMAP) -> void)).ok()?;
      let canvas = jni!(
         env,
         NewObjectA,
         canvas_class,
         canvas_new,
         [jvalue { l: bitmap }].as_ptr()
      );
      if canvas.is_null() {
         clear_exception(env);
         return None;
      }

      let paint_class = PAINT.find(env).ok()?;
      let paint_new = method(env, paint_class, c"<init>", signature!((int) -> void)).ok()?;
      let paint = jni!(
         env,
         NewObjectA,
         paint_class,
         paint_new,
         [jvalue { i: ANTI_ALIAS }].as_ptr()
      );
      if paint.is_null() {
         clear_exception(env);
         return None;
      }
      let set_typeface = method(
         env,
         paint_class,
         c"setTypeface",
         signature!((TYPEFACE) -> TYPEFACE),
      )
      .ok()?;
      jni!(
         env,
         CallObjectMethodA,
         paint,
         set_typeface,
         [jvalue { l: face }].as_ptr()
      );
      let set_size = method(env, paint_class, c"setTextSize", signature!((float) -> void)).ok()?;
      let align = static_value(env, PAINT_ALIGN.find(env).ok()?, PAINT_ALIGN, &CString::new("CENTER").ok()?)?;
      let set_align = method(
         env,
         paint_class,
         c"setTextAlign",
         signature!((PAINT_ALIGN) -> void),
      )
      .ok()?;
      jni!(
         env,
         CallObjectMethodA,
         paint,
         set_align,
         [jvalue { l: align }].as_ptr()
      );

      let rect_class = RECT.find(env).ok()?;
      let rect_new = method(env, rect_class, c"<init>", signature!(() -> void)).ok()?;
      let bounds = jni!(env, NewObjectA, rect_class, rect_new, ptr::null());
      if bounds.is_null() {
         clear_exception(env);
         return None;
      }
      let get_bounds = method(
         env,
         paint_class,
         c"getTextBounds",
         signature!((STRING, int, int, RECT) -> void),
      )
      .ok()?;
      let width = method(env, rect_class, c"width", signature!(() -> int)).ok()?;
      let height = method(env, rect_class, c"height", signature!(() -> int)).ok()?;
      let center_y = method(env, rect_class, c"exactCenterY", signature!(() -> float)).ok()?;

      let jtext = jstring(env, text)?;
      // `String.length()` counts UTF-16 units, which emoji surrogate pairs
      // take two of.
      let len = i32::try_from(text.encode_utf16().count()).ok()?;

      let mut size = SIZE as f32 * 0.78;
      jni!(env, CallVoidMethodA, paint, set_size, [jvalue { f: size }].as_ptr());
      jni!(
         env,
         CallVoidMethodA,
         paint,
         get_bounds,
         [jvalue { l: jtext }, jvalue { i: 0 }, jvalue { i: len }, jvalue { l: bounds }]
            .as_ptr()
      );
      let max_dim = (jni!(env, CallIntMethodA, bounds, width, ptr::null()))
         .max(jni!(env, CallIntMethodA, bounds, height, ptr::null())) as f32;
      if max_dim > SIZE as f32 * 0.92 {
         size *= SIZE as f32 * 0.92 / max_dim;
         jni!(env, CallVoidMethodA, paint, set_size, [jvalue { f: size }].as_ptr());
         jni!(
            env,
            CallVoidMethodA,
            paint,
            get_bounds,
            [jvalue { l: jtext }, jvalue { i: 0 }, jvalue { i: len }, jvalue { l: bounds }]
               .as_ptr()
         );
      }

      let draw = method(
         env,
         canvas_class,
         c"drawText",
         signature!((STRING, float, float, PAINT) -> void),
      )
      .ok()?;
      let x = SIZE as f32 / 2.0;
      let y = SIZE as f32 / 2.0 - jni!(env, CallFloatMethodA, bounds, center_y, ptr::null());
      jni!(
         env,
         CallVoidMethodA,
         canvas,
         draw,
         [jvalue { l: jtext }, jvalue { f: x }, jvalue { f: y }, jvalue { l: paint }].as_ptr()
      );
      if jni!(env, ExceptionCheck) {
         clear_exception(env);
         return None;
      }

      let baos_class = BAOS.find(env).ok()?;
      let baos_new = method(env, baos_class, c"<init>", signature!(() -> void)).ok()?;
      let baos = jni!(env, NewObjectA, baos_class, baos_new, ptr::null());
      if baos.is_null() {
         clear_exception(env);
         return None;
      }
      let png_format = static_value(
         env,
         COMPRESS_FORMAT.find(env).ok()?,
         COMPRESS_FORMAT,
         &CString::new("PNG").ok()?,
      )?;
      let compress = method(
         env,
         bitmap_class,
         c"compress",
         signature!((COMPRESS_FORMAT, int, OUTPUT_STREAM) -> boolean),
      )
      .ok()?;
      let ok = jni!(
         env,
         CallBooleanMethodA,
         bitmap,
         compress,
         [jvalue { l: png_format }, jvalue { i: 100 }, jvalue { l: baos }].as_ptr()
      );
      let recycle = method(env, bitmap_class, c"recycle", signature!(() -> void)).ok()?;
      jni!(env, CallVoidMethodA, bitmap, recycle, ptr::null());
      if !ok || jni!(env, ExceptionCheck) {
         clear_exception(env);
         return None;
      }
      let to_bytes = method(env, baos_class, c"toByteArray", signature!(() -> [byte])).ok()?;
      let array = jni!(env, CallObjectMethodA, baos, to_bytes, ptr::null());
      if array.is_null() {
         clear_exception(env);
         return None;
      }
      let bytes = read_bytes(env, array.cast(), None);
      (!bytes.is_empty()).then_some(bytes)
   }
}
