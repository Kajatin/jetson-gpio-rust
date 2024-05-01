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
