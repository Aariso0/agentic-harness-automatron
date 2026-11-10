use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::thread;
use std::path::Path;
use std::sync::mpsc::{self, Sender};

const VDEV_BINARY_PATH: &str = "./vdev";
const SOCKET_BIND: &str = "127.0.0.1:8888";

struct CommandRequest {
    action: String,
    args: Vec<String>,
    response_tx: Sender<bool>,
}

fn handle_client(mut stream: TcpStream, tx: Sender<CommandRequest>) {
    let mut buffer = [0; 1024];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(n) => n,
        Err(_) => {
            let _ = stream.write_all(b"ERR\n");
            return;
        }
    };

    let raw_data = String::from_utf8_lossy(&buffer[..bytes_read]);
    let raw_data = raw_data.trim();

    if raw_data.is_empty() {
        let _ = stream.write_all(b"ERR\n");
        return;
    }

    // Valid zero-arg macros
    let valid_zero_arg = ["press_ctrl_alt_t", "press_ctrl_n", "press_ctrl_s", "press_ctrl_shift_p"];

    let (action, args_str) = if raw_data.contains(':') {
        let parts: Vec<&str> = raw_data.splitn(2, ':').collect();
        (parts[0].trim(), parts[1].trim())
    } else if valid_zero_arg.contains(&raw_data) {
        (raw_data, "")
    } else {
        let _ = stream.write_all(b"ERR\n");
        return;
    };

    // Action Whitelist
    let allowed_actions = [
        "move", "rel", "click", "type", "key", "combo3", "delay",
        "press_ctrl_alt_t", "press_ctrl_n", "press_ctrl_s", "press_ctrl_shift_p"
    ];

    if !allowed_actions.contains(&action) {
        let _ = stream.write_all(b"ERR\n");
        return;
    }

    // Parse arguments & security filter
    let mut args: Vec<String> = Vec::new();
    if !args_str.is_empty() {
        for arg in args_str.split(',') {
            let trimmed = arg.trim();
            if trimmed.chars().any(|c| ";&|<>`$\n\r".contains(c)) {
                let _ = stream.write_all(b"ERR\n");
                return;
            }
            if trimmed.to_lowercase().contains("rm -rf") || trimmed.to_lowercase().contains("cat /etc") {
                let _ = stream.write_all(b"ERR\n");
                return;
            }
            args.push(trimmed.to_string());
        }
    }

    // Create a oneshot channel for receiving the execution result from the worker thread
    let (resp_tx, resp_rx) = mpsc::channel();

    let req = CommandRequest {
        action: action.to_string(),
        args,
        response_tx: resp_tx,
    };

    if tx.send(req).is_err() {
        let _ = stream.write_all(b"ERR\n");
        return;
    }

    // Await execution result from the dedicated worker thread
    let success = match resp_rx.recv() {
        Ok(res) => res,
        Err(_) => false,
    };

    let response = if success { b"ACK\n" } else { b"ERR\n" };
    let _ = stream.write_all(response);
}

fn main() {
    if !Path::new(VDEV_BINARY_PATH).exists() {
        eprintln!("Error: vdev binary not found at {}", VDEV_BINARY_PATH);
        std::process::exit(1);
    }

    let listener = TcpListener::bind(SOCKET_BIND).expect("Failed to bind TCP listener");
    println!("🦀 High-Performance Queued Rust RMCP Socket Bridge active on {}", SOCKET_BIND);

    // Create MPSC channel for serializing kernel device calls safely and efficiently
    let (tx, rx) = mpsc::channel::<CommandRequest>();

    // Spawn dedicated kernel driver worker thread
    thread::spawn(move || {
        while let Ok(req) = rx.recv() {
            let success = match Command::new(VDEV_BINARY_PATH)
                .arg(&req.action)
                .args(&req.args)
                .status()
            {
                Ok(status) => status.success(),
                Err(_) => false,
            };
            let _ = req.response_tx.send(success);
        }
    });

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let tx_clone = tx.clone();
                thread::spawn(move || {
                    handle_client(stream, tx_clone);
                });
            }
            Err(e) => {
                eprintln!("Connection failed: {}", e);
            }
        }
    }
}