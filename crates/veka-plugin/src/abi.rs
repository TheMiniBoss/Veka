//! The C interface between Veka and a plugin: what `veka_plugin.h` declares (generated from this file
//! by `cargo xtask header`).
//!
//! Veka gives the plugin a table of functions ([`VekaPluginApi`]); the plugin's only exported symbol,
//! `veka_plugin_entry`, fills a [`VekaPlugin`] and registers what the plugin offers. The table only grows
//! between two minor versions of the interface (new functions at the end), so a plugin built for
//! interface 1.0 works with a Veka that has 1.3, and not the other way round.

use std::ffi::{c_char, c_void};

/// The major version of the plugin interface: a plugin built for another major is refused.
pub const VEKA_PLUGIN_ABI_MAJOR: u32 = 1;
/// The minor version: a plugin built for a minor up to this one is accepted.
pub const VEKA_PLUGIN_ABI_MINOR: u32 = 5;
/// The version of the interface, `(major << 16) | minor`: given to `veka_plugin_entry`, and written by
/// the plugin in [`VekaPlugin::abi`].
pub const VEKA_PLUGIN_ABI: u32 = (VEKA_PLUGIN_ABI_MAJOR << 16) | VEKA_PLUGIN_ABI_MINOR;

/// A message for the person running Veka.
pub const VEKA_PLUGIN_LOG_INFO: u32 = 0;
/// Something went wrong but the plugin goes on.
pub const VEKA_PLUGIN_LOG_WARNING: u32 = 1;
/// The plugin cannot work. During `veka_plugin_entry`, it is shown with the reason the plugin was refused.
pub const VEKA_PLUGIN_LOG_ERROR: u32 = 2;

/// The kind of a `.vk` value (`kind`). A newer Veka may add kinds: treat an unknown one as `OTHER`.
pub type VekaPluginKind = u32;
/// No value (`()`): what a function without a result gives.
pub const VEKA_PLUGIN_KIND_NOTHING: VekaPluginKind = 0;
pub const VEKA_PLUGIN_KIND_BOOL: VekaPluginKind = 1;
/// A whole number (64 bits).
pub const VEKA_PLUGIN_KIND_INT: VekaPluginKind = 2;
/// A number with a fraction (`double`).
pub const VEKA_PLUGIN_KIND_NUMBER: VekaPluginKind = 3;
/// A text (UTF-8).
pub const VEKA_PLUGIN_KIND_STRING: VekaPluginKind = 4;
/// `[a, b, c]`: `len` and `item`.
pub const VEKA_PLUGIN_KIND_LIST: VekaPluginKind = 5;
/// `{ name: value, … }`: `len`, `key` and `item`.
pub const VEKA_PLUGIN_KIND_RECORD: VekaPluginKind = 6;
/// Anything else (a color, a view, an image…): it can be given back as it is with `set_result`.
pub const VEKA_PLUGIN_KIND_OTHER: VekaPluginKind = 7;
/// A `$state` of the view (interface 1.1): `get_…`, `len`, `item` and `key` read its current value, and
/// `binding_retain` keeps it to change it later.
pub const VEKA_PLUGIN_KIND_BINDING: VekaPluginKind = 8;

/// Veka's side of one loaded plugin: given back to the functions of the table.
pub struct VekaPluginHost {
    _private: [u8; 0],
}

/// One call of a `.vk` function of the plugin: its arguments, and where its result goes. Every value
/// read or made through it lives until the function returns.
pub struct VekaPluginCall {
    _private: [u8; 0],
}

/// A `.vk` value, owned by its [`VekaPluginCall`].
pub struct VekaPluginValue {
    _private: [u8; 0],
}

/// A `$state` kept by the plugin (`binding_retain`), until `binding_release`.
pub struct VekaPluginBinding {
    _private: [u8; 0],
}

/// A `.vk` function of the plugin: reads its arguments from `call` and gives its result with
/// `set_result` (nothing: the function gives no value) or `set_error`. Called on the UI thread.
pub type VekaPluginFn = Option<unsafe extern "C" fn(user: *mut c_void, call: *mut VekaPluginCall)>;

