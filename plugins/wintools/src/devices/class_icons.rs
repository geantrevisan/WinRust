//! Windows' own small icons of the device classes.
use std::cell::RefCell;
use windows_sys::{
    Win32::{Devices::DeviceAndDriverInstallation::*, UI::Controls::HIMAGELIST},
    core::GUID,
};

thread_local!(static LIST: RefCell<Option<SP_CLASSIMAGELIST_DATA>> = const { RefCell::new(None) }); // for as long as the program runs

/// All of them; 0 when Windows gives none.
pub(super) fn all() -> HIMAGELIST {
    LIST.with_borrow_mut(|l| {
        if l.is_none() {
            let mut d: SP_CLASSIMAGELIST_DATA = unsafe { std::mem::zeroed() };
            d.cbSize = size_of::<SP_CLASSIMAGELIST_DATA>() as u32;
            *l = (unsafe { SetupDiGetClassImageList(&mut d) } != 0).then_some(d);
        }
        l.as_ref().map_or(0, |d| d.ImageList)
    })
}

/// The number of the class's icon in `all`.
pub(super) fn of(class: &GUID) -> i32 {
    // a device without a class has a GUID of zeros: the icon of unknown devices
    let class = if class.data1 == 0 { &GUID_DEVCLASS_UNKNOWN } else { class };
    let mut i = 0;
    LIST.with_borrow(|l| l.as_ref().is_some_and(|d| unsafe { SetupDiGetClassImageIndex(d, class, &mut i) } != 0));
    i
}
