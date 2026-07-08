use core::fmt;
use std::{io::{BufRead, BufReader, Write}, net::{TcpListener, TcpStream}, str::FromStr, sync::Arc};

use crate::multithreads::ThreadPool;

#[derive(PartialEq)]
enum Method {
    GET,
    POST,
    DELETE,
    PUT,
    UNKNOWN
}

impl FromStr for Method {
  type Err = ();

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    match s {
      "GET" => Ok(Self::GET),
      "POST" => Ok(Self::POST),
      "PUT" => Ok(Self::PUT),
      "DELETE" => Ok(Self::DELETE),
      _ => Ok(Self::UNKNOWN)
    }
  }
} 

pub enum ResponseStatus {
    Ok,
    BadRequest,
    NotFound,
    InternalServerError
}

impl fmt::Display for ResponseStatus {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ResponseStatus::Ok => write!(f, "Ok"),
            ResponseStatus::BadRequest => write!(f, "Bad Request"),
            ResponseStatus::NotFound => write!(f, "Not Found"),
            ResponseStatus::InternalServerError => write!(f, "Internal Server Error"),
        }
    }
}

pub struct EndpointResponse {
    pub status: ResponseStatus,
    pub status_code: u16,
    pub message: String
}

impl EndpointResponse {
    pub fn ok(message: &str) -> Self{
        EndpointResponse { status: ResponseStatus::Ok, status_code: 200, message: message.to_string() }
    }

    pub fn bad(message: &str) -> Self{
        EndpointResponse { status: ResponseStatus::BadRequest, status_code: 400, message: message.to_string() }
    }

    pub fn not_found(message: &str) -> Self{
        EndpointResponse { status: ResponseStatus::NotFound, status_code: 404, message: message.to_string() }
    }

    pub fn internal(message: &str) -> Self{
        EndpointResponse { status: ResponseStatus::InternalServerError, status_code: 500, message: message.to_string() }
    }
}

pub struct EndpointRequest {
    pub method: Method,
    pub path: String,
    pub version: String,
}

type EndpointEvent = Box<dyn Fn(EndpointRequest) -> EndpointResponse + Send + Sync + 'static>;

struct Endpoint {
    method: Method,
    path: String,
    event: EndpointEvent
}

pub struct Server {
    endpoints: Vec<Endpoint>,
    amount_of_threads: usize
}

impl Server {
    pub fn new(amount_of_threads: usize) -> Server {
        Server { endpoints: Vec::new(), amount_of_threads }
    }

    pub fn get(&mut self, path: &str, f: EndpointEvent) {
        self.endpoints.push(Endpoint {
            method: Method::GET,
            path: path.to_string(),
            event: f
        });
    }

    pub fn listen(self, port: &str) {
        let endpoints = Arc::new(self.endpoints);
        let port: String = "127.0.0.1:".to_owned() + port;
        
        let listener = TcpListener::bind(port)
            .expect("Port couldn't be bounded");
        let pool = ThreadPool::new(self.amount_of_threads);

        for stream in listener.incoming() {
            let endpoints = Arc::clone(&endpoints);
            let stream = stream.expect("Stream couldn't be read");

            pool.execute(move || {
                handle_request(stream, endpoints);
            });
        }
    }
}

fn parse_method(raw: &Option<&str>) -> Method {
    let method = Method::from_str(raw.unwrap()).unwrap_or_else(|_| {
        Method::UNKNOWN
    });

    method
}

fn send_response(request: EndpointRequest, response: EndpointResponse, mut stream: TcpStream){
    let (status, status_code, mess_len, message) = (response.status, response.status_code, response.message.len(), response.message);

    let response = format!("{} {status_code} {status}\r\nContent-Length: {mess_len}\r\n\r\n{message}", request.version);
    stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
        panic!("Server couldn't send a response | {err}");
    })
}

fn send_not_found(request: EndpointRequest, mut stream: TcpStream){
    let message = "Endpoint not found!";
    let mess_len = message.len();
    let response = format!("{} 404 {}\r\nContent-Length: {mess_len}\r\n\r\n{message}", request.version, ResponseStatus::NotFound);
    stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
        panic!("Server couldn't send a 404 response | {err}");
    })
}

fn parse_request(raw: &String) -> EndpointRequest {
    let mut parts = raw.split_whitespace();

    let method = parts.next().unwrap_or_else(|| -> &str {
        println!("'Method' couldn't be read from HTTP request, passing default (GET)");
        "GET"
    });
    let route = parts.next().unwrap_or_else(|| -> &str {
        println!("'Route' couldn't be read from HTTP request, passing default (/)");
        "/"
    });
    let version = parts.next().unwrap_or_else(|| -> &str {
        println!("'Version' couldn't be read from HTTP request, passing default (HTML/1.1)");
        "HTML/1.1"
    });

    EndpointRequest {method: Method::from_str(method).unwrap_or_else(|_| {
        Method::UNKNOWN
    }), path: route.to_string(), version: version.to_string()}
}

fn handle_request(stream: TcpStream, endpoints: Arc<Vec<Endpoint>>) {
    let buf_reader = BufReader::new(&stream);
    let request_line = buf_reader.lines().next().unwrap().unwrap();

    let method = parse_method(&request_line.split_whitespace().next());

    let request = parse_request(&request_line);
    let (route, version) = (&request.path, &request.version);

    if let Some(endpoint) = endpoints
        .iter()
        .find(|_endpoint| _endpoint.method == method && _endpoint.path == *route)
    {
        let event = (endpoint.event)(EndpointRequest { method, path: route.to_string(), version: version.to_string() });

        send_response(request, event, stream);
    } else {
        send_not_found(request, stream);
    }
}