/// What Veka offers the plugin. `abi` and `size` say which functions it has: a function is there when
/// `size` covers its field.
#[repr(C)]
pub struct VekaPluginApi {
    /// [`VEKA_PLUGIN_ABI`] of this Veka.
    pub abi: u32,
    /// `sizeof(VekaPluginApi)` for this Veka.
    pub size: u32,

    /// A message for the person running Veka (`VEKA_PLUGIN_LOG_INFO`, `_WARNING` or `_ERROR`), in UTF-8.
    pub log: unsafe extern "C" fn(host: *mut VekaPluginHost, level: u32, message: *const c_char),
    /// Registers the `.vk` function `name` (letters, digits and `_`, not starting with a digit): the `.vk`
    /// calls it as `prefix.name(…)`, the prefix being the plugin's (`prefix` of `plugin.vk`, or the
    /// second part of its id). Only during `veka_plugin_entry`. `false`: the name is invalid or taken.
    pub register_function: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        name: *const c_char,
        function: VekaPluginFn,
        user: *mut c_void,
    ) -> bool,
    /// Asks Veka to evaluate the views again (what the plugin's functions return changed). From any
    /// thread, at any time; several requests are merged.
    pub request_refresh: unsafe extern "C" fn(host: *mut VekaPluginHost),

    /// The number of arguments of the call.
    pub arg_count: unsafe extern "C" fn(call: *mut VekaPluginCall) -> usize,
    /// The argument `index` (null past the end).
    pub arg: unsafe extern "C" fn(call: *mut VekaPluginCall, index: usize) -> *const VekaPluginValue,

    /// The kind of a value (`VEKA_PLUGIN_KIND_…`).
    pub kind:
        unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue) -> VekaPluginKind,
    /// A boolean (`false` for another kind).
    pub get_bool: unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue) -> bool,
    /// A whole number (a number is rounded toward zero; 0 for another kind).
    pub get_int: unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue) -> i64,
    /// A number (a whole number is converted; 0 for another kind).
    pub get_number: unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue) -> f64,
    /// A text, in UTF-8 and ending with a 0 (null for another kind). `len` (may be null) receives its
    /// length in bytes, without the 0. Valid until the function returns.
    pub get_string: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        value: *const VekaPluginValue,
        len: *mut usize,
    ) -> *const c_char,
    /// The number of items of a list, or of fields of a record (0 for another kind).
    pub len: unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue) -> usize,
    /// The item `index` of a list, or the value of the field `index` of a record (null past the end).
    pub item: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        value: *const VekaPluginValue,
        index: usize,
    ) -> *const VekaPluginValue,
    /// The name of the field `index` of a record, like `get_string` (null past the end).
    pub key: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        value: *const VekaPluginValue,
        index: usize,
        len: *mut usize,
    ) -> *const c_char,

    /// New values, owned by the call.
    pub new_nothing: unsafe extern "C" fn(call: *mut VekaPluginCall) -> *mut VekaPluginValue,
    pub new_bool: unsafe extern "C" fn(call: *mut VekaPluginCall, value: bool) -> *mut VekaPluginValue,
    pub new_int: unsafe extern "C" fn(call: *mut VekaPluginCall, value: i64) -> *mut VekaPluginValue,
    pub new_number: unsafe extern "C" fn(call: *mut VekaPluginCall, value: f64) -> *mut VekaPluginValue,
    /// A text of `len` bytes of UTF-8 (invalid bytes become `�`); `text` need not end with a 0.
    pub new_string: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        text: *const c_char,
        len: usize,
    ) -> *mut VekaPluginValue,
    /// An empty list, filled with `list_push`.
    pub new_list: unsafe extern "C" fn(call: *mut VekaPluginCall) -> *mut VekaPluginValue,
    /// An empty record, filled with `record_set`.
    pub new_record: unsafe extern "C" fn(call: *mut VekaPluginCall) -> *mut VekaPluginValue,
    /// Adds a copy of `item` at the end of `list`. `false`: `list` is not a list.
    pub list_push: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        list: *mut VekaPluginValue,
        item: *const VekaPluginValue,
    ) -> bool,
    /// Sets the field `key` (UTF-8, ending with a 0) of `record` to a copy of `item`, replacing a field
    /// of that name. `false`: `record` is not a record.
    pub record_set: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        record: *mut VekaPluginValue,
        key: *const c_char,
        item: *const VekaPluginValue,
    ) -> bool,

    /// The result of the function (a copy of `value`: an argument, or a new value).
    pub set_result: unsafe extern "C" fn(call: *mut VekaPluginCall, value: *const VekaPluginValue),
    /// The function failed: the `.vk` shows `message` (UTF-8) where it was called.
    pub set_error: unsafe extern "C" fn(call: *mut VekaPluginCall, message: *const c_char),

    // --- Interface 1.1: views ---------------------------------------------------------------------------
    /// The table of every function of `veka.h`, to build views: a `const VekaApi *` (`veka_api.h`). The
    /// plugin calls `veka->vstack(…)` where an app calls `veka_vstack(…)`, and links to nothing. Null when
    /// this Veka cannot build plugin views.
    pub veka: unsafe extern "C" fn(host: *mut VekaPluginHost) -> *const c_void,
    /// Registers the view `name` (a capital letter, then letters, digits and `_`): the `.vk` writes it
    /// `prefix.Name(label: value, …) { children }`. `build` reads its arguments from the call (`arg_label`
    /// gives their labels), takes its children (`take_child`) and gives its element with `set_view`, or
    /// fails with `set_error`. It is called each time the view is evaluated, inside its own component: the
    /// `veka->state_new_…` it makes belong to that view. Only during `veka_plugin_entry`. `false`: the name
    /// is invalid or taken.
    pub register_view: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        name: *const c_char,
        build: VekaPluginFn,
        user: *mut c_void,
    ) -> bool,
    /// The label of the argument `index` (`layout` in `layout: $x`), like `get_string`; null when it has
    /// none or past the end.
    pub arg_label:
        unsafe extern "C" fn(call: *mut VekaPluginCall, index: usize, len: *mut usize) -> *const c_char,
    /// The number of child views given in the block `{ … }` of a view.
    pub child_count: unsafe extern "C" fn(call: *mut VekaPluginCall) -> usize,
    /// The child `index`, a `VekaElement *` now owned by the plugin (give it to a `veka->…` function, or
    /// free it with `veka->element_free`). Null past the end or when already taken.
    pub take_child: unsafe extern "C" fn(call: *mut VekaPluginCall, index: usize) -> *mut c_void,
    /// The element of the view (a `VekaElement *`, consumed).
    pub set_view: unsafe extern "C" fn(call: *mut VekaPluginCall, element: *mut c_void),
    /// The current value of the `$state` `value` (a new value of the call), null for another kind.
    pub binding_get: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        value: *const VekaPluginValue,
    ) -> *const VekaPluginValue,
    /// Keeps the `$state` `value` (of kind `VEKA_PLUGIN_KIND_BINDING`) after the call: null for another
    /// kind. Free it with `binding_release`.
    pub binding_retain: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        value: *const VekaPluginValue,
    ) -> *mut VekaPluginBinding,
    pub binding_release: unsafe extern "C" fn(binding: *mut VekaPluginBinding),
    /// Reads and changes a kept `$state`, on the UI thread (in an action): `f` is called at once with a
    /// call whose only argument is the current value; the result it sets (`set_result`) becomes the new
    /// value, and the view is evaluated again. Without a result, the state is unchanged.
    pub binding_update:
        unsafe extern "C" fn(binding: *mut VekaPluginBinding, f: VekaPluginFn, user: *mut c_void),

    // --- Interface 1.2: children that are views of plugins ---------------------------------------------
    /// When the child `index` of a view is itself a view of a plugin (`dock.Panel(id: "scene") { … }` in
    /// `dock.Space { … }`), a call that holds its arguments, read like those of the view (`arg_count`,
    /// `arg`, `arg_label`, `view_name`), whether the child was taken or not. Valid until the view's call
    /// ends. Null for another child, or past the end.
    pub child_call: unsafe extern "C" fn(call: *mut VekaPluginCall, index: usize) -> *mut VekaPluginCall,
    /// The full name of the view of a call (`"dock.Panel"`), like `get_string`; null for a function.
    pub view_name: unsafe extern "C" fn(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char,

    // --- Interface 1.3: nested declarations, and where the view is written --------------------------------
    // Since 1.3, a call given by `child_call` also has its own children: `child_count` and `child_call` work
    // on it at every depth (`Scene { Entity { Model { Material } } }`), without building anything. A
    // `child_count` of 0 there means the child has no block (a leaf).
    /// The folder of the `.vk` file that wrote the view (also in a call given by `child_call`), like `get_string`, to
    /// resolve its relative resources; null when unknown (a `.vk` embedded in the executable, a C call).
    pub source_dir: unsafe extern "C" fn(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char,
    /// The root of the project (the folder of its `.veka`) of that file, like `source_dir`; null outside a
    /// project.
    pub project_dir: unsafe extern "C" fn(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char,

    // --- Interface 1.4: GPU views ------------------------------------------------------------------------
    /// A view the plugin draws with the GPU (a `VekaElement *`, owned by the plugin like a child), called
    /// while building a view. It takes the space the layout gives it. `key` names the drawing inside the
    /// view: the first `desc` given for a key is kept as long as the view shows that key (its textures, its
    /// `user`); a `desc` given again for the same key is released at once (`desc->release(desc->user)`),
    /// and a key the view stops giving is released after the GPU is done with it. Null when the call is
    /// not a view's or `desc` is invalid (its `release` is then called).
    pub gpu_view: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        key: *const c_char,
        desc: *const VekaGpuViewDesc,
    ) -> *mut c_void,
    /// Asks for a frame of the GPU view `view` ([`VekaGpuFrame::view`]), from any thread.
    pub gpu_redraw: unsafe extern "C" fn(view: u64),

    // --- Interface 1.5: Veka Editor --------------------------------------------------------------------
    // The panels of a plugin in Veka Editor are views it registers only there (`is_editor`), named in the
    // `editor: { panels: [...] }` of its `plugin.vk`. They read the document open in the editor (its
    // declarations, their arguments, the selection) and change it through edits that the editor writes into
    // the code, one undo step per group. On the UI thread. A text these functions give stays valid until
    // the next call of one of them.
    /// Veka Editor loaded the plugin: `true` there (register the panels' views), `false` in an app.
    pub is_editor: unsafe extern "C" fn(host: *mut VekaPluginHost) -> bool,
    /// The text of the `.vk` file open in the editor, like `get_string`; null when there is none.
    pub document_text: unsafe extern "C" fn(host: *mut VekaPluginHost, len: *mut usize) -> *const c_char,
    /// The path of that file, like `document_text`.
    pub document_path: unsafe extern "C" fn(host: *mut VekaPluginHost, len: *mut usize) -> *const c_char,
    /// The number of views declared in the document (`document_declaration`), 0 without one.
    pub document_count: unsafe extern "C" fn(host: *mut VekaPluginHost) -> usize,
    /// The declaration `index` of the document, in the order of the text (a parent before its children).
    /// `false` past the end.
    pub document_declaration:
        unsafe extern "C" fn(host: *mut VekaPluginHost, index: usize, out: *mut VekaDeclaration) -> bool,
    /// The argument `label` of the declaration `id`, as it is written (`"[0, 1, 2]"`), like
    /// `document_text`; null when it has none.
    pub document_argument: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        id: *const c_char,
        label: *const c_char,
        len: *mut usize,
    ) -> *const c_char,
    /// The id of the selected declaration (where the cursor of the code is), like `document_text`; null
    /// when none.
    pub selection_get: unsafe extern "C" fn(host: *mut VekaPluginHost, len: *mut usize) -> *const c_char,
    /// Selects the declaration `id` in the code (and outlines it in the preview). `false`: no such
    /// declaration.
    pub selection_set: unsafe extern "C" fn(host: *mut VekaPluginHost, id: *const c_char) -> bool,
    /// Opens a group of edits named `label` (`"Move Model"`): the edits until `edit_end` are one undo step,
    /// even when they come over several frames (a drag). Groups nest.
    pub edit_begin: unsafe extern "C" fn(host: *mut VekaPluginHost, label: *const c_char),
    /// Sets the argument `label` of the declaration `id` to `value` (`.vk` code, `"[1, 2, 3]"`), adding it
    /// when it has none. The code and the preview change at once. `false`: no such declaration, or the code
    /// would no longer read.
    pub edit_set_argument: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        id: *const c_char,
        label: *const c_char,
        value: *const c_char,
    ) -> bool,
    /// Writes `code` (one view, `.vk`) as the child `index` of the declaration `id` (at the end past its
    /// children). `false` like `edit_set_argument`.
    pub edit_insert_child: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        id: *const c_char,
        index: usize,
        code: *const c_char,
    ) -> bool,
    /// Removes the declaration `id`. `false` like `edit_set_argument`.
    pub edit_remove: unsafe extern "C" fn(host: *mut VekaPluginHost, id: *const c_char) -> bool,
    /// Closes the group of `edit_begin`.
    pub edit_end: unsafe extern "C" fn(host: *mut VekaPluginHost),
    /// The absolute path of a resource of the view's project (`"Ressources/Models/x.glb"`): relative to the
    /// root of the project, else to the folder of the `.vk` file, like `source_dir`. An absolute path stays
    /// as it is. Null when the call has neither.
    pub resolve_asset: unsafe extern "C" fn(
        call: *mut VekaPluginCall,
        path: *const c_char,
        len: *mut usize,
    ) -> *const c_char,
    /// Calls `f(user)` once, when the editor closes its project (or opens another): free what the panels
    /// keep for it. Nothing happens outside the editor.
    pub on_project_close: unsafe extern "C" fn(
        host: *mut VekaPluginHost,
        f: Option<unsafe extern "C" fn(user: *mut c_void)>,
        user: *mut c_void,
    ),
}

