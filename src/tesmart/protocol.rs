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

        // For very short responses (like just prefix + maybe one byte), treat as Ack
        if bytes.len() < 5 {
            return Response::Ack;
        }

        // Check suffix if we have enough bytes
        if bytes[bytes.len() - 1] != SUFFIX {
            return Response::Error(format!("Invalid suffix: expected 0x{:02X}, got 0x{:02X}", SUFFIX, bytes[bytes.len() - 1]));
        }

        // Parse command type
        match bytes[3] {
            0x10 => {
                // Active input response
                let input = bytes[4];
                if input >= 1 && input <= 16 {
                    Response::ActiveInput(input)
                } else {
                    Response::Error(format!("Invalid input in response: {}", input))
                }
            }
            0x11 => {
                // Buzzer state response
                Response::BuzzerState(bytes[4] == 0x01)
            }
            0x01 | 0x02 => {
                // Command acknowledgment
                Response::Ack
            }
            _ => {
                // Unknown command type, but if we got here it has valid prefix/suffix
                // Treat as acknowledgment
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
}
