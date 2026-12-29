use monokeys_core::domain::snapshot::AppName;
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
};
use std::{
    ffi::{CStr, c_char},
    rc::Rc,
};

const REGULAR_APP: isize = 0;
const OWN_ID: &str = "com.joaooliveira.monokeys";

#[derive(Clone)]
pub struct Apps {
    pub front: Rc<dyn Fn() -> Option<AppName>>,
    pub running: Rc<dyn Fn() -> Vec<AppName>>,
}

impl Default for Apps {
    fn default() -> Self {
        Self {
            front: Rc::new(front),
            running: Rc::new(running),
        }
    }
}

fn workspace() -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"NSWorkspace")?;
    unsafe { msg_send![class, sharedWorkspace] }
}

fn text(value: Option<Retained<AnyObject>>) -> Option<String> {
    let value = value?;
    unsafe {
        let bytes: *const c_char = msg_send![&*value, UTF8String];
        (!bytes.is_null()).then(|| CStr::from_ptr(bytes).to_string_lossy().into_owned())
    }
}

fn describe(app: &AnyObject) -> Option<AppName> {
    let (id, name) = unsafe {
        (
            text(msg_send![app, bundleIdentifier])?,
            text(msg_send![app, localizedName]),
        )
    };
    let name = name.unwrap_or_else(|| id.clone());
    Some(AppName { id, name })
}

fn front() -> Option<AppName> {
    let app: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*workspace()?, frontmostApplication] };
    describe(&*app?)
}

fn running() -> Vec<AppName> {
    let Some(workspace) = workspace() else {
        return Vec::new();
    };
    let mut found: Vec<AppName> = unsafe {
        let list: Retained<AnyObject> = msg_send![&*workspace, runningApplications];
        let count: usize = msg_send![&*list, count];
        (0..count)
            .filter_map(|index| {
                let app: Retained<AnyObject> = msg_send![&*list, objectAtIndex: index];
                let policy: isize = msg_send![&*app, activationPolicy];
                (policy == REGULAR_APP).then(|| describe(&app)).flatten()
            })
            .filter(|app| app.id != OWN_ID)
            .collect()
    };
    found.sort_by_key(|app| app.name.to_lowercase());
    found.dedup_by(|one, other| one.id == other.id);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_tells_the_open_apps() {
        let open = running();
        assert!(open.iter().any(|app| app.id == "com.apple.finder"));
        assert!(
            open.iter()
                .all(|app| !app.name.is_empty() && app.id != OWN_ID)
        );
        assert!(front().is_none_or(|app| !app.id.is_empty()));
    }
}
