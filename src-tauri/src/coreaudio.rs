//! The only module that talks to CoreAudio. Everything here is a thin, safe
//! wrapper over the C API; the decisions live in `split`.

use std::ffi::c_void;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};

pub type DeviceId = u32;
type OsStatus = i32;

#[repr(C)]
struct PropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

type Listener = extern "C" fn(u32, u32, *const PropertyAddress, *mut c_void) -> OsStatus;

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
    ) -> OsStatus;
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> OsStatus;
    fn AudioObjectSetPropertyData(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: u32,
        data: *const c_void,
    ) -> OsStatus;
    fn AudioObjectAddPropertyListener(
        object: u32,
        address: *const PropertyAddress,
        listener: Listener,
        client_data: *mut c_void,
    ) -> OsStatus;
    fn AudioHardwareCreateAggregateDevice(
        description: CFDictionaryRef,
        device: *mut u32,
    ) -> OsStatus;
    fn AudioHardwareDestroyAggregateDevice(device: u32) -> OsStatus;
}

const fn fourcc(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

const SYSTEM_OBJECT: u32 = 1;
const ELEMENT_MAIN: u32 = 0;
const SCOPE_GLOBAL: u32 = fourcc(b"glob");
const SCOPE_INPUT: u32 = fourcc(b"inpt");
const SCOPE_OUTPUT: u32 = fourcc(b"outp");
const PROP_DEVICES: u32 = fourcc(b"dev#");
const PROP_NAME: u32 = fourcc(b"lnam");
const PROP_DEVICE_UID: u32 = fourcc(b"uid ");
const PROP_STEREO_PAIR: u32 = fourcc(b"dch2");
const PROP_TRANSPORT: u32 = fourcc(b"tran");
const PROP_IS_ALIVE: u32 = fourcc(b"livn");
const PROP_STREAMS: u32 = fourcc(b"stm#");
const PROP_SUB_DEVICES: u32 = fourcc(b"grup");
const PROP_DEFAULT_OUTPUT: u32 = fourcc(b"dOut");
const PROP_DEFAULT_INPUT: u32 = fourcc(b"dIn ");

pub const TRANSPORT_BUILT_IN: u32 = fourcc(b"bltn");
pub const TRANSPORT_USB: u32 = fourcc(b"usb ");
pub const TRANSPORT_VIRTUAL: u32 = fourcc(b"virt");
const TRANSPORT_AGGREGATE: u32 = fourcc(b"grup");
const TRANSPORT_UNKNOWN: u32 = 0;

const KEY_NAME: &str = "name";
const KEY_UID: &str = "uid";
const KEY_PRIVATE: &str = "private";
const KEY_STACKED: &str = "stacked";
const KEY_MAIN_SUB_DEVICE: &str = "master";
const KEY_SUB_DEVICES: &str = "subdevices";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Output,
    Input,
}

impl Direction {
    fn scope(self) -> u32 {
        match self {
            Direction::Output => SCOPE_OUTPUT,
            Direction::Input => SCOPE_INPUT,
        }
    }

    fn default_device_property(self) -> u32 {
        match self {
            Direction::Output => PROP_DEFAULT_OUTPUT,
            Direction::Input => PROP_DEFAULT_INPUT,
        }
    }
}

/// What the rest of the app needs to know about one audio device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub id: DeviceId,
    pub uid: String,
    pub name: String,
    /// Empty for anything that is not an aggregate device.
    pub sub_devices: Vec<String>,
    pub output_pair: Option<(u32, u32)>,
    pub input_pair: Option<(u32, u32)>,
    /// How it is connected, one of the TRANSPORT values.
    pub transport: u32,
    pub outputs: bool,
    pub inputs: bool,
    /// Unplugged, but still on the device list. That can last a second.
    pub dead: bool,
}

impl Snapshot {
    /// Whether sound can go this way through it.
    pub fn has(&self, direction: Direction) -> bool {
        match direction {
            Direction::Output => self.outputs,
            Direction::Input => self.inputs,
        }
    }

    pub fn is_built_in(&self) -> bool {
        self.transport == TRANSPORT_BUILT_IN
    }

    /// Real hardware, not something an app made up.
    pub fn is_physical(&self) -> bool {
        ![TRANSPORT_VIRTUAL, TRANSPORT_AGGREGATE, TRANSPORT_UNKNOWN].contains(&self.transport)
    }
}

fn address(selector: u32, scope: u32) -> PropertyAddress {
    PropertyAddress {
        selector,
        scope,
        element: ELEMENT_MAIN,
    }
}

