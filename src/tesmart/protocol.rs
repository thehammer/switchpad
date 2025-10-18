/// TESmart protocol implementation
/// Based on TESmart API documentation: https://support.tesmart.com/hc/en-us/article_attachments/27716770201369
///
/// Message Format:
/// [PREFIX] [COMMAND] [SUFFIX]
/// PREFIX: 0xAA 0xBB 0x03
/// SUFFIX: 0xEE

const PREFIX: [u8; 3] = [0xAA, 0xBB, 0x03];
const SUFFIX: u8 = 0xEE;

#[derive(Debug, Clone)]
pub enum Command {
    /// Switch to specific input (1-16)
    SwitchInput(u8),
    /// Query the currently active input
    QueryActive,
    /// Set buzzer state (on/off)
    SetBuzzer(bool),
    /// Query buzzer state
    QueryBuzzer,
}

#[derive(Debug, Clone)]
pub enum Response {
    /// Current active input (1-16)
    ActiveInput(u8),
    /// Buzzer state
    BuzzerState(bool),
    /// Command acknowledged
    Ack,
    /// Error or unknown response
    Error(String),
}

impl Command {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = PREFIX.to_vec();

        match self {
            Command::SwitchInput(input) => {
                if *input < 1 || *input > 16 {
                    panic!("Invalid input: {} (must be 1-16)", input);
                }
                bytes.push(0x01);
                bytes.push(*input);
            }
            Command::QueryActive => {
                bytes.push(0x10);
                bytes.push(0x00);
            }
            Command::SetBuzzer(enabled) => {
                bytes.push(0x02);
                bytes.push(if *enabled { 0x01 } else { 0x00 });
            }
            Command::QueryBuzzer => {
                bytes.push(0x11);
                bytes.push(0x00);
            }
        }

        bytes.push(SUFFIX);
        bytes
    }
}

impl Response {
    /// Parse a response from the switch. For query responses, you should use
    /// `from_bytes_with_command` to help interpret the data correctly.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        // Basic validation
        if bytes.len() < 3 {
            return Response::Error("Response too short".to_string());
        }

        // Check if this is just the prefix (sometimes sent separately)
        if bytes.len() == 3 && &bytes[0..3] == PREFIX.as_slice() {
            // This is just a prefix, treat as acknowledgment
            return Response::Ack;
        }

        // Check for proper prefix
        if &bytes[0..3] != PREFIX.as_slice() {
            return Response::Error("Invalid prefix".to_string());
        }

        // TESmart sends responses in format: [PREFIX][COMMAND_TYPE][DATA]
        // The suffix (0xEE) is NOT always present in responses
        // Minimum valid response is PREFIX + command type + 1 byte data = 5 bytes

        if bytes.len() < 4 {
            // Just prefix + maybe 1 byte, treat as Ack
            return Response::Ack;
        }

        // Parse command type (byte 3, right after prefix)
        let command_type = bytes[3];

