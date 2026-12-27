//! One lazy worker per UI thread. Slots belong to the runtime, so removing a
//! preview drops its cache and disconnects any queued or running work.
use crate::{
    Str,
    image::Image,
    pdf::native::Doc,
    ui::{self, PdfOptions},
};
use std::{
    rc::Rc,
    sync::{Arc, Mutex, Weak, mpsc},
    thread,
    time::SystemTime,
};

const CAPACITY: usize = 4;
const MAX_PIXELS: u64 = 8 * 1024 * 1024;

#[derive(Default)]
pub(in crate::ui) struct Previews {
    pub(in crate::ui) ordinal: usize,
    worker: Option<Worker>,
}

struct Worker {
    queue: mpsc::Sender<Weak<Mutex<Mailbox>>>,
    handle: thread::JoinHandle<()>,
}

impl Worker {
    fn start(wake: impl Fn() + Send + 'static) -> Option<Self> {
        let (queue, jobs) = mpsc::channel::<Weak<Mutex<Mailbox>>>();
        let handle = thread::Builder::new()
            .name("pdf-preview".into())
            .spawn(move || {
                for slot in jobs {
                    let Some(job) = slot.upgrade().and_then(|m| {
                        let mut m = m.lock().unwrap();
                        m.queued = false;
                        m.pending.take()
                    }) else {
                        continue;
                    };
                    // Never hold the mailbox lock (or keep the slot alive) during I/O or rasterization.
                    let output = render(&job);
                    if let Some(mailbox) = slot.upgrade()
                        && mailbox.lock().unwrap().publish(job.generation, output)
                    {
                        wake();
                    }
                }
            })
            .ok()?;
        Some(Self { queue, handle })
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        // Only at app shutdown / library unload, never on page turns or unmount.
        if let Some(Worker { queue, handle }) = self.worker.take() {
            drop(queue);
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    version: (SystemTime, u64),
    page: usize,
    width: u32,
    height: u32,
}

fn version(path: &str) -> Option<(SystemTime, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

struct Job {
    path: String,
    key: Key,
    generation: u64,
}

#[derive(Default)]
struct Output {
    count: usize,
    image: Option<Image>,
}

#[derive(Default)]
struct Mailbox {
    generation: u64,
    queued: bool,
    pending: Option<Job>,
    ready: Option<Output>,
}

impl Mailbox {
    fn publish(&mut self, generation: u64, output: Output) -> bool {
        if generation != self.generation {
            return false;
        }
        self.ready = Some(output);
        true
    }
}

#[derive(Default)]
struct Preview {
    src: Str,
    current: Option<Key>,
    count: usize,
    cache: Vec<(Key, Option<Rc<Image>>)>,
    mailbox: Arc<Mutex<Mailbox>>,
}

type Page = (usize, Option<Rc<Image>>, bool);

impl Preview {
    fn request(
        &mut self,
        src: &Str,
        key: Key,
        submit: impl FnOnce(Weak<Mutex<Mailbox>>) -> bool,
    ) -> Page {
        let changed = self.src != *src || self.current.is_none_or(|old| old.version != key.version);
        if changed {
            self.src = src.clone();
            self.cache.clear();
            self.count = 0;
        }
        let mut mailbox = self.mailbox.lock().unwrap();
        let new_request = changed || self.current != Some(key);
        if new_request {
            self.current = Some(key);
            mailbox.generation = mailbox.generation.wrapping_add(1);
            mailbox.ready = None;
        }
        if let Some(index) = self.cache.iter().position(|(k, _)| *k == key) {
            mailbox.pending = None;
            self.cache[index..].rotate_left(1);
            return (self.count, self.cache.last().unwrap().1.clone(), false);
        }
        if new_request {
            let generation = mailbox.generation;
            let job = Job {
                path: src.to_string(),
                key,
                generation,
            };
            mailbox.pending = Some(job);
            if !mailbox.queued {
                mailbox.queued = submit(Arc::downgrade(&self.mailbox));
            }
            if !mailbox.queued {
                mailbox.pending = None;
                mailbox.ready = Some(Output::default());
            }
        }
        let Some(output) = mailbox.ready.take() else {
            return (self.count, None, true);
        };
        drop(mailbox);
        self.count = output.count;
        let image = output.image.map(Rc::new);
        if self.cache.len() == CAPACITY {
            self.cache.remove(0);
        }
        self.cache.push((key, image.clone()));
        (self.count, image, false)
    }
}

pub(super) fn request(options: &PdfOptions) -> Page {
    const PREVIEW: u64 = 0xf916_cbd7_28aa_7104;
    let id = match options.key.as_deref() {
        Some(key) => ui::child_id(PREVIEW, key),
        None => {
            let active = ui::context::is_frame_active();
            ui::context::with_cx(|cx| {
                let ordinal = &mut cx.previews.ordinal;
                if active {
                    *ordinal += 1;
                }
                ui::child_id(PREVIEW, *ordinal)
            })
        }
    };
    let slot = ui::local_state(id, Preview::default);
    let mut preview = slot.borrow_mut();
    // One metadata lookup also detects same-path replacements without opening
    // a document or waiting on PDFium's global rendering lock.
    let Some(version) = version(&options.src) else {
        if preview.current.is_some() {
            *preview = Preview::default();
        }
        return (0, None, false);
    };
    let key = Key {
        version,
        page: options.page,
        width: (options.width * 2.0).max(1.0) as u32,
        height: (options.height * 2.0).max(1.0) as u32,
    };
    preview.request(&options.src, key, |slot| {
        ui::context::with_cx(|cx| {
            let worker = &mut cx.previews.worker;
            if worker.is_none() {
                *worker = Worker::start(ui::post_wake);
            }
            worker.as_ref().is_some_and(|w| w.queue.send(slot).is_ok())
        })
    })
}

fn render(job: &Job) -> Output {
    let key = job.key;
    let Some(doc) = Doc::open(&job.path, None, &mut false) else {
        return Output::default();
    };
    let count = doc.count().max(0) as usize;
    let page = key.page.min(count.saturating_sub(1)) as i32;
    let image = raster(&doc, page, key);
    if version(&job.path) != Some(key.version) {
        return Output::default();
    }
    Output { count, image }
}

fn raster(doc: &Doc, page: i32, key: Key) -> Option<Image> {
    let (w, h) = doc.size(page)?;
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    let pixels = u64::from(key.width) * u64::from(key.height);
    let limit = (MAX_PIXELS as f64 / pixels as f64).sqrt().min(1.0);
    let width = ((key.width as f64 * limit) as i32).clamp(1, 16384);
    let height = ((key.height as f64 * limit) as i32).clamp(1, 16384);
    let scale = (width as f32 / w).min(height as f32 / h);
    let page_w = (w * scale).round().max(1.0) as i32;
    let page_h = (h * scale).round().max(1.0) as i32;
    let mut bytes = vec![255; width as usize * height as usize * 4];
    let stride = width * 4;
    if !doc.render(
        page,
        page_w,
        page_h,
        (page_w - width) / 2,
        (page_h - height) / 2,
        width,
        height,
        &mut bytes,
        stride,
    ) {
        return None;
    }
    Image::from_pixels(&bytes, width as u32, height as u32, stride as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Str, Key) {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/widgets.pdf"
        );
        (
            path.into(),
            Key {
                version: version(path).unwrap(),
                page: 0,
                width: 160,
                height: 210,
            },
        )
    }

    #[test]
    fn background_render_is_reused_without_submitting_another_job() {
        let (src, key) = fixture();
        let (tx, rx) = mpsc::channel();
        let worker = Worker::start(move || tx.send(()).unwrap()).unwrap();
        let mut slot = Preview::default();
        assert!(slot.request(&src, key, |m| worker.queue.send(m).is_ok()).2);
        rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        let (count, image, loading) = slot.request(&src, key, |_| panic!("duplicate job"));
        assert!(!loading && count > 0);
        let image = image.unwrap();
        assert_eq!((image.width, image.height), (160, 210));
        for _ in 0..10 {
            let cached = slot.request(&src, key, |_| panic!("cache miss")).1.unwrap();
            assert!(Rc::ptr_eq(&image, &cached));
        }
        drop(worker.queue);
        worker.handle.join().unwrap();
    }

    #[test]
    fn rapid_changes_coalesce_and_reject_in_flight_results_even_after_returning() {
        let (src, key) = fixture();
        let mut slot = Preview::default();
        slot.request(&src, key, |_| true);
        let first = {
            let mut m = slot.mailbox.lock().unwrap();
            m.queued = false;
            m.pending.take().unwrap()
        };
        assert!(slot.request(&src, key, |_| panic!("already running")).2);
        slot.request(&src, Key { page: 1, ..key }, |_| true);
        for next in [
            Key { width: 320, ..key },
            Key {
                version: (SystemTime::UNIX_EPOCH, 1),
                ..key
            },
            key,
        ] {
            assert!(slot.request(&src, next, |_| panic!("already queued")).2);
        }
        let mut m = slot.mailbox.lock().unwrap();
        assert!(!m.publish(
            first.generation,
            Output {
                count: 99,
                image: None
            }
        ));
        assert!(m.ready.is_none());
        assert_eq!(m.pending.as_ref().unwrap().key, key);
        assert_ne!(m.pending.as_ref().unwrap().generation, first.generation);
    }

    #[test]
    fn cache_evicts_old_sizes_and_invalidates_on_document_change() {
        let (src, key) = fixture();
        let mut slot = Preview::default();
        for i in 0..=CAPACITY {
            let next = Key {
                width: key.width + i as u32,
                ..key
            };
            slot.request(&src, next, |_| false);
        }
        assert_eq!(slot.cache.len(), CAPACITY);
        assert!(slot.request(&src, key, |_| true).2);
        slot.request(
            &src,
            Key {
                version: (SystemTime::UNIX_EPOCH, 1),
                ..key
            },
            |_| true,
        );
        assert!(slot.cache.is_empty());
    }
}