fn device_ids() -> Vec<DeviceId> {
    let addr = address(PROP_DEVICES, SCOPE_GLOBAL);
    let mut size = 0u32;
    // SAFETY: the address and size pointers are valid for the duration of the call.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(SYSTEM_OBJECT, &addr, 0, std::ptr::null(), &mut size)
    };
    if status != 0 || size == 0 {
        return Vec::new();
    }
    let mut ids = vec![0u32; size as usize / size_of::<DeviceId>()];
    // SAFETY: `ids` holds exactly `size` bytes, which is what CoreAudio was told.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            ids.as_mut_ptr().cast(),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    ids.truncate(size as usize / size_of::<DeviceId>());
    ids
}

fn string_property(id: DeviceId, selector: u32) -> Option<String> {
    let addr = address(selector, SCOPE_GLOBAL);
    let mut value: CFStringRef = std::ptr::null();
    let mut size = size_of::<CFStringRef>() as u32;
    // SAFETY: CoreAudio writes one retained CFStringRef into `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut value).cast(),
        )
    };
    if status != 0 || value.is_null() {
        return None;
    }
    // SAFETY: the caller owns the returned string, so the create rule applies.
    Some(unsafe { CFString::wrap_under_create_rule(value) }.to_string())
}

fn sub_devices(id: DeviceId) -> Vec<String> {
    let addr = address(PROP_SUB_DEVICES, SCOPE_GLOBAL);
    let mut value: CFArrayRef = std::ptr::null();
    let mut size = size_of::<CFArrayRef>() as u32;
    // SAFETY: CoreAudio writes one retained CFArrayRef of CFStrings into `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut value).cast(),
        )
    };
    if status != 0 || value.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller owns the returned array, and its items are CFStrings.
    let array = unsafe { CFArray::<CFString>::wrap_under_create_rule(value) };
    array.iter().map(|uid| uid.to_string()).collect()
}

fn stereo_pair(id: DeviceId, direction: Direction) -> Option<(u32, u32)> {
    let addr = address(PROP_STEREO_PAIR, direction.scope());
    let mut pair = [0u32; 2];
    let mut size = size_of::<[u32; 2]>() as u32;
    // SAFETY: `pair` is exactly the two UInt32 values this property returns.
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            pair.as_mut_ptr().cast(),
        )
    };
    (status == 0).then_some((pair[0], pair[1]))
}

