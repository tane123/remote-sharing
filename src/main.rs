use core_graphics::display::CGDisplayShowCursor;
use scrap::{Capturer, Display};
use serde_json::json;
use std::io::ErrorKind::WouldBlock;
use std::thread;
use tokio::sync::broadcast;
use websocket::sync::Server;
use websocket::OwnedMessage;

#[derive(Debug, Clone)]
enum Message {
    Setup { width: usize, height: usize },
    Frame(Vec<u8>),
}

fn start_capture_thread(
    frame_sender: broadcast::Sender<Message>,
    width: usize,
    height: usize,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let display = Display::all()
            .unwrap()
            .into_iter()
            .last()
            .expect("Failed to get primary display");
        let mut capturer = Capturer::new(display).expect("Failed to initialize screen capturer");

        loop {
            match capturer.frame() {
                Ok(frame) => {
                    // Convert BGR to RGB
                    let mut rgb_frame = Vec::with_capacity(width * height * 4);
                    let stride = frame.len() / height;

                    for row in frame.chunks(stride).take(height) {
                        for pixel in row.chunks(4).take(width) {
                            // BGRA to RGBA conversion
                            rgb_frame.push(pixel[2]); // R (from B)
                            rgb_frame.push(pixel[1]); // G
                            rgb_frame.push(pixel[0]); // B (from R)
                            rgb_frame.push(pixel[3]); // A
                        }
                    }

                    // Send the RGB frame
                    if frame_sender.send(Message::Frame(rgb_frame)).is_err() {}
                }
                Err(ref e) if e.kind() == WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(1));
                }
                Err(e) => {
                    eprintln!("Error capturing frame: {}", e);
                    break;
                }
            }
        }
    })
}

fn handle_client(
    mut client: websocket::sync::Client<std::net::TcpStream>,
    mut frame_receiver: broadcast::Receiver<Message>,
    width: usize,
    height: usize,
) {
    let ip = client.peer_addr().expect("Failed to get peer address");
    println!("Connection from {}", ip);

    // Send setup information
    let setup = json!({
        "type": "setup",
        "width": width,
        "height": height
    })
    .to_string();

    if client.send_message(&OwnedMessage::Text(setup)).is_err() {
        println!("Failed to send setup info to {}", ip);
        return;
    }

    while let Ok(message) = frame_receiver.blocking_recv() {
        match message {
            Message::Frame(frame) => {
                if client.send_message(&OwnedMessage::Binary(frame)).is_err() {
                    println!("Client disconnected: {}", ip);
                    break;
                }
            }
            Message::Setup { .. } => {} // Ignore setup messages in the broadcast
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        CGDisplayShowCursor(2);
    }

    let display = Display::all()
        .unwrap()
        .into_iter()
        .last()
        .expect("Failed to get primary display");
    let width = display.width();
    let height = display.height();

    println!("Capturing display at {}x{}", width, height);

    // Create a broadcast channel with a larger buffer for smoother playback
    let (frame_sender, _) = broadcast::channel::<Message>(10);

    // Start the capture thread
    let capture_handle = start_capture_thread(frame_sender.clone(), width, height);

    // Start the WebSocket server
    let server = Server::bind("127.0.0.1:2794").expect("Failed to bind to address");
    println!("WebSocket server started on ws://127.0.0.1:2794");

    for request in server.filter_map(Result::ok) {
        let frame_receiver = frame_sender.subscribe();
        let client_width = width;
        let client_height = height;

        thread::spawn(move || {
            if let Ok(client) = request.accept() {
                handle_client(client, frame_receiver, client_width, client_height);
            }
        });
    }

    capture_handle.join().expect("Capture thread panicked");

    Ok(())
}