/// A view declared in the document of the editor (`document_declaration`). Its texts stay valid until the
/// next call of a document function.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaDeclaration {
    /// Its place in the tree, `"0.2.1"` (UTF-8, ending with a 0): what the other functions take. It holds
    /// until the code changes above it.
    pub id: *const c_char,
    /// Its name as written: `"lyoka.Model"`, `"Text"`.
    pub name: *const c_char,
    /// Its bytes in the text, from its name to the end of its modifiers.
    pub start: usize,
    pub end: usize,
    /// Where it starts, from 1.
    pub line: u32,
    pub column: u32,
    /// The index of its parent, -1 for none.
    pub parent: isize,
}

/// The native API of a GPU view's device ([`VekaGpuFrame::backend`]).
pub const VEKA_GPU_OTHER: u32 = 0;
/// `ID3D12Device*`, `ID3D12CommandQueue*`, `ID3D12Resource*` (Windows).
pub const VEKA_GPU_D3D12: u32 = 1;
/// `id<MTLDevice>`, `id<MTLCommandQueue>`, `id<MTLTexture>` (macOS).
pub const VEKA_GPU_METAL: u32 = 2;

/// The texture of a GPU view: 8 bits per channel, blue first, values sRGB-encoded, alpha premultiplied.
pub const VEKA_GPU_BGRA8_UNORM: u32 = 1;

