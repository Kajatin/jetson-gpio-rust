use anyhow::Result;
use anyhow::anyhow;
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::Read,
    path::Path,
};

use crate::gpio_error::GpioError;

static CLARA_AGX_XAVIER: &str = "CLARA_AGX_XAVIER";
static JETSON_NX: &str = "JETSON_NX";
static JETSON_XAVIER: &str = "JETSON_XAVIER";
static JETSON_TX2: &str = "JETSON_TX2";
static JETSON_TX1: &str = "JETSON_TX1";
static JETSON_NANO: &str = "JETSON_NANO";
static JETSON_TX2_NX: &str = "JETSON_TX2_NX";
static JETSON_ORIN: &str = "JETSON_ORIN";
static JETSON_ORIN_NX: &str = "JETSON_ORIN_NX";
static JETSON_ORIN_NANO: &str = "JETSON_ORIN_NANO";

static JETSON_MODELS: [&str; 10] = [
    CLARA_AGX_XAVIER,
    JETSON_NX,
    JETSON_XAVIER,
    JETSON_TX2,
    JETSON_TX1,
    JETSON_NANO,
    JETSON_TX2_NX,
    JETSON_ORIN,
    JETSON_ORIN_NX,
    JETSON_ORIN_NANO,
];

/// Specifies the pin numbering mode.
///
/// The pin numbering mode is used to determine the mapping between the pin numbers
/// and the GPIO channels. The pin numbering mode can be one of the following:
///
/// * `BOARD` - The pin numbers are the physical pin numbers on the Jetson board.
/// * `BCM` - The pin numbers are the Broadcom SOC channel numbers.
/// * `TEGRA_SOC` - The pin numbers are the Tegra SOC channel numbers.
/// * `CVM` - The pin numbers are the CVM channel numbers.
///
/// # Example
///
/// ```rust
/// use jetson_gpio::{GPIO, Mode};
///
/// let mut gpio = GPIO::new();
/// gpio.setmode(Mode::BOARD).unwrap();
/// ```
#[derive(Eq, Hash, PartialEq, Clone, Copy)]
pub enum Mode {
    BOARD,
    BCM,
    // TEGRA_SOC,
    // CVM,
}

impl Mode {
    /// Converts a string to a `Mode` enum.
    ///
    /// Valid strings are:
    ///
    /// * `"BOARD"`
    /// * `"BCM"`
    /// * `"TEGRA_SOC"`
    /// * `CVM`
    ///
    /// # Example
    ///
    /// ```rust
    /// use jetson_gpio::{GPIO, Mode};
    ///
    /// let mut gpio = GPIO::new();
    /// gpio.setmode(Mode::from_str("BOARD").unwrap()).unwrap();
    /// ```
    pub fn from_str(s: &str) -> Result<Mode> {
        match s {
            "BOARD" => Ok(Mode::BOARD),
            "BCM" => Ok(Mode::BCM),
            // "TEGRA_SOC" => Ok(Mode::TEGRA_SOC),
            // "CVM" => Ok(Mode::CVM),
            _ => Err(anyhow!("Invalid mode: {}", s)),
        }
    }

    /// Converts a `Mode` enum to a string.
    ///
    /// # Example
    ///
    /// ```rust
    /// use jetson_gpio::{GPIO, Mode};
    ///
    /// let mut gpio = GPIO::new();
    /// gpio.setmode(Mode::BOARD).unwrap();
    /// assert_eq!(gpio.getmode().unwrap().to_str(), "BOARD");
    /// ```
    pub fn to_str(&self) -> &str {
        match self {
            Mode::BOARD => "BOARD",
            Mode::BCM => "BCM",
            // Mode::TEGRA_SOC => "TEGRA_SOC",
            // Mode::CVM => "CVM",
        }
    }

    /// Checks if the `Mode` is valid.
    ///
    /// # Example
    ///
    /// ```rust
    /// use jetson_gpio::{GPIO, Mode};
    ///
    /// let mut gpio = GPIO::new();
    /// assert_eq!(Mode::BOARD.is_valid(), true);
    /// assert_eq!(Mode::BCM.is_valid(), true);
    /// assert_eq!(Mode::TEGRA_SOC.is_valid(), false);
    /// assert_eq!(Mode::CVM.is_valid(), false);
    /// ```
    pub fn is_valid(&self) -> bool {
        match self {
            Mode::BOARD => true,
            Mode::BCM => true,
            // Mode::TEGRA_SOC => true,
            // Mode::CVM => true,
            _ => false,
        }
    }
}

/// Contains all relevant GPIO data for each Jetson platform.
///
/// This information is automatically configured during the initialization of the library.
/// The fields are:
/// - Linux GPIO pin number (line offset within chip, not global)
/// - Linux exported GPIO name, (entries omitted if exported filename is gpio%i)
/// - GPIO chip name/instance
/// - Pin number (BOARD mode)
/// - Pin number (BCM mode)
/// - Pin name (CVM mode)
/// - Pin name (TEGRA_SOC mode)
/// - PWM chip sysfs directory
/// - PWM ID within PWM chip
#[derive(Clone, Debug)]
struct PinDefinition {
    gpio: u32,
    name: String,
    chip_name: String,
    board: u32,
    bcm: u32,
    cvm: String,
    tegra_soc: String,
    pwm_chip_sysfs: Option<String>,
    pwm_id: Option<u32>,
}

/// Contains information about the Jetson platform.
///
/// This information is automatically gathered during the initialization of the library.
/// The fields are:
/// * `p1_revision`: P1 revision number
/// * `ram`: RAM size
/// * `revision`: Board revision
/// * `ttype`: Board type
/// * `manufacturer`: Board manufacturer
/// * `processor`: Processor type
#[derive(Debug, Clone)]
pub struct JetsonInfo {
    pub pin_defs: Vec<PinDefinition>,
    pub p1_revision: u32,
    pub ram: String,
    pub revision: String,
    pub ttype: String,
    pub manufacturer: String,
    pub processor: String,
}

