fn modbus_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;

    for &byte in data {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            let last_bit_is_one = crc & 1 != 0;
            crc >>= 1;
            if last_bit_is_one {
                crc ^= 0xA001;
            }
        }
    }
    crc
}

fn build_modbus_read_request(
    slave_id: u8,
    register: u16,
    quantity: u16,
) -> Vec<u8> {
    let mut request: Vec<u8> = vec![];
    const FUNC_CODE: u8 = 0x03;

    request.push(slave_id);
    request.push(FUNC_CODE);
    let register_vec = register.to_be_bytes();
    request.extend_from_slice(&register_vec);
    let quantity_vec = quantity.to_be_bytes();
    request.extend_from_slice(&quantity_vec);
    
    let crc = modbus_crc16(&request);
    let crc_le = crc.to_le_bytes();
    request.extend_from_slice(&crc_le);

    request
}

fn build_solarman_payload(modbus_request: &[u8]) -> Vec<u8> {
    let mut payload: Vec<u8> = vec![];

    payload.push(0x02);
    for _ in 0..14 {
        payload.push(0x00);
    }
    payload.extend_from_slice(modbus_request);
    payload
}

fn build_solarman_frame(
    logger_serial: u32,
    sequence: u16,
    payload: &[u8],
) -> Vec<u8> {
    let mut head: Vec<u8> = vec![];

    //init frame
    head.push(0xA5);

    //payload len
    let lenght = u16::try_from(payload.len()).expect("payload length exceeds u16");
    head.extend_from_slice(&lenght.to_le_bytes());

    //control code to read
    head.push(0x10);
    head.push(0x45);

    //sequeznce reference
    head.extend_from_slice(&sequence.to_le_bytes());

    //logger sn
    head.extend_from_slice(&logger_serial.to_le_bytes());

    //add the payload next to the request
    head.extend_from_slice(payload);

    //checksum
    head.push(solarman_checksum(&head));

    head.push(0x15);

    head
}

fn solarman_checksum(frame: &[u8]) -> u8 {
    let mut checksum: u8 = 0;

    for i in 1..frame.len() {
        checksum = checksum.wrapping_add(frame[i]);
    }
    checksum
}

pub fn build_read_frame(
    logger_serial: u32,
    sequence: u16,
    register: u16,
    quantity: u16,
) -> Vec<u8> {
    let modbus_request = build_modbus_read_request(1, register, quantity);

    let payload = &build_solarman_payload(&modbus_request);

    let frame = build_solarman_frame(logger_serial, sequence, payload);

    frame
}

fn expected_solarman_frame_len(received: &[u8]) -> Option<usize>
{
    if received.len() < 3 {
        return None;
    }

    let payload_len: u16 = u16::from_le_bytes([received[1], received[2]]);
    let res: usize = usize::from(payload_len) + 11 + 2;
    Some(res)
}

fn validate_response(
    frame: &[u8],
    expected_logger_serial: u32,
    expected_sequence: u16
) -> Result<(), String>
{
    let Some(expected_frame_size) = expected_solarman_frame_len(frame) else {
        return Err("Not enough elements".to_string());
    };
    let frame_size = frame.len();

    if frame_size != expected_frame_size {
        return Err("Expected size and real size mismatch".to_string());
    }
    
    if frame[0] != 0xA5 {
        return Err("Wrong first byte".to_string());
    }
    
    if frame[frame_size - 1] != 0x15 {
        return Err("Wrong last byte".to_string());
    }

    if solarman_checksum(&frame[..frame_size - 2]) != frame[frame_size - 2] {
        return Err("Wrong checksum V5 solarman".to_string());
    }

    if frame[3..5] != [0x10, 0x15] {
        return Err("Wrong response code".to_string());
    }

    if frame[7..11] != expected_logger_serial.to_le_bytes() {
        return Err("Serial number mismatch".to_string());
    }

    if frame[5] != expected_sequence.to_le_bytes()[0] {
        return Err("Beginning of the sequence mismatch the actual sequence".to_string());
    }

    Ok(())
}

#[test]
fn crc_matches_real_solarman_request() {
    let request = [0x01, 0x03, 0x04, 0x04, 0x00, 0x01];

    let crc = modbus_crc16(&request);

    assert_eq!(crc, 0xFBC4);
}

#[test]
fn modbus_request_match () {
    let request = build_modbus_read_request(1, 0x0404, 1);

    assert_eq!(request, [0x01, 0x03, 0x04, 0x04, 0x00, 0x01, 0xC4, 0xFB]);
}

#[test]
fn solarman_payload_wraps_modbus_request() {
    let modbus_request = build_modbus_read_request(1, 0x0404, 1);
    let payload = build_solarman_payload(&modbus_request);

    assert_eq!(payload.len(), 23);
    assert_eq!(payload[0], 0x02);
    assert!(payload[1..15].iter().all(|&byte| byte == 0));
    assert_eq!(&payload[15..], modbus_request.as_slice());
}