/// `render` wrote a new frame into the texture (without it, the previous frame stays).
pub const VEKA_GPU_DREW: u32 = 1;
/// `render` wants another frame at the next vsync (an animation).
pub const VEKA_GPU_AGAIN: u32 = 2;

/// One frame of a GPU view to draw, valid for the time of `render`.
///
/// The plugin records its work into `texture` and submits it on `queue` before `render` returns; Veka
/// submits its composition after, on the same queue, so it sees the frame: no fence, no CPU wait, no
/// copy. D3D12: the texture has `ALLOW_SIMULTANEOUS_ACCESS` (barriers start from `COMMON`, any state may
/// be left). Metal: commit the command buffer on `queue`. Veka owns the texture: two alternate, a new pair
/// comes with a new size.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGpuFrame {
    /// `sizeof(VekaGpuFrame)`.
    pub size: u32,
    /// `VEKA_GPU_D3D12`, `VEKA_GPU_METAL`, or `VEKA_GPU_OTHER` (no native objects: draw nothing).
    pub backend: u32,
    /// The device and queue of the window (borrowed).
    pub device: *mut c_void,
    pub queue: *mut c_void,
    /// The texture to draw into (borrowed).
    pub texture: *mut c_void,
    /// `VEKA_GPU_BGRA8_UNORM`.
    pub format: u32,
    /// Physical pixels: the view's size at the window's scale, rounded up.
    pub width: u32,
    pub height: u32,
    /// The display scale of the window.
    pub scale: f32,
    /// Increases by 1 for each call.
    pub frame: u64,
    /// Seconds, the window's frame clock.
    pub time: f64,
    /// Identifies this GPU view for `gpu_redraw`.
    pub view: u64,
    /// D3D12: the adapter's LUID; Metal: the device's `registryID`.
    pub adapter_id: u64,
}