/// Contains information about a single GPIO channel.
///
/// This information is automatically gathered during the initialization of the library.
/// The fields are:
/// * `channel`: The pin number in specified mode (BOARD or BCM)
/// * `chip_fd`: The file descriptor of the chip
/// * `line_handle`: The file descriptor of the line
/// * `line_offset`: Linux GPIO pin number (line offset inside chip, not global)
/// * `direction`: The direction of a pin is configured (in or out)
/// * `edge`: Rising and/or falling edge being monitored
/// * `consumer`: Consumer label
/// * `gpio_name`: Linux exported GPIO name
/// * `gpio_chip`: GPIO chip name/instance
/// * `pwm_chip_dir`: PWM chip sysfs directory
/// * `pwm_id`: PWM ID within PWM chip
#[derive(Debug, Clone)]
pub struct ChannelInfo {
    pub channel: u32,
    pub chip_fd: Option<String>,
    pub line_handle: Option<String>,
    pub line_offset: u32,
    pub direction: Option<String>,
    pub edge: Option<String>,
    pub consumer: String,
    pub gpio_name: String,
    pub gpio_chip: String,
    pub pwm_chip_dir: Option<String>,
    pub pwm_id: Option<u32>,
}

impl ChannelInfo {
    pub fn new(
        channel: u32,
        line_offset: u32,
        gpio_name: String,
        gpio_chip: String,
        pwm_chip_dir: Option<String>,
        pwm_id: Option<u32>,
    ) -> Self {
        ChannelInfo {
            channel,
            chip_fd: None,
            line_handle: None,
            line_offset,
            direction: None,
            edge: None,
            consumer: String::from("Jetson-gpio"),
            gpio_name,
            gpio_chip,
            pwm_chip_dir,
            pwm_id,
        }
    }
}