        match command_type {
            0x10 => {
                // Active input response: PREFIX + 0x10 + INPUT_NUMBER
                if bytes.len() >= 5 {
                    let input = bytes[4];
                    if input >= 1 && input <= 16 {
                        Response::ActiveInput(input)
                    } else {
                        Response::Error(format!("Invalid input in response: {}", input))
                    }
                } else {
                    Response::Error("Active input response too short".to_string())
                }
            }
            0x11 => {
                // Buzzer state response: PREFIX + 0x11 + STATE
                if bytes.len() >= 5 {
                    Response::BuzzerState(bytes[4] == 0x01)
                } else {
                    Response::Error("Buzzer state response too short".to_string())
                }
            }
            0x01 | 0x02 => {
                // Command acknowledgment
                Response::Ack
            }
            _ => {
                // For responses from switch commands (not queries), the response is often
                // just PREFIX + data byte(s), treat as acknowledgment
                Response::Ack
            }
        }
    }

    /// Parse a response with knowledge of what command was sent.
    /// This is needed because TESmart switches don't include the command type in responses.
    ///
    /// Response format from TESmart:
    /// - Packet 1: [0xAA, 0xBB, 0x03, 0x11] (response prefix - 4 bytes)
    /// - Packet 2: [DATA] (the actual data byte)
    /// When combined: [0xAA, 0xBB, 0x03, 0x11, DATA]
    pub fn from_bytes_with_command(bytes: &[u8], command: &Command) -> Self {
        // Basic validation
        if bytes.len() < 3 {
            return Response::Error("Response too short".to_string());
        }

        // Check if this is just the prefix (acknowledgment)
        if bytes.len() <= 4 && &bytes[0..3] == PREFIX.as_slice() {
            return Response::Ack;
        }

        // Check for proper prefix
        if &bytes[0..3] != PREFIX.as_slice() {
            return Response::Error("Invalid prefix".to_string());
        }

        // Check for response prefix (PREFIX + 0x11)
        const RESPONSE_PREFIX: [u8; 4] = [0xAA, 0xBB, 0x03, 0x11];
        let has_response_prefix = bytes.len() >= 4 && &bytes[0..4] == RESPONSE_PREFIX.as_slice();

        // For query commands, expect data after the response prefix
        match command {
            Command::QueryActive => {
                // Response format: [0xAA, 0xBB, 0x03, 0x11] [INPUT_NUMBER]
                // Input number is 0-based in response, we convert to 1-based
                if has_response_prefix && bytes.len() >= 5 {
                    let input = bytes[4] + 1; // Byte 4 is the data, convert from 0-based to 1-based
                    if input >= 1 && input <= 16 {
                        Response::ActiveInput(input)
                    } else {
                        Response::Error(format!("Invalid input in response: {} (raw: {})", input, bytes[4]))
                    }
                } else if !has_response_prefix && bytes.len() >= 4 {
                    // Fallback: if no 0x11 in response prefix, data is at byte 3
                    let input = bytes[3] + 1;
                    if input >= 1 && input <= 16 {
                        Response::ActiveInput(input)
                    } else {
                        Response::Error(format!("Invalid input in response: {} (raw: {})", input, bytes[3]))
                    }
                } else {
                    Response::Error(format!("Active input response too short: {} bytes", bytes.len()))
                }
            }
            Command::QueryBuzzer => {
                // Response format: [0xAA, 0xBB, 0x03, 0x11] [STATE]
                if has_response_prefix && bytes.len() >= 5 {
                    Response::BuzzerState(bytes[4] == 0x01)
                } else if !has_response_prefix && bytes.len() >= 4 {
                    Response::BuzzerState(bytes[3] == 0x01)
                } else {
                    Response::Error("Buzzer state response too short".to_string())
                }
            }
            Command::SwitchInput(_) | Command::SetBuzzer(_) => {
                // Set/switch commands just get acknowledgment
                Response::Ack
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_switch_input_command() {
        let cmd = Command::SwitchInput(5);
        let bytes = cmd.to_bytes();
        assert_eq!(bytes, vec![0xAA, 0xBB, 0x03, 0x01, 0x05, 0xEE]);
    }

    #[test]
    fn test_query_active_command() {
        let cmd = Command::QueryActive;
        let bytes = cmd.to_bytes();
        assert_eq!(bytes, vec![0xAA, 0xBB, 0x03, 0x10, 0x00, 0xEE]);
    }

    #[test]
    fn test_parse_active_input_response() {
        let bytes = vec![0xAA, 0xBB, 0x03, 0x10, 0x08, 0xEE];
        let response = Response::from_bytes(&bytes);

        match response {
            Response::ActiveInput(8) => (),
            _ => panic!("Expected ActiveInput(8), got {:?}", response),
        }
    }

    #[test]
    fn test_set_buzzer_command() {
        let cmd = Command::SetBuzzer(true);
        let bytes = cmd.to_bytes();
        assert_eq!(bytes, vec![0xAA, 0xBB, 0x03, 0x02, 0x01, 0xEE]);

        let cmd = Command::SetBuzzer(false);
        let bytes = cmd.to_bytes();
        assert_eq!(bytes, vec![0xAA, 0xBB, 0x03, 0x02, 0x00, 0xEE]);
    }

    #[test]
    fn test_parse_prefix_only_response() {
        // Sometimes the switch sends just the prefix as acknowledgment
        let bytes = vec![0xAA, 0xBB, 0x03];
        let response = Response::from_bytes(&bytes);

        match response {
            Response::Ack => (),
            _ => panic!("Expected Ack for prefix-only response, got {:?}", response),
        }
    }

    #[test]
    fn test_parse_short_response() {
        // Test 4-byte response (prefix + 1 byte)
        let bytes = vec![0xAA, 0xBB, 0x03, 0x01];
        let response = Response::from_bytes(&bytes);

        match response {
            Response::Ack => (),
            _ => panic!("Expected Ack for short response, got {:?}", response),
        }
    }

    #[test]
    fn test_parse_active_input_with_command() {
        // TESmart sends: [0xAA, 0xBB, 0x03, 0x11] [INPUT_NUMBER_0_BASED]
        // For input 6 (0-based = 5)
        let bytes = vec![0xAA, 0xBB, 0x03, 0x11, 0x05];
        let command = Command::QueryActive;
        let response = Response::from_bytes_with_command(&bytes, &command);

        match response {
            Response::ActiveInput(6) => (), // Should convert 0-based 5 to 1-based 6
            _ => panic!("Expected ActiveInput(6), got {:?}", response),
        }
    }

    #[test]
    fn test_parse_switch_response_with_command() {
        // Switch commands get Ack responses
        let bytes = vec![0xAA, 0xBB, 0x03];
        let command = Command::SwitchInput(6);
        let response = Response::from_bytes_with_command(&bytes, &command);

        match response {
            Response::Ack => (),
            _ => panic!("Expected Ack for switch command, got {:?}", response),
        }
    }
}
