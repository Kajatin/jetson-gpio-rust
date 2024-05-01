extern crate nix;
extern crate libc;

use nix::fcntl::{self, OFlag};
use nix::ioctl_readwrite;
use nix::ioctl_read;
use nix::sys::stat::Mode;
use std::ffi::{CString, CStr};
use std::os::unix::io::{RawFd, AsRawFd};
use std::ptr;

const GPIO_HIGH: u8 = 1;

const GPIOHANDLE_REQUEST_INPUT: u32 = 0x1;
const GPIOHANDLE_REQUEST_OUTPUT: u32 = 0x2;

const GPIOEVENT_REQUEST_RISING_EDGE: u32 = 0x1;
const GPIOEVENT_REQUEST_FALLING_EDGE: u32 = 0x2;
const GPIOEVENT_REQUEST_BOTH_EDGES: u32 = 0x3;

ioctl_readwrite!(gpio_get_chipinfo_ioctl, b'B', 0x401, gpiochip_info);
ioctl_readwrite!(gpio_get_lineinfo_ioctl, b'B', 0x402, gpioline_info);
ioctl_readwrite!(gpio_get_linehandle_ioctl, b'B', 0x403, gpiohandle_request);
ioctl_readwrite!(gpiohandle_get_line_values_ioctl, b'B', 0x408, gpiohandle_data);
ioctl_readwrite!(gpiohandle_set_line_values_ioctl, b'B', 0x409, gpiohandle_data);
ioctl_read!(gpio_get_lineevent_ioctl, b'B', 0x404, gpioevent_request);

#[repr(C)]
struct gpiochip_info {
    name: [libc::c_char; 32],
    label: [libc::c_char; 32],
    lines: u32,
}

#[repr(C)]
struct gpioline_info {
    line_offset: u32,
    flags: u32,
    name: [libc::c_char; 32],
    consumer: [libc::c_char; 32],
}

#[repr(C)]
struct gpiohandle_request {
    lineoffsets: [u32; 64],
    flags: u32,
    default_values: [u8; 64],
    consumer_label: [libc::c_char; 32],
    lines: u32,
    fd: RawFd,
}

#[repr(C)]
struct gpiohandle_data {
    values: [u8; 64],
}

#[repr(C)]
struct gpioevent_request {
    lineoffset: u32,
    handleflags: u32,
    eventflags: u32,
    consumer_label: [libc::c_char; 32],
    fd: RawFd,
}

fn chip_open(gpio_chip: &str) -> nix::Result<RawFd> {
    let c_str = CString::new(gpio_chip).unwrap();
    fcntl::open(c_str.as_c_str(), OFlag::O_RDONLY, Mode::empty())
}

fn main() {
    let gpio_chip = "/dev/gpiochip0";
    let chip_fd = chip_open(gpio_chip).expect("Failed to open GPIO chip");
    let mut chip_info = gpiochip_info {
        name: [0; 32],
        label: [0; 32],
        lines: 0,
    };

    unsafe {
        gpio_get_chipinfo_ioctl(chip_fd, &mut chip_info as *mut _).expect("Failed to get chip info");
    }

    let label = unsafe { CStr::from_ptr(chip_info.label.as_ptr()) };
    println!("Chip label: {}", label.to_string_lossy());

    // More operations here...
}
