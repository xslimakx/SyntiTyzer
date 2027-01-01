//! Test aid for drag and drop: opens a child of the X11 window given as the first argument,
//! the way a plugin editor is opened inside its host, and prints the drag events it gets.

#[cfg(target_os = "linux")]
fn main() {
    use baseview::{Event, EventStatus, MouseEvent, Window, WindowHandler, WindowScalePolicy};
    use raw_window_handle::{HasRawWindowHandle, RawWindowHandle, XlibWindowHandle};

    struct Parent(u64);
    unsafe impl HasRawWindowHandle for Parent {
        fn raw_window_handle(&self) -> RawWindowHandle {
            let mut h = XlibWindowHandle::empty();
            h.window = self.0 as _;
            RawWindowHandle::Xlib(h)
        }
    }
    struct Child;
    impl WindowHandler for Child {
        fn on_frame(&mut self, _: &mut Window) {}
        fn on_event(&mut self, _: &mut Window, e: Event) -> EventStatus {
            if let Event::Mouse(m @ (MouseEvent::DragEntered { .. } | MouseEvent::DragDropped { .. } | MouseEvent::DragLeft)) = e {
                println!("EVENT {m:?}");
            }
            EventStatus::Captured
        }
    }
    let parent = Parent(std::env::args().nth(1).and_then(|a| a.parse().ok()).expect("parent window id"));
    let options = baseview::WindowOpenOptions {
        title: "dnd child".into(),
        size: baseview::Size::new(600.0, 400.0),
        scale: WindowScalePolicy::ScaleFactor(1.0),
        #[cfg(feature = "opengl")]
        gl_config: None,
    };
    let mut handle = Window::open_parented(&parent, options, |_| Child);
    std::thread::sleep(std::time::Duration::from_secs(6));
    handle.close();
    std::thread::sleep(std::time::Duration::from_millis(300));
}

#[cfg(not(target_os = "linux"))]
fn main() {}
