use gpui::{App, NativeView, Window};
use objc2::{
    msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject},
};
use std::ptr::NonNull;

const MATERIAL_SIDEBAR: isize = 7;
const STATE_FOLLOWS_WINDOW: isize = 0;

pub fn backdrop(window: &mut Window, cx: &mut App) -> Option<NativeView> {
    let glass = AnyClass::get(c"NSGlassEffectView");
    let class = glass.or_else(|| AnyClass::get(c"NSVisualEffectView"))?;
    unsafe {
        let view: Allocated<AnyObject> = msg_send![class, alloc];
        let view: Retained<AnyObject> = msg_send![view, init];
        if glass.is_none() {
            let _: () = msg_send![&*view, setMaterial: MATERIAL_SIDEBAR];
            let _: () = msg_send![&*view, setState: STATE_FOLLOWS_WINDOW];
        }
        NativeView::new(NonNull::from(&*view).cast(), window, cx).ok()
    }
}
