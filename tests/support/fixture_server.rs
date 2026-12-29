//! Loopback fixtures for the comparison CLI and the browser reference example.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    time::Duration,
};

pub fn serve(mut stream: TcpStream, reference: bool) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut r = BufReader::new((&stream).take(65536));
    let mut first = String::new();
    r.read_line(&mut first)?;
    let mut size = 0;
    let mut cookie = false;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("cookie")
            && v.split(';').any(|kv| kv.trim() == "waypoint=demo")
        {
            cookie = true
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            size = v.trim().parse::<usize>().unwrap_or(0).min(4096)
        }
    }
    let mut input = vec![0; size];
    r.read_exact(&mut input)?;
    let mut words = first.split_ascii_whitespace();
    let (status, mime, body) = match (words.next(), words.next()) {
        (Some("GET"),Some("/go"))=>return stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /server-only.json\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        (Some("POST"),Some("/keep"))=>return stream.write_all(b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /echo\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        (Some("GET"),Some("/set-cookie"))=>return stream.write_all(b"HTTP/1.1 200 OK\r\nSet-Cookie: waypoint=demo; HttpOnly; Path=/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        (Some("GET"),Some("/cookie"))=>("200 OK","text/plain",if cookie{b"yes".as_slice()}else{b"no".as_slice()}),
        (Some("GET"),Some("/worker.js"|"/nested/worker.js"))=>("200 OK","text/javascript",include_bytes!("../../examples/worker.js").as_slice()),
        (Some("GET"),Some("/features.json")) if reference=>("200 OK","application/json",include_bytes!("../features.json").as_slice()),
        (Some("GET"), Some("/")) if reference => (
            "200 OK",
            "text/html; charset=utf-8",
            include_bytes!("../browser.html").as_slice(),
        ),
        (Some("GET"), Some("/fixture.html")) if reference => (
            "200 OK",
            "text/html; charset=utf-8",
            include_bytes!("../fixture.html").as_slice(),
        ),
        (Some("GET"), Some("/cases.json")) if reference => (
            "200 OK",
            "application/json",
            include_bytes!("../cases.json").as_slice(),
        ),
        (Some("GET"), Some("/extended.json")) if reference => (
            "200 OK",
            "application/json",
            include_bytes!("../extended.json").as_slice(),
        ),
        (Some("GET"), Some("/followup.json")) if reference => (
            "200 OK",
            "application/json",
            include_bytes!("../followup.json").as_slice(),
        ),
        (Some("GET"), Some("/prelude.js")) if reference => (
            "200 OK",
            "text/plain; charset=utf-8",
            include_bytes!("../prelude.js").as_slice(),
        ),
        (Some("GET"), Some("/server-only.json" | "/supplied.json")) => {
            ("200 OK", "application/json", br#"{"n":42}"#.as_slice())
        }
        (Some("POST"), Some("/echo")) => ("200 OK", "text/plain", input.as_slice()),
        (Some("GET"), Some("/binary")) => (
            "200 OK",
            "application/octet-stream",
            &[0u8, 255, 128, 7][..],
        ),
        (Some("GET"), Some("/missing")) => ("404 Not Found", "text/plain", b"missing".as_slice()),
        _ => ("404 Not Found", "text/plain", b"".as_slice()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}
