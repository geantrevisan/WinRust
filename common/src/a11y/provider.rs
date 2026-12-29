//! The UI Automation objects behind `a11y`: one for the window, one per item. They hold only the window and the item's id and
//! read everything else when asked. `UseComThreading` and no agility: Windows brings every call to the window's own thread.
#![allow(non_upper_case_globals)] // Windows' own names, in patterns

use super::{Act, Item, Role, Source, State, items, pack, post};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::{BOOL, BSTR, Error, IUnknown, Interface, PCWSTR, Result, implement};
use windows_sys::Win32::Foundation::{HWND as RawHwnd, LRESULT, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

/// "No such thing" is no failure for UI Automation: S_OK with nothing in the answer.
fn nothing<T>() -> Result<T> { Err(Error::empty()) }

fn window(hwnd: isize) -> HWND { HWND(hwnd as *mut _) }

fn client(hwnd: isize) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd as RawHwnd, &mut r) };
    (r.right, r.bottom)
}

pub(super) unsafe fn answer(hwnd: RawHwnd, wp: usize, lp: isize, source: &Source) -> Option<LRESULT> {
    if lp as i32 != UiaRootObjectId { return None; }
    // a window whose thread never used COM: the calls come through its message loop, which needs an apartment
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() { return None; }
    super::meet(hwnd as isize, source);
    let root: IRawElementProviderSimple = Root { hwnd: hwnd as isize }.into();
    Some(unsafe { UiaReturnRawElementProvider(window(hwnd as isize), WPARAM(wp), LPARAM(lp), &root) }.0)
}

pub(super) fn gone(hwnd: RawHwnd) {
    unsafe { UiaReturnRawElementProvider(window(hwnd as isize), WPARAM(0), LPARAM(0), None) };
}

pub(super) fn raise_focus(hwnd: RawHwnd, id: i32) {
    let hwnd = hwnd as isize;
    if unsafe { UiaClientsAreListening() }.as_bool() && find(hwnd, id).is_some() {
        let it: IRawElementProviderSimple = Node { hwnd, id }.into();
        _ = unsafe { UiaRaiseAutomationEvent(&it, UIA_AutomationFocusChangedEventId) };
    }
}

pub(super) fn raise_changed(hwnd: RawHwnd) {
    if unsafe { UiaClientsAreListening() }.as_bool() {
        let root: IRawElementProviderSimple = Root { hwnd: hwnd as isize }.into();
        let mut id = [UiaAppendRuntimeId as i32, 0];
        _ = unsafe { UiaRaiseStructureChangedEvent(&root, StructureChangeType_ChildrenInvalidated, id.as_mut_ptr(), id.len() as i32) };
    }
}

fn find(hwnd: isize, id: i32) -> Option<Item> { items(hwnd).iter().find(|i| i.id == id).cloned() }

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, Agile = false)]
struct Root { hwnd: isize }

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> { nothing() }
    // its name, type and place come from the window itself
    fn GetPropertyValue(&self, _: UIA_PROPERTY_ID) -> Result<VARIANT> { Ok(VARIANT::default()) }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { unsafe { UiaHostProviderFromHwnd(window(self.hwnd)) } }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let list = items(self.hwnd);
        let it = match to {
            NavigateDirection_FirstChild => list.first(),
            NavigateDirection_LastChild => list.last(),
            _ => None,
        };
        it.map_or_else(nothing, |i| Ok(Node { hwnd: self.hwnd, id: i.id }.into()))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { nothing() } // Windows knows the window
    fn BoundingRectangle(&self) -> Result<UiaRect> { Ok(UiaRect::default()) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { nothing() }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root { hwnd: self.hwnd }.into()) }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let mut p = POINT { x: x as i32, y: y as i32 };
        unsafe { ScreenToClient(self.hwnd as RawHwnd, &mut p) };
        super::under(&items(self.hwnd), p).map_or_else(nothing, |id| Ok(Node { hwnd: self.hwnd, id }.into()))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        items(self.hwnd).iter().find(|i| i.focused).map_or_else(nothing, |i| Ok(Node { hwnd: self.hwnd, id: i.id }.into()))
    }
}

#[implement(
    IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider, IRangeValueProvider, IValueProvider,
    ISelectionItemProvider, Agile = false
)]
struct Node { hwnd: isize, id: i32 }

impl Node {
    fn item(&self) -> Result<Item> { find(self.hwnd, self.id).ok_or_else(|| Error::from(windows::core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))) }
    fn act(&self, a: Act) -> Result<()> {
        self.item()?;
        post(self.hwnd, self.id, pack(a));
        Ok(())
    }
}

/// The kinds of control and what each lets a reader do.
pub(super) fn kind(role: Role) -> UIA_CONTROLTYPE_ID {
    match role {
        Role::Button => UIA_ButtonControlTypeId,
        Role::Switch => UIA_CheckBoxControlTypeId,
        Role::Choice => UIA_ComboBoxControlTypeId,
        Role::Slider => UIA_SliderControlTypeId,
        Role::Meter => UIA_ProgressBarControlTypeId,
        Role::Line => UIA_ListItemControlTypeId,
        Role::Tab => UIA_TabItemControlTypeId,
        Role::Heading | Role::Text => UIA_TextControlTypeId,
    }
}