/// What draws a GPU view (`gpu_view`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGpuViewDesc {
    /// `sizeof(VekaGpuViewDesc)`.
    pub size: u32,
    /// Draws a frame (on the UI thread): returns `VEKA_GPU_DREW` and/or `VEKA_GPU_AGAIN`.
    pub render: Option<unsafe extern "C" fn(user: *mut c_void, frame: *const VekaGpuFrame) -> u32>,
    /// The drawing is gone and the GPU is done with it: free its objects and `user` (on the UI thread).
    pub release: Option<unsafe extern "C" fn(user: *mut c_void)>,
    pub user: *mut c_void,
}

/// What the plugin gives Veka, filled by `veka_plugin_entry`.
#[repr(C)]
pub struct VekaPlugin {
    /// Set by Veka: give it to the functions of the table that take a `host`.
    pub host: *mut VekaPluginHost,
    /// Set by the plugin: the [`VEKA_PLUGIN_ABI`] it was built with.
    pub abi: u32,
    /// Set by the plugin: given back to `shutdown`.
    pub user: *mut c_void,
    /// Set by the plugin (may stay null): called once when Veka closes, on the UI thread.
    pub shutdown: Option<unsafe extern "C" fn(user: *mut c_void)>,
}

/// The type of `veka_plugin_entry`: returns 0 when the plugin is ready, another value to be refused
/// (say why with `log` and `VEKA_PLUGIN_LOG_ERROR`).
pub type VekaPluginEntry =
    unsafe extern "C" fn(api: *const VekaPluginApi, api_abi: u32, out: *mut VekaPlugin) -> i32;

/// The name of the entry symbol.
pub const ENTRY_SYMBOL: &str = "veka_plugin_entry";

/// Whether a plugin built for `plugin` (a [`VEKA_PLUGIN_ABI`] value) works with Veka's `host`: same
/// major, and a minor up to the host's.
pub const fn abi_accepts(host: u32, plugin: u32) -> bool {
    host >> 16 == plugin >> 16 && plugin & 0xffff <= host & 0xffff
}

/// `1.0` for `(1 << 16) | 0`.
pub fn abi_name(abi: u32) -> String {
    format!("{}.{}", abi >> 16, abi & 0xffff)
}
