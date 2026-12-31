//! Register addresses and bits, from SLUSBK2I section 8.5.

pub const SYS_STAT: u8 = 0x00;
pub const CELLBAL1: u8 = 0x01;
pub const SYS_CTRL1: u8 = 0x04;
pub const SYS_CTRL2: u8 = 0x05;
pub const CC_CFG: u8 = 0x0B;
pub const VC1_HI: u8 = 0x0C;
pub const BAT_HI: u8 = 0x2A;
pub const TS1_HI: u8 = 0x2C;
pub const TS2_HI: u8 = 0x2E;
pub const TS3_HI: u8 = 0x30;
pub const CC_HI: u8 = 0x32;
pub const ADCGAIN1: u8 = 0x50;
pub const ADCGAIN2: u8 = 0x59;

pub const SYS_STAT_CC_READY: u8 = 1 << 7;

pub const SYS_CTRL1_ADC_EN: u8 = 1 << 4;
pub const SYS_CTRL1_TEMP_SEL: u8 = 1 << 3;
pub const SYS_CTRL1_SHUT_A: u8 = 1 << 1;
pub const SYS_CTRL1_SHUT_B: u8 = 1 << 0;

pub const SYS_CTRL2_CC_EN: u8 = 1 << 6;
pub const SYS_CTRL2_DSG_ON: u8 = 1 << 1;
pub const SYS_CTRL2_CHG_ON: u8 = 1 << 0;

pub const PROTECT1_RSNS: u8 = 1 << 7;

/// The value the datasheet requires in CC_CFG. The register resets to zero, so
/// it also tells whether the AFE was configured since it booted.
pub const CC_CFG_REQUIRED: u8 = 0x19;
pub const CC_CFG_MASK: u8 = 0x3F;
