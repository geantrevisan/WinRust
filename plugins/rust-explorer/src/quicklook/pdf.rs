//! Pages of a PDF, drawn by Windows' own reader (Windows.Data.Pdf). The file is read into memory first: it stays free for others.
use super::load::Pic;
use std::path::Path;
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::Streams::{IRandomAccessStream, InMemoryRandomAccessStream},
    Win32::{
        Graphics::{Gdi::*, Imaging::*},
        System::{Com::*, WinRT::{BSOS_DEFAULT, CreateRandomAccessStreamOverStream, CreateStreamOverRandomAccessStream}},
        UI::Shell::SHCreateMemStream,
    },
    core::Interface,
};

const LARGEST: u64 = 256 << 20;

pub(super) struct Doc(PdfDocument);

impl Doc {
    pub(super) fn open(path: &Path) -> Option<Doc> {
        let path = crate::exact::exact(path);
        if std::fs::metadata(&path).ok()?.len() > LARGEST { return None; }
        let bytes = std::fs::read(&path).ok()?;
        unsafe {
            let mem = SHCreateMemStream(Some(&bytes))?;
            let all: IRandomAccessStream = CreateRandomAccessStreamOverStream(&mem, BSOS_DEFAULT).ok()?;
            Some(Doc(PdfDocument::LoadFromStreamAsync(&all).ok()?.join().ok()?))
        }
    }

    pub(super) fn pages(&self) -> u32 { self.0.PageCount().unwrap_or(0) }

    /// Page `n` as large as fits `room`.
    pub(super) fn page(&self, n: u32, room: (i32, i32)) -> Option<Pic> {
        let page = self.0.GetPage(n).ok()?;
        let size = page.Size().ok()?;
        let scale = (room.0 as f32 / size.Width.max(1.0)).min(room.1 as f32 / size.Height.max(1.0));
        let how = PdfPageRenderOptions::new().ok()?;
        how.SetDestinationWidth((size.Width * scale) as u32).ok()?;
        how.SetDestinationHeight((size.Height * scale) as u32).ok()?;
        let out = InMemoryRandomAccessStream::new().ok()?;
        page.RenderWithOptionsToStreamAsync(&out, &how).ok()?.join().ok()?;
        let _ = page.Close();
        let made = unsafe { bitmap(&out.cast().ok()?) };
        let _ = out.Close();
        made
    }
}

/// The picture in `from` as a 32 bit bitmap.
unsafe fn bitmap(from: &IRandomAccessStream) -> Option<Pic> {
    unsafe {
        from.Seek(0).ok()?;
        let stream: IStream = CreateStreamOverRandomAccessStream(from).ok()?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let to = wic.CreateFormatConverter().ok()?;
        to.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        to.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 16384 || h > 16384 { return None; }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let pic = Pic::new(CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?.0 as isize)?;
        to.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize)).ok()?;
        Some(pic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one page document written by hand; its table of contents is wrong on purpose, readers rebuild it.
    #[test]
    fn a_page_is_drawn_and_the_file_stays_free() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let file = std::env::temp_dir().join(format!("rx-quick-{}.pdf", std::process::id()));
        let page = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]>>endobj\ntrailer<</Root 1 0 R/Size 4>>\nstartxref\n0\n%%EOF";
        std::fs::write(&file, page).unwrap();
        let doc = Doc::open(&file);
        assert!(std::fs::remove_file(&file).is_ok());
        let Some(doc) = doc else { return }; // no PDF reader on this edition of Windows
        assert_eq!(doc.pages(), 1);
        let pic = doc.page(0, (400, 400)).unwrap();
        assert_eq!(pic.size, (400, 200));
        assert!(doc.page(5, (400, 400)).is_none());
    }
}