pub(super) fn offers(it: &Item, p: UIA_PATTERN_ID) -> bool {
    match p {
        UIA_InvokePatternId => matches!(it.role, Role::Button | Role::Choice | Role::Line | Role::Tab),
        UIA_TogglePatternId => matches!(it.state, State::On(_)),
        UIA_RangeValuePatternId => matches!(it.state, State::Level(_)),
        UIA_ValuePatternId => !it.value.is_empty() && !matches!(it.role, Role::Heading | Role::Text),
        UIA_SelectionItemPatternId => matches!(it.state, State::Selected(_)),
        _ => false,
    }
}

impl IRawElementProviderSimple_Impl for Node_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> {
        if !offers(&self.item()?, p) { return nothing(); }
        let it: IRawElementProviderSimple = Node { hwnd: self.hwnd, id: self.id }.into();
        it.cast()
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let it = self.item()?;
        Ok(match p {
            UIA_NamePropertyId => it.name.as_str().into(),
            UIA_ControlTypePropertyId => kind(it.role).0.into(),
            UIA_HelpTextPropertyId if !it.help.is_empty() => it.help.as_str().into(),
            UIA_AutomationIdPropertyId => it.id.to_string().as_str().into(),
            UIA_IsKeyboardFocusablePropertyId => (!matches!(it.role, Role::Heading | Role::Text | Role::Meter)).into(),
            UIA_HasKeyboardFocusPropertyId => it.focused.into(),
            UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            UIA_HeadingLevelPropertyId if it.role == Role::Heading => HeadingLevel2.0.into(),
            UIA_IsOffscreenPropertyId => {
                let (w, h) = client(self.hwnd);
                super::off_screen(&it.rect, w, h).into()
            }
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { nothing() }
}

impl IRawElementProviderFragment_Impl for Node_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let next = match to {
            NavigateDirection_Parent => return Ok(Root { hwnd: self.hwnd }.into()),
            NavigateDirection_NextSibling => super::beside(&items(self.hwnd), self.id, false),
            NavigateDirection_PreviousSibling => super::beside(&items(self.hwnd), self.id, true),
            _ => None,
        };
        next.map_or_else(nothing, |id| Ok(Node { hwnd: self.hwnd, id }.into()))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, 2);
            if a.is_null() { return Err(E_FAIL.into()); }
            for (i, v) in [UiaAppendRuntimeId as i32, self.id].iter().enumerate() {
                SafeArrayPutElement(a, &(i as i32), (v as *const i32).cast())?;
            }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let r = self.item()?.rect;
        let mut p = POINT { x: r.left, y: r.top };
        unsafe { ClientToScreen(self.hwnd as RawHwnd, &mut p) };
        Ok(UiaRect { left: p.x as f64, top: p.y as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { nothing() }
    fn SetFocus(&self) -> Result<()> { self.act(Act::Focus) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root { hwnd: self.hwnd }.into()) }
}

impl IInvokeProvider_Impl for Node_Impl {
    fn Invoke(&self) -> Result<()> { self.act(Act::Press) }
}

impl IToggleProvider_Impl for Node_Impl {
    fn Toggle(&self) -> Result<()> { self.act(Act::Press) }
    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(match self.item()?.state { State::On(true) => ToggleState_On, State::On(false) => ToggleState_Off, _ => ToggleState_Indeterminate })
    }
}

impl IRangeValueProvider_Impl for Node_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        if self.item()?.role != Role::Slider { return Err(E_FAIL.into()); }
        self.act(Act::Level(v / 100.0))
    }
    fn Value(&self) -> Result<f64> { Ok(match self.item()?.state { State::Level(v) => (v * 100.0).round(), _ => 0.0 }) }
    fn IsReadOnly(&self) -> Result<BOOL> { Ok((self.item()?.role != Role::Slider).into()) }
    fn Maximum(&self) -> Result<f64> { Ok(100.0) }
    fn Minimum(&self) -> Result<f64> { Ok(0.0) }
    fn LargeChange(&self) -> Result<f64> { Ok(10.0) }
    fn SmallChange(&self) -> Result<f64> { Ok(5.0) }
}

impl IValueProvider_Impl for Node_Impl {
    fn SetValue(&self, _: &PCWSTR) -> Result<()> { Err(E_FAIL.into()) }
    fn Value(&self) -> Result<BSTR> { Ok(self.item()?.value.as_str().into()) }
    fn IsReadOnly(&self) -> Result<BOOL> { Ok(true.into()) }
}

impl ISelectionItemProvider_Impl for Node_Impl {
    fn Select(&self) -> Result<()> { self.act(Act::Press) }
    fn AddToSelection(&self) -> Result<()> { self.act(Act::Press) }
    fn RemoveFromSelection(&self) -> Result<()> { Err(E_FAIL.into()) }
    fn IsSelected(&self) -> Result<BOOL> { Ok(matches!(self.item()?.state, State::Selected(true)).into()) }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> { nothing() }
}