#[test]
fn solarman_frame_has_expected_header() {
    let modbus_request = build_modbus_read_request(1, 0x0404, 1);
    let payload = build_solarman_payload(&modbus_request);
    let frame = build_solarman_frame(0x01020304, 1, &payload);

    assert_eq!(frame.len(), 36);
    assert_eq!(&frame[..11], [
        0xA5, 0x17, 0x00, 0x10, 0x45, 0x01, 0x00, 0x04, 0x03, 0x02, 0x01,
    ]);
    assert_eq!(&frame[11..34], payload.as_slice());
}

#[test]
fn solarman_checksum_matches_reference_frame() {
    let modbus_request = build_modbus_read_request(1, 0x0404, 1);
    let payload = build_solarman_payload(&modbus_request);
    let frame = build_solarman_frame(0x01020304, 1, &payload);

    assert_eq!(solarman_checksum(&frame[..34]), 0x45);
}

#[test]
fn solarman_frame_has_checksum_and_end_marker() {
    let modbus_request = build_modbus_read_request(1, 0x0404, 1);
    let payload = build_solarman_payload(&modbus_request);
    let frame = build_solarman_frame(0x01020304, 1, &payload);

    assert_eq!(frame[34], 0x45);
    assert_eq!(frame[35], 0x15);
}

#[test]
fn public_read_frame_remains_read_only() {
    let frame = build_read_frame(0x01020304, 1, 0x0404, 1);

    assert_eq!(frame.len(), 36);
    assert_eq!(frame[0], 0xA5);
    assert_eq!(frame[26], 0x01);
    assert_eq!(frame[27], 0x03);
    assert_eq!(&frame[28..30], [0x04, 0x04]);
    assert_eq!(frame.last(), Some(&0x15));
}

#[test]
fn expected_solarman_frame_len_handles_short_and_valid_headers() {
    assert_eq!(expected_solarman_frame_len(&[]), None);
    assert_eq!(expected_solarman_frame_len(&[0xA5]), None);
    assert_eq!(expected_solarman_frame_len(&[0xA5, 0x15]), None);
    assert_eq!(expected_solarman_frame_len(&[0xA5, 0x15, 0x00]), Some(34));
    assert_eq!(expected_solarman_frame_len(&[0xA5, 0x17, 0x00]), Some(36));

    let full_frame = build_read_frame(0x01020304, 1, 0x0404, 1);
    assert_eq!(expected_solarman_frame_len(&full_frame), Some(36));
}

#[cfg(test)]
fn sample_valid_response(logger_serial: u32, sequence: [u8; 2]) -> Vec<u8> {
    // 14 bytes of Solarman response metadata + 7 bytes of Modbus response (01 03 02 00 02 39 85) = 21 bytes payload
    let mut payload = vec![0x02, 0x01];
    payload.extend_from_slice(&[0x00; 12]);
    payload.extend_from_slice(&[0x01, 0x03, 0x02, 0x00, 0x02, 0x39, 0x85]);

    let mut frame = Vec::new();
    frame.push(0xA5);
    frame.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    frame.extend_from_slice(&[0x10, 0x15]);
    frame.extend_from_slice(&sequence);
    frame.extend_from_slice(&logger_serial.to_le_bytes());
    frame.extend_from_slice(&payload);
    frame.push(solarman_checksum(&frame));
    frame.push(0x15);
    frame
}

#[cfg(test)]
fn recompute_checksum(frame: &mut [u8]) {
    let len = frame.len();
    frame[len - 2] = solarman_checksum(&frame[..len - 2]);
}

#[test]
fn validate_response_accepts_valid_frame_even_when_second_sequence_byte_differs() {
    let frame = sample_valid_response(0x01020304, [0x01, 0x99]);

    assert_eq!(validate_response(&frame, 0x01020304, 0x0001), Ok(()));
}

#[test]
fn validate_response_rejects_short_frame() {
    assert!(validate_response(&[], 0x01020304, 1).is_err());
    assert!(validate_response(&[0xA5, 0x15], 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_start_byte() {
    let mut frame = sample_valid_response(0x01020304, [0x01, 0x00]);
    frame[0] = 0xAA;

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_mismatched_length() {
    let mut frame = sample_valid_response(0x01020304, [0x01, 0x00]);
    frame.pop();

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_end_marker() {
    let mut frame = sample_valid_response(0x01020304, [0x01, 0x00]);
    let last = frame.len() - 1;
    frame[last] = 0x16;

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_checksum() {
    let mut frame = sample_valid_response(0x01020304, [0x01, 0x00]);
    let checksum_idx = frame.len() - 2;
    frame[checksum_idx] ^= 0xFF;

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_response_code() {
    let mut frame = sample_valid_response(0x01020304, [0x01, 0x00]);
    frame[3] = 0x10;
    frame[4] = 0x45;
    recompute_checksum(&mut frame);

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_logger_serial() {
    let frame = sample_valid_response(0x09080706, [0x01, 0x00]);

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}

#[test]
fn validate_response_rejects_wrong_sequence() {
    let frame = sample_valid_response(0x01020304, [0x02, 0x00]);

    assert!(validate_response(&frame, 0x01020304, 1).is_err());
}
