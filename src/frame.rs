//! I2C payloads, with the CRC byte that CRC-enabled parts interleave after
//! every data byte (SLUSBK2I section 8.3.1.4).

/// The largest block transferred: 15 cell inputs of two bytes each.
pub const MAX_DATA: usize = 30;
/// Room for the largest block with a CRC after every byte.
pub const MAX_READ_FRAME: usize = 2 * MAX_DATA;
/// The largest block written is the configuration block, plus its address.
pub const MAX_WRITE_DATA: usize = 8;
pub const MAX_WRITE_FRAME: usize = 1 + 2 * MAX_WRITE_DATA;

pub struct CrcMismatch;

/// CRC-8 with polynomial x^8 + x^2 + x + 1 and initial value 0.
pub fn crc8(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Builds the bytes that follow the slave address in a write transaction.
pub fn encode_write(
    address: u8,
    crc: bool,
    register: u8,
    data: &[u8],
) -> ([u8; MAX_WRITE_FRAME], usize) {
    let mut frame = [0; MAX_WRITE_FRAME];
    frame[0] = register;
    let mut len = 1;
    for (i, &byte) in data.iter().enumerate() {
        frame[len] = byte;
        len += 1;
        if crc {
            frame[len] = if i == 0 {
                crc8(&[address << 1, register, byte])
            } else {
                crc8(&[byte])
            };
            len += 1;
        }
    }
    (frame, len)
}

/// The number of bytes to clock in to read `data_len` registers.
pub const fn read_frame_len(crc: bool, data_len: usize) -> usize {
    if crc { 2 * data_len } else { data_len }
}

/// Checks a received frame and copies its data to `data`. On a mismatch `data`
/// may hold some of the bytes, so callers must discard it.
pub fn decode_read(
    address: u8,
    crc: bool,
    frame: &[u8],
    data: &mut [u8],
) -> Result<(), CrcMismatch> {
    if !crc {
        data.copy_from_slice(frame);
        return Ok(());
    }
    for (i, (pair, out)) in frame.chunks_exact(2).zip(data).enumerate() {
        let expected = if i == 0 {
            crc8(&[(address << 1) | 1, pair[0]])
        } else {
            crc8(&[pair[0]])
        };
        if expected != pair[1] {
            return Err(CrcMismatch);
        }
        *out = pair[0];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_known_vectors() {
        assert_eq!(crc8(&[0x00]), 0x00);
        assert_eq!(crc8(&[0x01]), 0x07);
        assert_eq!(crc8(&[0x01, 0x02]), 0x1B);
        // The CRC-8/SMBUS check value.
        assert_eq!(crc8(b"123456789"), 0xF4);
    }

    #[test]
    fn write_without_crc_is_register_then_data() {
        let (frame, len) = encode_write(0x18, false, 0x06, &[0x8B, 0x5B]);
        assert_eq!(&frame[..len], &[0x06, 0x8B, 0x5B]);
    }

    #[test]
    fn first_write_crc_covers_address_and_register() {
        let (frame, len) = encode_write(0x08, true, 0x06, &[0x8B, 0x5B]);
        assert_eq!(
            &frame[..len],
            &[0x06, 0x8B, crc8(&[0x10, 0x06, 0x8B]), 0x5B, crc8(&[0x5B])]
        );
    }

    #[test]
    fn first_read_crc_covers_read_address() {
        let frame = [0xAA, crc8(&[0x11, 0xAA]), 0x55, crc8(&[0x55])];
        let mut data = [0; 2];
        assert!(decode_read(0x08, true, &frame, &mut data).is_ok());
        assert_eq!(data, [0xAA, 0x55]);
    }

    #[test]
    fn every_corrupted_bit_is_detected() {
        let frame = [0xAA, crc8(&[0x11, 0xAA]), 0x55, crc8(&[0x55])];
        for bit in 0..32 {
            let mut corrupted = frame;
            corrupted[bit / 8] ^= 1 << (bit % 8);
            assert!(decode_read(0x08, true, &corrupted, &mut [0; 2]).is_err());
        }
    }
}
