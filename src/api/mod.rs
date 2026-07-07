use core::fmt;
use std::{io::{BufRead, BufReader, Write}, net::{TcpListener, TcpStream}, sync::Arc};

use crate::multithreads::ThreadPool;

#[derive(PartialEq)]
enum Method {
    GET,
    POST,
    DELETE,
    PUT,
    UNKNOWN
}

pub enum ResponseStatus{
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

pub struct EndpointResponse{
    pub status: ResponseStatus,
    pub status_code: u16,
    pub message: String
}

impl EndpointResponse{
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

pub struct EndpointRequest{
    pub method: Method,
    pub path: String,
    pub version: String,
}

type EndpointEvent = Box<dyn Fn(EndpointRequest) -> EndpointResponse + Send + Sync + 'static>;

struct Endpoint{
    method: Method,
    path: String,
    event: EndpointEvent
}

pub struct Server{
    endpoints: Vec<Endpoint>,
    amount_of_threads: usize
}

impl Server{
    pub fn new(amount_of_threads: usize) -> Server {
        Server { endpoints: Vec::new(), amount_of_threads }
    }

    pub fn get(&mut self, path: &str, f: EndpointEvent){
        self.endpoints.push(Endpoint {
            method: Method::GET,
            path: path.to_string(),
            event: f
        });
    }

    pub fn listen(self, port: &str){
        let endpoints = Arc::new(self.endpoints);
        let port: String = "127.0.0.1:".to_owned() + port;
        let listener = TcpListener::bind(port).unwrap();
        let pool = ThreadPool::new(self.amount_of_threads);

        for stream in listener.incoming() {
            let endpoints = Arc::clone(&endpoints);
            let stream = stream.unwrap();

            pool.execute(move || {
                handle_request(stream, endpoints);
            });
        }
    }
}

fn parse_method(raw: &Option<&str>) -> Method{
    let method = match raw {
        Some("GET") => Method::GET,
        Some("POST") => Method::POST,
        Some("PUT") => Method::PUT,
        Some("DELETE") => Method::DELETE,
        _ => Method::UNKNOWN,
    };

    method
}

fn parse_route(raw: &String) -> String {
    let route = raw
        .split_whitespace()
        .nth(1)
        .unwrap_or("/");

    return route.to_string();
}

fn parse_request(raw: &String) -> (&str, &str, &str) {
    let mut parts = raw.split_whitespace();

    let method = parts.next().unwrap();
    let route = parts.next().unwrap();
    let version = parts.next().unwrap();

    return (method, route, version);
}

fn handle_request(mut stream: TcpStream, endpoints: Arc<Vec<Endpoint>>){
    let buf_reader = BufReader::new(&stream);
    let request_line = buf_reader.lines().next().unwrap().unwrap();

    let method = parse_method(&request_line.split_whitespace().next());
    let route = parse_route(&request_line);

    let request = parse_request(&request_line);
    let response: String;

    if let Some(endpoint) = endpoints
        .iter()
        .find(|_endpoint| _endpoint.method == method && _endpoint.path == route)
    {
        let event = (endpoint.event)(EndpointRequest { method, path: request.1.to_string(), version: request.2.to_string() });

        let (status, status_code, mess_len, message) = (event.status, event.status_code, event.message.len(), event.message);
        response = format!("{} {status_code} {status}\r\nContent-Length: {mess_len}\r\n\r\n{message}", request.2);
    } else {
        let message = "Endpoint not found!";
        let mess_len = message.len();
        response = format!("{} 404 NOT FOUND\r\nContent-Length: {mess_len}\r\n\r\n{message}", request.2);
    }

    stream.write_all(response.as_bytes()).unwrap();
}