fn u32_property(id: DeviceId, selector: u32) -> Option<u32> {
    let addr = address(selector, SCOPE_GLOBAL);
    let mut value: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: only used for properties that return a single UInt32, which is `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut value).cast(),
        )
    };
    (status == 0).then_some(value)
}

fn transport(id: DeviceId) -> u32 {
    u32_property(id, PROP_TRANSPORT).unwrap_or(TRANSPORT_UNKNOWN)
}

fn is_alive(id: DeviceId) -> bool {
    u32_property(id, PROP_IS_ALIVE).is_some_and(|alive| alive != 0)
}

fn has_streams(id: DeviceId, direction: Direction) -> bool {
    let addr = address(PROP_STREAMS, direction.scope());
    let mut size = 0u32;
    // SAFETY: the address and size pointers are valid for the duration of the call.
    let status =
        unsafe { AudioObjectGetPropertyDataSize(id, &addr, 0, std::ptr::null(), &mut size) };
    status == 0 && size > 0
}

pub fn snapshots() -> Vec<Snapshot> {
    device_ids()
        .into_iter()
        .filter_map(|id| {
            Some(Snapshot {
                id,
                uid: string_property(id, PROP_DEVICE_UID)?,
                name: string_property(id, PROP_NAME)?,
                sub_devices: sub_devices(id),
                output_pair: stereo_pair(id, Direction::Output),
                input_pair: stereo_pair(id, Direction::Input),
                transport: transport(id),
                outputs: has_streams(id, Direction::Output),
                inputs: has_streams(id, Direction::Input),
                dead: !is_alive(id),
            })
        })
        .collect()
}

/// Creates a public aggregate device that wraps one physical device.
pub fn create_aggregate(name: &str, uid: &str, wrapped_uid: &str) -> Result<DeviceId, OsStatus> {
    let sub_device = CFDictionary::from_CFType_pairs(&[(
        CFString::new(KEY_UID).as_CFType(),
        CFString::new(wrapped_uid).as_CFType(),
    )]);
    let sub_devices: CFArray<CFType> = CFArray::from_CFTypes(&[sub_device.as_CFType()]);
    let description = CFDictionary::from_CFType_pairs(&[
        (
            CFString::new(KEY_NAME).as_CFType(),
            CFString::new(name).as_CFType(),
        ),
        (
            CFString::new(KEY_UID).as_CFType(),
            CFString::new(uid).as_CFType(),
        ),
        (
            CFString::new(KEY_PRIVATE).as_CFType(),
            CFBoolean::false_value().as_CFType(),
        ),
        (
            CFString::new(KEY_STACKED).as_CFType(),
            CFBoolean::false_value().as_CFType(),
        ),
        (
            CFString::new(KEY_MAIN_SUB_DEVICE).as_CFType(),
            CFString::new(wrapped_uid).as_CFType(),
        ),
        (
            CFString::new(KEY_SUB_DEVICES).as_CFType(),
            sub_devices.as_CFType(),
        ),
    ]);

    let mut id: DeviceId = 0;
    // SAFETY: `description` outlives the call and `id` is a valid out pointer.
    let status =
        unsafe { AudioHardwareCreateAggregateDevice(description.as_concrete_TypeRef(), &mut id) };
    if status != 0 {
        return Err(status);
    }
    Ok(id)
}

pub fn destroy_aggregate(id: DeviceId) -> Result<(), OsStatus> {
    // SAFETY: a plain call by value; CoreAudio rejects unknown ids with an error.
    match unsafe { AudioHardwareDestroyAggregateDevice(id) } {
        0 => Ok(()),
        status => Err(status),
    }
}

pub fn set_stereo_pair(
    id: DeviceId,
    direction: Direction,
    pair: (u32, u32),
) -> Result<(), OsStatus> {
    let addr = address(PROP_STEREO_PAIR, direction.scope());
    let value = [pair.0, pair.1];
    // SAFETY: `value` is exactly the two UInt32 values this property expects.
    let status = unsafe {
        AudioObjectSetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            size_of::<[u32; 2]>() as u32,
            value.as_ptr().cast(),
        )
    };
    match status {
        0 => Ok(()),
        status => Err(status),
    }
}

/// The device the Mac uses when an app does not choose one itself.
pub fn default_device(direction: Direction) -> Option<DeviceId> {
    let addr = address(direction.default_device_property(), SCOPE_GLOBAL);
    let mut id: DeviceId = 0;
    let mut size = size_of::<DeviceId>() as u32;
    // SAFETY: `id` is the single AudioObjectID this property returns.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut id).cast(),
        )
    };
    (status == 0 && id != 0).then_some(id)
}

pub fn set_default_device(direction: Direction, id: DeviceId) -> Result<(), OsStatus> {
    let addr = address(direction.default_device_property(), SCOPE_GLOBAL);
    // SAFETY: `id` is the single AudioObjectID this property expects.
    let status = unsafe {
        AudioObjectSetPropertyData(
            SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            size_of::<DeviceId>() as u32,
            (&raw const id).cast(),
        )
    };
    match status {
        0 => Ok(()),
        status => Err(status),
    }
}

static DEVICE_LIST_CHANGED: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

extern "C" fn on_device_list_changed(
    _object: u32,
    _count: u32,
    _addresses: *const PropertyAddress,
    _client_data: *mut c_void,
) -> OsStatus {
    if let Some(sender) = DEVICE_LIST_CHANGED.get() {
        if let Ok(sender) = sender.lock() {
            // The receiver only goes away when the app is quitting.
            let _ = sender.send(());
        }
    }
    0
}

/// Sends on `sender` whenever a device is added or removed or a default changes. CoreAudio calls
/// back on its own thread, so nothing polls and an idle app does no work.
pub fn watch_device_list(sender: Sender<()>) -> Result<(), OsStatus> {
    if DEVICE_LIST_CHANGED.set(Mutex::new(sender)).is_err() {
        return Ok(());
    }
    for property in [PROP_DEVICES, PROP_DEFAULT_OUTPUT, PROP_DEFAULT_INPUT] {
        let addr = address(property, SCOPE_GLOBAL);
        // SAFETY: the callback is a static function and uses no client data.
        let status = unsafe {
            AudioObjectAddPropertyListener(
                SYSTEM_OBJECT,
                &addr,
                on_device_list_changed,
                std::ptr::null_mut(),
            )
        };
        if status != 0 {
            return Err(status);
        }
    }
    Ok(())
}