fn get_pin_defs(model: &str) -> Result<Vec<PinDefinition>, anyhow::Error> {
    let clara_agx_xavier_pin_defs = [
        PinDefinition {
            gpio: 106,
            name: String::from("PQ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("MCLK05"),
            tegra_soc: String::from("SOC_GPIO42"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 112,
            name: String::from("PR.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("UART1_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 51,
            name: String::from("PH.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S2_CLK"),
            tegra_soc: String::from("DAP2_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 96,
            name: String::from("PP.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("GPIO32"),
            tegra_soc: String::from("SOC_GPIO04"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 84,
            name: String::from("PN.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO27"),
            tegra_soc: String::from("SOC_GPIO54"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 8,
            name: String::from("PBB.00"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 16,
            bcm: 23,
            cvm: String::from("GPIO8"),
            tegra_soc: String::from("CAN1_STB"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 44,
            name: String::from("PH.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("GPIO35"),
            tegra_soc: String::from("SOC_GPIO12"),
            pwm_chip_sysfs: Some(String::from("32c0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 162,
            name: String::from("PZ.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 161,
            name: String::from("PZ.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 101,
            name: String::from("PQ.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("GPIO17"),
            tegra_soc: String::from("SOC_GPIO21"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 160,
            name: String::from("PZ.03"),
            chip_name: String::from("tegra194-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("SPI1_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 163,
            name: String::from("PZ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI1_CS0_N"),
            tegra_soc: String::from("SPI1_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 164,
            name: String::from("PZ.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI1_CS1_N"),
            tegra_soc: String::from("SPI1_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 3,
            name: String::from("PAA.03"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 29,
            bcm: 5,
            cvm: String::from("CAN0_DIN"),
            tegra_soc: String::from("CAN0_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 2,
            name: String::from("PAA.02"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 31,
            bcm: 6,
            cvm: String::from("CAN0_DOUT"),
            tegra_soc: String::from("CAN0_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 9,
            name: String::from("PBB.01"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO9"),
            tegra_soc: String::from("CAN1_EN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 0,
            name: String::from("PAA.00"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 33,
            bcm: 13,
            cvm: String::from("CAN1_DOUT"),
            tegra_soc: String::from("CAN1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 54,
            name: String::from("PI.02"),
            chip_name: String::from("tegra194-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S2_FS"),
            tegra_soc: String::from("DAP2_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 113,
            name: String::from("PR.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("UART1_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 1,
            name: String::from("PAA.01"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 37,
            bcm: 26,
            cvm: String::from("CAN1_DIN"),
            tegra_soc: String::from("CAN1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 53,
            name: String::from("PI.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S2_DIN"),
            tegra_soc: String::from("DAP2_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 52,
            name: String::from("PI.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S2_DOUT"),
            tegra_soc: String::from("DAP2_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_nx_pin_defs = [
        PinDefinition {
            gpio: 118,
            name: String::from("PS.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("GPIO09"),
            tegra_soc: String::from("AUD_MCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 112,
            name: String::from("PR.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("UART1_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 127,
            name: String::from("PT.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S0_SCLK"),
            tegra_soc: String::from("DAP5_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 149,
            name: String::from("PY.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("SPI1_SCK"),
            tegra_soc: String::from("SPI3_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 16,
            name: String::from("PCC.04"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO12"),
            tegra_soc: String::from("TOUCH_CLK"),
            pwm_chip_sysfs: Some(String::from("c340000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 153,
            name: String::from("PY.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 16,
            bcm: 23,
            cvm: String::from("SPI1_CS1"),
            tegra_soc: String::from("SPI3_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 152,
            name: String::from("PY.03"),
            chip_name: String::from("tegra194-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("SPI3_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 162,
            name: String::from("PZ.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI0_MOSI"),
            tegra_soc: String::from("SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 161,
            name: String::from("PZ.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI0_MISO"),
            tegra_soc: String::from("SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 150,
            name: String::from("PY.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("SPI3_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 160,
            name: String::from("PZ.03"),
            chip_name: String::from("tegra194-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI0_SCK"),
            tegra_soc: String::from("SPI1_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 163,
            name: String::from("PZ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI0_CS0"),
            tegra_soc: String::from("SPI1_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 164,
            name: String::from("PZ.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI0_CS1"),
            tegra_soc: String::from("SPI1_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 105,
            name: String::from("PQ.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO01"),
            tegra_soc: String::from("SOC_GPIO41"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 106,
            name: String::from("PQ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO11"),
            tegra_soc: String::from("SOC_GPIO42"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 108,
            name: String::from("PR.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO07"),
            tegra_soc: String::from("SOC_GPIO44"),
            pwm_chip_sysfs: Some(String::from("32f0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 84,
            name: String::from("PN.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO13"),
            tegra_soc: String::from("SOC_GPIO54"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 130,
            name: String::from("PU.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_FS"),
            tegra_soc: String::from("DAP5_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 113,
            name: String::from("PR.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("UART1_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 151,
            name: String::from("PY.02"),
            chip_name: String::from("tegra194-gpio"),
            board: 37,
            bcm: 26,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("SPI3_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 129,
            name: String::from("PT.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_DIN"),
            tegra_soc: String::from("DAP5_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 128,
            name: String::from("PT.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_DOUT"),
            tegra_soc: String::from("DAP5_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_xavier_pin_defs = [
        PinDefinition {
            gpio: 106,
            name: String::from("PQ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("MCLK05"),
            tegra_soc: String::from("SOC_GPIO42"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 112,
            name: String::from("PR.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("UART1_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 51,
            name: String::from("PH.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S2_CLK"),
            tegra_soc: String::from("DAP2_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 108,
            name: String::from("PR.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("PWM01"),
            tegra_soc: String::from("SOC_GPIO44"),
            pwm_chip_sysfs: Some(String::from("32f0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 84,
            name: String::from("PN.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO27"),
            tegra_soc: String::from("SOC_GPIO54"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 8,
            name: String::from("BB.00"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 16,
            bcm: 23,
            cvm: String::from("GPIO8"),
            tegra_soc: String::from("CAN1_STB"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 44,
            name: String::from("PH.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("GPIO35"),
            tegra_soc: String::from("SOC_GPIO12"),
            pwm_chip_sysfs: Some(String::from("32c0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 162,
            name: String::from("PZ.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 161,
            name: String::from("PZ.04"),
            chip_name: String::from("tegra194-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 101,
            name: String::from("PQ.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("GPIO17"),
            tegra_soc: String::from("SOC_GPIO21"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 160,
            name: String::from("PZ.03"),
            chip_name: String::from("tegra194-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("SPI1_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 163,
            name: String::from("PZ.06"),
            chip_name: String::from("tegra194-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI1_CS0_N"),
            tegra_soc: String::from("SPI1_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 164,
            name: String::from("PZ.07"),
            chip_name: String::from("tegra194-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI1_CS1_N"),
            tegra_soc: String::from("SPI1_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 3,
            name: String::from("PAA.03"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 29,
            bcm: 5,
            cvm: String::from("CAN0_DIN"),
            tegra_soc: String::from("CAN0_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 2,
            name: String::from("PAA.02"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 31,
            bcm: 6,
            cvm: String::from("CAN0_DOUT"),
            tegra_soc: String::from("CAN0_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 9,
            name: String::from("PBB.01"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO9"),
            tegra_soc: String::from("CAN1_EN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 0,
            name: String::from("PAA.00"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 33,
            bcm: 13,
            cvm: String::from("CAN1_DOUT"),
            tegra_soc: String::from("CAN1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 54,
            name: String::from("PI.02"),
            chip_name: String::from("tegra194-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S2_FS"),
            tegra_soc: String::from("DAP2_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 113,
            name: String::from("PR.05"),
            chip_name: String::from("tegra194-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("UART1_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 1,
            name: String::from("PAA.01"),
            chip_name: String::from("tegra194-gpio-aon"),
            board: 37,
            bcm: 26,
            cvm: String::from("CAN1_DIN"),
            tegra_soc: String::from("CAN1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 53,
            name: String::from("PI.01"),
            chip_name: String::from("tegra194-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S2_DIN"),
            tegra_soc: String::from("DAP2_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 52,
            name: String::from("PI.00"),
            chip_name: String::from("tegra194-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S2_DOUT"),
            tegra_soc: String::from("DAP2_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_tx2_pin_defs = [
        PinDefinition {
            gpio: 76,
            name: String::from("PJ.04"),
            chip_name: String::from("tegra-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("PAUDIO_MCLK"),
            tegra_soc: String::from("AUD_MCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 146,
            name: String::from("PT.02"),
            chip_name: String::from("tegra-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("PUART0_RTS"),
            tegra_soc: String::from("UART1_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 72,
            name: String::from("PJ.00"),
            chip_name: String::from("tegra-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("PI2S0_CLK"),
            tegra_soc: String::from("DAP1_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 77,
            name: String::from("PJ.05"),
            chip_name: String::from("tegra-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("PGPIO20_AUD_INT"),
            tegra_soc: String::from("GPIO_AUD0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 15,
            name: String::from("GPIO_EXP_P16"),
            chip_name: String::from("tca9539"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO_EXP_P17"),
            tegra_soc: String::from("GPIO_EXP_P17"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 40,
            name: String::from("PAA.00"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 16,
            bcm: 23,
            cvm: String::from("AO_DMIC_IN_DAT"),
            tegra_soc: String::from("CAN_GPIO0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 161,
            name: String::from("PY.01"),
            chip_name: String::from("tegra-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("GPIO16_MDM_WAKE_AP"),
            tegra_soc: String::from("GPIO_MDM2"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 109,
            name: String::from("PN.05"),
            chip_name: String::from("tegra-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("GPIO_CAM6"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 108,
            name: String::from("PN.04"),
            chip_name: String::from("tegra-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("GPIO_CAM5"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 14,
            name: String::from("GPIO_EXP_P16"),
            chip_name: String::from("tca9539"),
            board: 22,
            bcm: 25,
            cvm: String::from("GPIO_EXP_P16"),
            tegra_soc: String::from("GPIO_EXP_P16"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 107,
            name: String::from("PN.03"),
            chip_name: String::from("tegra-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("GPIO_CAM4"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 110,
            name: String::from("PN.06"),
            chip_name: String::from("tegra-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("GPIO_CAM7"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 78,
            name: String::from("PJ.06"),
            chip_name: String::from("tegra-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO19_AUD_RST"),
            tegra_soc: String::from("GPIO_AUD1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 42,
            name: String::from("PAA.02"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO9_MOTION_INT"),
            tegra_soc: String::from("CAN_GPIO2"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 41,
            name: String::from("PAA.01"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 32,
            bcm: 12,
            cvm: String::from("AO_DMIC_IN_CLK"),
            tegra_soc: String::from("CAN_GPIO1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 69,
            name: String::from("PI.05"),
            chip_name: String::from("tegra-gpio"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO11_AP_WAKE_BT"),
            tegra_soc: String::from("GPIO_PQ5"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 75,
            name: String::from("PJ.03"),
            chip_name: String::from("tegra-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_LRCLK"),
            tegra_soc: String::from("DAP1_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 147,
            name: String::from("PT.03"),
            chip_name: String::from("tegra-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART0_CTS"),
            tegra_soc: String::from("UART1_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 68,
            name: String::from("PI.04"),
            chip_name: String::from("tegra-gpio"),
            board: 37,
            bcm: 26,
            cvm: String::from("GPIO8_ALS_PROX_INT"),
            tegra_soc: String::from("GPIO_PQ4"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 74,
            name: String::from("PJ.02"),
            chip_name: String::from("tegra-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_SDIN"),
            tegra_soc: String::from("DAP1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 73,
            name: String::from("PJ.01"),
            chip_name: String::from("tegra-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_SDOUT"),
            tegra_soc: String::from("DAP1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_tx1_pin_defs = [
        PinDefinition {
            gpio: 216,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("AUDIO_MCLK"),
            tegra_soc: String::from("AUD_MCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 162,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART0_RTS"),
            tegra_soc: String::from("UART1_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 11,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S0_CLK"),
            tegra_soc: String::from("DAP1_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 38,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("GPIO20_AUD_INT"),
            tegra_soc: String::from("GPIO_PE6"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 15,
            name: String::from(""),
            chip_name: String::from("tca9539"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO_EXP_P17"),
            tegra_soc: String::from("GPIO_EXP_P17"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 37,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 16,
            bcm: 23,
            cvm: String::from("AO_DMIC_IN_DAT"),
            tegra_soc: String::from("DMIC3_DAT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 184,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("GPIO16_MDM_WAKE_AP"),
            tegra_soc: String::from("MODEM_WAKE_AP"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 16,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 17,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 14,
            name: String::from(""),
            chip_name: String::from("tca9539"),
            board: 22,
            bcm: 25,
            cvm: String::from("GPIO_EXP_P16"),
            tegra_soc: String::from("GPIO_EXP_P16"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 18,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("SPI1_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 19,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("SPI1_CS0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 20,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI1_CS1"),
            tegra_soc: String::from("SPI1_CS1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 219,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO19_AUD_RST"),
            tegra_soc: String::from("GPIO_X1_AUD"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 186,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO9_MOTION_INT"),
            tegra_soc: String::from("MOTION_INT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 36,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 32,
            bcm: 12,
            cvm: String::from("AO_DMIC_IN_CLK"),
            tegra_soc: String::from("DMIC3_CLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 63,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO11_AP_WAKE_BT"),
            tegra_soc: String::from("AP_WAKE_NFC"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 8,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_LRCLK"),
            tegra_soc: String::from("DAP1_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 163,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART0_CTS"),
            tegra_soc: String::from("UART1_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 187,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 37,
            bcm: 26,
            cvm: String::from("GPIO8_ALS_PROX_INT"),
            tegra_soc: String::from("ALS_PROX_INT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 9,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_SDIN"),
            tegra_soc: String::from("DAP1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 10,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_SDOUT"),
            tegra_soc: String::from("DAP1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_nano_pin_defs = [
        PinDefinition {
            gpio: 216,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("GPIO9"),
            tegra_soc: String::from("AUD_MCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 50,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("UART2_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 79,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S0_SCLK"),
            tegra_soc: String::from("DAP4_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 14,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("SPI1_SCK"),
            tegra_soc: String::from("SPI2_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 194,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO12"),
            tegra_soc: String::from("LCD_TE"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 232,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 16,
            bcm: 23,
            cvm: String::from("SPI1_CS1"),
            tegra_soc: String::from("SPI2_CS1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 15,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("SPI2_CS0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 16,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI0_MOSI"),
            tegra_soc: String::from("SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 17,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI0_MISO"),
            tegra_soc: String::from("SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 13,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("SPI2_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 18,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI0_SCK"),
            tegra_soc: String::from("SPI1_SCK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 19,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI0_CS0"),
            tegra_soc: String::from("SPI1_CS0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 20,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI0_CS1"),
            tegra_soc: String::from("SPI1_CS1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 149,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO01"),
            tegra_soc: String::from("CAM_AF_EN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 200,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO11"),
            tegra_soc: String::from("GPIO_PZ0"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 168,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO07"),
            tegra_soc: String::from("LCD_BL_PW"),
            pwm_chip_sysfs: Some(String::from("7000a000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 38,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO13"),
            tegra_soc: String::from("GPIO_PE6"),
            pwm_chip_sysfs: Some(String::from("7000a000.pwm")),
            pwm_id: Some(2),
        },
        PinDefinition {
            gpio: 76,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_FS"),
            tegra_soc: String::from("DAP4_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 51,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("UART2_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 12,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 37,
            bcm: 26,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("SPI2_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 77,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_DIN"),
            tegra_soc: String::from("DAP4_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 78,
            name: String::from(""),
            chip_name: String::from("tegra-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_DOUT"),
            tegra_soc: String::from("DAP4_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_tx2_nx_pin_defs = [
        PinDefinition {
            gpio: 76,
            name: String::from("PJ.04"),
            chip_name: String::from("tegra-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("GPIO09"),
            tegra_soc: String::from("AUD_MCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 28,
            name: String::from("PW.04"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("UART3_RTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 72,
            name: String::from("PJ.00"),
            chip_name: String::from("tegra-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S0_SCLK"),
            tegra_soc: String::from("DAP1_SCLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 17,
            name: String::from("PV.01"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 13,
            bcm: 27,
            cvm: String::from("SPI1_SCK"),
            tegra_soc: String::from("GPIO_SEN1"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 18,
            name: String::from("PC.02"),
            chip_name: String::from("tegra-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO12"),
            tegra_soc: String::from("DAP2_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 19,
            name: String::from("PC.03"),
            chip_name: String::from("tegra-gpio"),
            board: 16,
            bcm: 23,
            cvm: String::from("SPI1_CS1"),
            tegra_soc: String::from("DAP2_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 20,
            name: String::from("PV.04"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 18,
            bcm: 24,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("GPIO_SEN4"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 58,
            name: String::from("PH.02"),
            chip_name: String::from("tegra-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI0_MOSI"),
            tegra_soc: String::from("GPIO_WAN7"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 57,
            name: String::from("PH.01"),
            chip_name: String::from("tegra-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI0_MISO"),
            tegra_soc: String::from("GPIO_WAN6"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 18,
            name: String::from("PV.02"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 22,
            bcm: 25,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("GPIO_SEN2"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 56,
            name: String::from("PH.00"),
            chip_name: String::from("tegra-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("GPIO_WAN5"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 59,
            name: String::from("PH.03"),
            chip_name: String::from("tegra-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI0_CS0"),
            tegra_soc: String::from("GPIO_WAN8"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 163,
            name: String::from("PY.03"),
            chip_name: String::from("tegra-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI0_CS1"),
            tegra_soc: String::from("GPIO_MDM4"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 105,
            name: String::from("PN.01"),
            chip_name: String::from("tegra-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO01"),
            tegra_soc: String::from("GPIO_CAM2"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 50,
            name: String::from("PEE.02"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO11"),
            tegra_soc: String::from("TOUCH_CLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 8,
            name: String::from("PU.00"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO07"),
            tegra_soc: String::from("GPIO_DIS0"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 13,
            name: String::from("PU.05"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO13"),
            tegra_soc: String::from("GPIO_DIS5"),
            pwm_chip_sysfs: Some(String::from("32a0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 75,
            name: String::from("PJ.03"),
            chip_name: String::from("tegra-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_FS"),
            tegra_soc: String::from("DAP1_FS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 29,
            name: String::from("PW.05"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("UART3_CTS"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 19,
            name: String::from("PV.03"),
            chip_name: String::from("tegra-gpio-aon"),
            board: 37,
            bcm: 26,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("GPIO_SEN3"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 74,
            name: String::from("PJ.02"),
            chip_name: String::from("tegra-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_DIN"),
            tegra_soc: String::from("DAP1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 73,
            name: String::from("PJ.01"),
            chip_name: String::from("tegra-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_DOUT"),
            tegra_soc: String::from("DAP1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_orin_pin_defs = [
        PinDefinition {
            gpio: 106,
            name: String::from("PQ.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("MCLK05"),
            tegra_soc: String::from("GP66"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 112,
            name: String::from("PR.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("GP72_UART1_RTS_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 50,
            name: String::from("PH.07"),
            chip_name: String::from("tegra234-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S2_CLK"),
            tegra_soc: String::from("GP122"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 108,
            name: String::from("PR.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("PWM01"),
            tegra_soc: String::from("GP68"),
            pwm_chip_sysfs: Some(String::from("32f0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 85,
            name: String::from("PN.01"),
            chip_name: String::from("tegra234-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO27"),
            tegra_soc: String::from("GP88_PWM1"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 9,
            name: String::from("PBB.01"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 16,
            bcm: 23,
            cvm: String::from("GPIO08"),
            tegra_soc: String::from("GP26"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 43,
            name: String::from("PH.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("GPIO35"),
            tegra_soc: String::from("GP115"),
            pwm_chip_sysfs: Some(String::from("32c0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 135,
            name: String::from("PZ.05"),
            chip_name: String::from("tegra234-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("GP49_SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 134,
            name: String::from("PZ.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("GP48_SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 96,
            name: String::from("PP.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("GPIO17"),
            tegra_soc: String::from("GP56"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 133,
            name: String::from("PZ.03"),
            chip_name: String::from("tegra234-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI1_CLK"),
            tegra_soc: String::from("GP47_SPI1_CLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 136,
            name: String::from("PZ.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI1_CS0_N"),
            tegra_soc: String::from("GP50_SPI1_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 137,
            name: String::from("PZ.07"),
            chip_name: String::from("tegra234-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI1_CS1_N"),
            tegra_soc: String::from("GP51_SPI1_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 1,
            name: String::from("PAA.01"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 29,
            bcm: 5,
            cvm: String::from("CAN0_DIN"),
            tegra_soc: String::from("GP18_CAN0_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 0,
            name: String::from("PAA.00"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 31,
            bcm: 6,
            cvm: String::from("CAN0_DOUT"),
            tegra_soc: String::from("GP17_CAN0_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 8,
            name: String::from("PBB.00"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO09"),
            tegra_soc: String::from("GP25"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 2,
            name: String::from("PAA.02"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 33,
            bcm: 13,
            cvm: String::from("CAN1_DOUT"),
            tegra_soc: String::from("GP19_CAN1_DOUT"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 53,
            name: String::from("PI.02"),
            chip_name: String::from("tegra234-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S2_FS"),
            tegra_soc: String::from("GP125"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 113,
            name: String::from("PR.05"),
            chip_name: String::from("tegra234-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("GP73_UART1_CTS_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 3,
            name: String::from("PAA.03"),
            chip_name: String::from("tegra234-gpio-aon"),
            board: 37,
            bcm: 26,
            cvm: String::from("CAN1_DIN"),
            tegra_soc: String::from("GP20_CAN1_DIN"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 52,
            name: String::from("PI.01"),
            chip_name: String::from("tegra234-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S2_DIN"),
            tegra_soc: String::from("GP124"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 51,
            name: String::from("PI.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S2_DOUT"),
            tegra_soc: String::from("GP123"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    let jetson_orin_nx_pin_defs = [
        PinDefinition {
            gpio: 144,
            name: String::from("PAC.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 7,
            bcm: 4,
            cvm: String::from("GPIO09"),
            tegra_soc: String::from("GP167"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 112,
            name: String::from("PR.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 11,
            bcm: 17,
            cvm: String::from("UART1_RTS"),
            tegra_soc: String::from("GP72_UART1_RTS_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 50,
            name: String::from("PH.07"),
            chip_name: String::from("tegra234-gpio"),
            board: 12,
            bcm: 18,
            cvm: String::from("I2S0_SCLK"),
            tegra_soc: String::from("GP122"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 122,
            name: String::from("PY.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 13,
            bcm: 27,
            cvm: String::from("SPI1_SCK"),
            tegra_soc: String::from("GP36_SPI3_CLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 85,
            name: String::from("PN.01"),
            chip_name: String::from("tegra234-gpio"),
            board: 15,
            bcm: 22,
            cvm: String::from("GPIO12"),
            tegra_soc: String::from("GP88_PWM1"),
            pwm_chip_sysfs: Some(String::from("3280000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 126,
            name: String::from("PY.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 16,
            bcm: 23,
            cvm: String::from("SPI1_CS1"),
            tegra_soc: String::from("GP40_SPI3_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 125,
            name: String::from("PY.03"),
            chip_name: String::from("tegra234-gpio"),
            board: 18,
            bcm: 24,
            cvm: String::from("SPI1_CS0"),
            tegra_soc: String::from("GP39_SPI3_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 135,
            name: String::from("PZ.05"),
            chip_name: String::from("tegra234-gpio"),
            board: 19,
            bcm: 10,
            cvm: String::from("SPI0_MOSI"),
            tegra_soc: String::from("GP49_SPI1_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 134,
            name: String::from("PZ.04"),
            chip_name: String::from("tegra234-gpio"),
            board: 21,
            bcm: 9,
            cvm: String::from("SPI0_MISO"),
            tegra_soc: String::from("GP48_SPI1_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 123,
            name: String::from("PY.01"),
            chip_name: String::from("tegra234-gpio"),
            board: 22,
            bcm: 25,
            cvm: String::from("SPI1_MISO"),
            tegra_soc: String::from("GP37_SPI3_MISO"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 133,
            name: String::from("PZ.03"),
            chip_name: String::from("tegra234-gpio"),
            board: 23,
            bcm: 11,
            cvm: String::from("SPI0_SCK"),
            tegra_soc: String::from("GP47_SPI1_CLK"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 136,
            name: String::from("PZ.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 24,
            bcm: 8,
            cvm: String::from("SPI0_CS0"),
            tegra_soc: String::from("GP50_SPI1_CS0_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 137,
            name: String::from("PZ.07"),
            chip_name: String::from("tegra234-gpio"),
            board: 26,
            bcm: 7,
            cvm: String::from("SPI0_CS1"),
            tegra_soc: String::from("GP51_SPI1_CS1_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 105,
            name: String::from("PQ.05"),
            chip_name: String::from("tegra234-gpio"),
            board: 29,
            bcm: 5,
            cvm: String::from("GPIO01"),
            tegra_soc: String::from("GP65"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 106,
            name: String::from("PQ.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 31,
            bcm: 6,
            cvm: String::from("GPIO11"),
            tegra_soc: String::from("GP66"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 41,
            name: String::from("PG.06"),
            chip_name: String::from("tegra234-gpio"),
            board: 32,
            bcm: 12,
            cvm: String::from("GPIO07"),
            tegra_soc: String::from("GP113_PWM7"),
            pwm_chip_sysfs: Some(String::from("32e0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 43,
            name: String::from("PH.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 33,
            bcm: 13,
            cvm: String::from("GPIO13"),
            tegra_soc: String::from("GP115"),
            pwm_chip_sysfs: Some(String::from("32c0000.pwm")),
            pwm_id: Some(0),
        },
        PinDefinition {
            gpio: 53,
            name: String::from("PI.02"),
            chip_name: String::from("tegra234-gpio"),
            board: 35,
            bcm: 19,
            cvm: String::from("I2S0_FS"),
            tegra_soc: String::from("GP125"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 113,
            name: String::from("PR.05"),
            chip_name: String::from("tegra234-gpio"),
            board: 36,
            bcm: 16,
            cvm: String::from("UART1_CTS"),
            tegra_soc: String::from("GP73_UART1_CTS_N"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 124,
            name: String::from("PY.02"),
            chip_name: String::from("tegra234-gpio"),
            board: 37,
            bcm: 26,
            cvm: String::from("SPI1_MOSI"),
            tegra_soc: String::from("GP38_SPI3_MOSI"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 52,
            name: String::from("PI.01"),
            chip_name: String::from("tegra234-gpio"),
            board: 38,
            bcm: 20,
            cvm: String::from("I2S0_SDIN"),
            tegra_soc: String::from("GP124"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
        PinDefinition {
            gpio: 51,
            name: String::from("PI.00"),
            chip_name: String::from("tegra234-gpio"),
            board: 40,
            bcm: 21,
            cvm: String::from("I2S0_SDOUT"),
            tegra_soc: String::from("GP123"),
            pwm_chip_sysfs: None,
            pwm_id: None,
        },
    ];

    if model == CLARA_AGX_XAVIER {
        Ok(clara_agx_xavier_pin_defs.to_vec())
    } else if model == JETSON_NX {
        Ok(jetson_nx_pin_defs.to_vec())
    } else if model == JETSON_XAVIER {
        Ok(jetson_xavier_pin_defs.to_vec())
    } else if model == JETSON_TX2 {
        Ok(jetson_tx2_pin_defs.to_vec())
    } else if model == JETSON_TX1 {
        Ok(jetson_tx1_pin_defs.to_vec())
    } else if model == JETSON_NANO {
        Ok(jetson_nano_pin_defs.to_vec())
    } else if model == JETSON_TX2_NX {
        Ok(jetson_tx2_nx_pin_defs.to_vec())
    } else if model == JETSON_ORIN {
        Ok(jetson_orin_pin_defs.to_vec())
    } else if model == JETSON_ORIN_NX {
        Ok(jetson_orin_nx_pin_defs.to_vec())
    } else if model == JETSON_ORIN_NANO {
        Ok(jetson_nano_pin_defs.to_vec())
    } else {
        anyhow::bail!(GpioError::InvalidModel)
    }
}

fn find_pmgr_board(prefix: &str) -> Option<String> {
    let ids_path = "/proc/device-tree/chosen/plugin-manager/ids";
    let ids_path_k510 = "/proc/device-tree/chosen/ids";

    if Path::new(ids_path).exists() {
        for f in Path::new(ids_path).read_dir().unwrap() {
            let f = f.unwrap();
            let f = f.file_name().into_string().unwrap();
            if f.starts_with(prefix) {
                return Some(f);
            }
        }
    } else if Path::new(ids_path_k510).exists() {
        let mut f = File::open(ids_path_k510).unwrap();
        let mut ids = String::new();
        f.read_to_string(&mut ids).unwrap();
        for s in ids.split_whitespace() {
            if s.starts_with(prefix) {
                return Some(s.to_string());
            }
        }
    } else {
        eprintln!("WARNING: Plugin manager information missing from device tree.");
        eprintln!("WARNING: Cannot determine whether the expected Jetson board is present.");
    }

    None
}

fn warn_if_not_carrier_board(carrier_boards: &[&str]) {
    let mut found = false;
    for b in carrier_boards {
        found = find_pmgr_board(format!("{}-", b).as_str()).is_some();
        if found {
            break;
        }
    }

    if !found {
        eprintln!("WARNING: Carrier board is not from a Jetson Developer Kit.");
        eprintln!("WARNNIG: This library has not been verified with this carrier board,");
        eprintln!("WARNING: and in fact is unlikely to work correctly.");
    }
}

fn get_model() -> Result<String> {
    let compatible_path = "/proc/device-tree/compatible";

    let compats_clara_agx_xavier = ["nvidia,e3900-0000+p2888-0004"];

    let compats_nx = [
        "nvidia,p3509-0000+p3668-0000",
        "nvidia,p3509-0000+p3668-0001",
        "nvidia,p3449-0000+p3668-0000",
        "nvidia,p3449-0000+p3668-0001",
        "nvidia,p3449-0000+p3668-0003",
    ];

    let compats_xavier = [
        "nvidia,p2972-0000",
        "nvidia,p2972-0006",
        "nvidia,jetson-xavier",
        "nvidia,galen-industrial",
        "nvidia,jetson-xavier-industrial",
    ];

    let compats_tx2 = [
        "nvidia,p2771-0000",
        "nvidia,p2771-0888",
        "nvidia,p3489-0000",
        "nvidia,lightning",
        "nvidia,quill",
        "nvidia,storm",
    ];

    let compats_tx1 = ["nvidia,p2371-2180", "nvidia,jetson-cv"];

    let compats_nano = [
        "nvidia,p3450-0000",
        "nvidia,p3450-0002",
        "nvidia,jetson-nano",
    ];

    let compats_tx2_nx = ["nvidia,p3509-0000+p3636-0001"];

    let compats_jetson_orin = [
        "nvidia,p3737-0000+p3701-0000",
        "nvidia,p3737-0000+p3701-0004",
        "nvidia,p3737-0000+p3701-0008",
        "nvidia,p3737-0000+p3701-0005",
        "nvidia,p3737-0000+p3701-0001",
    ];

    let compats_jetson_orin_nx = [
        "nvidia,p3509-0000+p3767-0000",
        "nvidia,p3768-0000+p3767-0000",
        "nvidia,p3509-0000+p3767-0001",
        "nvidia,p3768-0000+p3767-0001",
    ];

    let compats_jetson_orin_nano = [
        "nvidia,p3509-0000+p3767-0003",
        "nvidia,p3768-0000+p3767-0003",
        "nvidia,p3509-0000+p3767-0004",
        "nvidia,p3768-0000+p3767-0004",
        "nvidia,p3509-0000+p3767-0005",
        "nvidia,p3768-0000+p3767-0005",
    ];

    if Path::new(compatible_path).exists() {
        let mut compats = Vec::new();
        let mut file = File::open(compatible_path).unwrap();
        let mut contents = String::new();
        file.read_to_string(&mut contents).unwrap();
        for c in contents.split('\x00') {
            compats.push(c);
        }

        fn matches(vals: &[&str], compats: &Vec<&str>) -> bool {
            for v in vals {
                if compats.contains(v) {
                    return true;
                }
            }
            return false;
        }

        if matches(&compats_clara_agx_xavier, &compats) {
            warn_if_not_carrier_board(&["3900"]);
            return Ok(String::from(CLARA_AGX_XAVIER));
        } else if matches(&compats_nx, &compats) {
            warn_if_not_carrier_board(&["3509", "3449"]);
            return Ok(String::from(JETSON_NX));
        } else if matches(&compats_xavier, &compats) {
            warn_if_not_carrier_board(&["2822"]);
            return Ok(String::from(JETSON_XAVIER));
        } else if matches(&compats_tx2, &compats) {
            warn_if_not_carrier_board(&["2597"]);
            return Ok(String::from(JETSON_TX2));
        } else if matches(&compats_tx1, &compats) {
            warn_if_not_carrier_board(&["2597"]);
            return Ok(String::from(JETSON_TX1));
        } else if matches(&compats_nano, &compats) {
            let module_id = find_pmgr_board(&"3448");
            if module_id.is_none() {
                anyhow::bail!(GpioError::ModuleRevision);
            }

            let module_id = module_id.unwrap();
            let revision = module_id.split('-').last().unwrap();
            // Revision is an ordered string, not a decimal integer
            if revision < "200" {
                anyhow::bail!(GpioError::ModuleRevision);
            }

            warn_if_not_carrier_board(&["3449", "3542"]);
            return Ok(String::from(JETSON_NANO));
        } else if matches(&compats_tx2_nx, &compats) {
            warn_if_not_carrier_board(&["3509"]);
            return Ok(String::from(JETSON_TX2_NX));
        } else if matches(&compats_jetson_orin, &compats) {
            warn_if_not_carrier_board(&["3737"]);
            return Ok(String::from(JETSON_ORIN));
        } else if matches(&compats_jetson_orin_nx, &compats) {
            warn_if_not_carrier_board(&["3509", "3768"]);
            return Ok(String::from(JETSON_ORIN_NX));
        } else if matches(&compats_jetson_orin_nano, &compats) {
            warn_if_not_carrier_board(&["3509", "3768"]);
            return Ok(String::from(JETSON_ORIN_NANO));
        } else {
            anyhow::bail!(GpioError::InvalidModel);
        }
    }

    // Get model info from the environment variables for docker containers.
    let model_name = env::var("JETSON_MODEL_NAME");
    if model_name.is_ok() {
        let model_name = model_name.unwrap();
        let model_name = model_name.trim();
        if JETSON_MODELS.contains(&model_name) {
            return Ok(String::from(model_name));
        } else {
            eprintln!(
                "Environment variable 'JETSON_MODEL_NAME={}' is invalid.",
                model_name
            );
        }
    }

    anyhow::bail!(GpioError::InvalidModel);
}

fn get_jetson_info(model: &str) -> Result<JetsonInfo, anyhow::Error> {
    let pin_defs = get_pin_defs(model)?;

    if model == CLARA_AGX_XAVIER {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("16384M"),
            revision: String::from("Unknown"),
            ttype: String::from("CLARA_AGX_XAVIER"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM Carmel"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_NX {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("16384M, 8192M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson NX"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM Carmel"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_XAVIER {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("65536M, 32768M, 16384M, 8192M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson Xavier"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM Carmel"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_TX2 {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("8192M, 4096M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson TX2"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM A57 + Denver"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_TX1 {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("4096M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson TX1"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM A57"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_NANO {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("4096M, 2048M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson Nano"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM A57"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_TX2_NX {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("4096M"),
            revision: String::from("Unknown"),
            ttype: String::from("Jetson TX2 NX"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("ARM A57 + Denver"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_ORIN {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("32768M, 65536M"),
            revision: String::from("Unknown"),
            ttype: String::from("JETSON_ORIN"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("A78AE"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_ORIN_NX {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("32768M, 65536M"),
            revision: String::from("Unknown"),
            ttype: String::from("JETSON_ORIN_NX"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("A78AE"),
        };
        return Ok(jetson_info);
    } else if model == JETSON_ORIN_NANO {
        let jetson_info = JetsonInfo {
            pin_defs,
            p1_revision: 1,
            ram: String::from("32768M, 65536M"),
            revision: String::from("Unknown"),
            ttype: String::from("JETSON_ORIN_NANO"),
            manufacturer: String::from("NVIDIA"),
            processor: String::from("A78AE"),
        };
        return Ok(jetson_info);
    }

    anyhow::bail!(GpioError::InvalidModel);
}

pub(crate) fn get_data() -> (
    String,
    JetsonInfo,
    HashMap<Mode, HashMap<u32, ChannelInfo>>,
) {
    let model = get_model().unwrap();

    let pin_defs: Vec<PinDefinition> = get_pin_defs(model.as_str()).unwrap();
    let jetson_info: JetsonInfo = get_jetson_info(model.as_str()).unwrap();

    let mut pwm_dirs: HashMap<String, String> = HashMap::new();

    let sysfs_prefixes = ["/sys/devices/", "/sys/devices/platform/", "/sys/bus/platform/devices/"];

    let mut pwm_chip_names: Vec<String> = Vec::new();
    for pin_def in pin_defs.iter() {
        if pin_def.pwm_chip_sysfs.is_some()
            && !pwm_chip_names.contains(&pin_def.pwm_chip_sysfs.as_ref().unwrap())
            && !pin_def.pwm_chip_sysfs.as_ref().unwrap().is_empty()
        {
            pwm_chip_names.push(pin_def.pwm_chip_sysfs.as_ref().unwrap().clone());
        }
    }

    for pwm_chip_name in pwm_chip_names.iter() {
        let mut pwm_chip_dir: String = String::from("");
        for sysfs_prefix in sysfs_prefixes.iter() {
            let d = format!("{}{}", sysfs_prefix, pwm_chip_name);
            if Path::new(&d).exists() {
                pwm_chip_dir = d;
                break;
            }
        }

        // Some PWM controllers aren't enabled in all versions of the DT. In
        // this case, just hide the PWM function on this pin, but let all other
        // aspects of the library continue to work.
        if pwm_chip_dir == "" {
            continue;
        }

        let pwm_chip_pwm_dir = pwm_chip_dir + "/pwm";
        if !Path::new(&pwm_chip_pwm_dir).exists() {
            continue;
        }

        for entry in fs::read_dir(&pwm_chip_pwm_dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let file_name = path.file_name().unwrap().to_str().unwrap();
            if !file_name.starts_with("pwmchip") {
                continue;
            }

            let pwm_chip_pwm_pwmchipn_dir = format!("{}/{}", pwm_chip_pwm_dir, file_name);
            pwm_dirs.insert(pwm_chip_name.clone(), pwm_chip_pwm_pwmchipn_dir.clone());

            break;
        }
    }

    // Create a hashmap of channel info, mapping each GPIO pin to a ChannelInfo struct.
    let mut board_data: HashMap<u32, ChannelInfo> = HashMap::new();
    let mut bcm_data: HashMap<u32, ChannelInfo> = HashMap::new();
    for pin_def in pin_defs.iter() {
        let mut pwm_chip_dir: Option<String> = None;
        if pin_def.pwm_chip_sysfs.is_some() {
            let pwm_chip_sysfs = pin_def.pwm_chip_sysfs.as_ref().unwrap();
            pwm_chip_dir = pwm_dirs.get(pwm_chip_sysfs).cloned();
        }

        let channel_board = ChannelInfo::new(
            pin_def.board.clone(),
            pin_def.gpio.clone(),
            pin_def.name.clone(),
            pin_def.chip_name.clone(),
            pwm_chip_dir.clone(),
            pin_def.pwm_id.clone(),
        );

        let channel_bcm = ChannelInfo::new(
            pin_def.bcm.clone(),
            pin_def.gpio.clone(),
            pin_def.name.clone(),
            pin_def.chip_name.clone(),
            pwm_chip_dir.clone(),
            pin_def.pwm_id.clone(),
        );

        board_data.insert(channel_board.channel, channel_board);
        bcm_data.insert(channel_bcm.channel, channel_bcm);
    }

    let mut channel_data: HashMap<Mode, HashMap<u32, ChannelInfo>> = HashMap::new();
    channel_data.insert(Mode::BOARD, board_data);
    channel_data.insert(Mode::BCM, bcm_data);

    (model, jetson_info, channel_data)
}
