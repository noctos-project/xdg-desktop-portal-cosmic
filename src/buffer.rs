use std::os::fd::{AsFd, OwnedFd};

pub struct Plane<Fd: AsFd> {
    pub fd: Fd,
    pub offset: u32,
    pub stride: u32,
}

pub struct Dmabuf<Fd: AsFd> {
    pub format: gbm::Format,
    pub modifier: gbm::Modifier,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Plane<Fd>>,
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
pub fn create_memfd(width: u32, height: u32) -> OwnedFd {
    let name = c"pipewire-screencopy";
    let fd = rustix::fs::memfd_create(name, rustix::fs::MemfdFlags::CLOEXEC).unwrap(); // XXX
    rustix::fs::ftruncate(&fd, (width * height * 4) as _).unwrap();
    fd
}

// No memfd_create (illumos and others): an unlinked POSIX shared memory
// object gives the same anonymous, mappable descriptor.
#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
pub fn create_memfd(width: u32, height: u32) -> OwnedFd {
    use rustix::fs::Mode;
    use rustix::shm;
    use std::sync::atomic::{AtomicU32, Ordering};

    static SERIAL: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "/pipewire-screencopy-{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    let fd = shm::open(
        name.as_str(),
        shm::OFlags::CREATE | shm::OFlags::EXCL | shm::OFlags::RDWR,
        Mode::RUSR | Mode::WUSR,
    )
    .unwrap(); // XXX
    let _ = shm::unlink(name.as_str());
    rustix::fs::ftruncate(&fd, (width * height * 4) as _).unwrap();
    fd
}

pub fn create_dmabuf<T: AsFd>(
    device: &gbm::Device<T>,
    format: gbm::Format,
    modifier: gbm::Modifier,
    width: u32,
    height: u32,
) -> Dmabuf<OwnedFd> {
    let buffer = if modifier != gbm::Modifier::Invalid {
        device
            .create_buffer_object_with_modifiers2::<()>(
                width,
                height,
                format,
                [modifier].into_iter(),
                gbm::BufferObjectFlags::empty(),
            )
            .unwrap()
    } else {
        device
            .create_buffer_object::<()>(width, height, format, gbm::BufferObjectFlags::empty())
            .unwrap()
    };
    Dmabuf {
        format,
        modifier,
        width,
        height,
        planes: (0..buffer.plane_count() as i32)
            .map(|i| Plane {
                fd: buffer.fd_for_plane(i).unwrap(), // XXX
                offset: buffer.offset(i),
                stride: buffer.stride_for_plane(i),
            })
            .collect(),
    }
}
