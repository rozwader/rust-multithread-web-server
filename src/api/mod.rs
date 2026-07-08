use core::fmt;
use std::{collections::HashMap, fs, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, str::FromStr, sync::Arc};

use crate::{multithreads::ThreadPool, types::{Endpoint, EndpointEvent, EndpointRequest, EndpointResponse, Method, Middleware, MiddlewareEvent, ResponseStatus}};


pub struct Server {
    endpoints: Vec<Endpoint>,
    middlewares: Vec<Middleware>,
    amount_of_threads: usize
}

pub struct RouteBuilder<'a> {
    server: &'a mut Server,
    endpoint: Endpoint
}

impl <'a> RouteBuilder<'a> {
    pub fn middleware(mut self, middleware: Arc<Middleware>) -> Self {
        self.endpoint.l_middlewares.as_mut().unwrap().push(middleware);
        
        self
    }

    pub fn handler<F>(mut self, handler: F)
    where 
        F: Fn(EndpointRequest) -> EndpointResponse + Send + Sync + 'static
    {
        self.endpoint.event = Some(Box::new(handler));

        self.server.endpoints.push(self.endpoint);
    }
}

impl Server {
    pub fn new(amount_of_threads: usize) -> Server {
        Server { endpoints: Vec::new(), middlewares: Vec::new(), amount_of_threads }
    }

    pub fn global_middleware(&mut self, f: MiddlewareEvent) {
        self.middlewares.push(Middleware { 
            event: f
        });
    }

    pub fn get(&mut self, path: &str) -> RouteBuilder {
        RouteBuilder {
            server: self,
            endpoint: Endpoint {
                method: Method::GET,
                path: path.to_string(),
                event: None,
                l_middlewares: Some(Vec::new())
            }
        }
    }

    pub fn post(&mut self, path: &str) -> RouteBuilder {
        RouteBuilder {
            server: self,
            endpoint: Endpoint {
                method: Method::POST,
                path: path.to_string(),
                event: None,
                l_middlewares: Some(Vec::new())
            }
        }
    }

    pub fn put(&mut self, path: &str) -> RouteBuilder {
        RouteBuilder {
            server: self,
            endpoint: Endpoint {
                method: Method::PUT,
                path: path.to_string(),
                event: None,
                l_middlewares: Some(Vec::new())
            }
        }
    }

    pub fn delete(&mut self, path: &str) -> RouteBuilder {
        RouteBuilder {
            server: self,
            endpoint: Endpoint {
                method: Method::DELETE,
                path: path.to_string(),
                event: None,
                l_middlewares: Some(Vec::new())
            }
        }
    }

    pub fn listen(self, port: &str) {
        let endpoints = Arc::new(self.endpoints);
        let middlewares = Arc::new(self.middlewares);

        let port: String = "127.0.0.1:".to_owned() + port;
        
        let listener = TcpListener::bind(port)
            .expect("Port couldn't be bounded");
        let pool = ThreadPool::new(self.amount_of_threads);

        for stream in listener.incoming() {
            let endpoints = Arc::clone(&endpoints);
            let middlewares = Arc::clone(&middlewares);
            let stream = stream.expect("Stream couldn't be read");

            pool.execute(move || {
                handle_request(stream, endpoints, middlewares);
            });
        }
    }
}

fn parse_request_title(raw: &str) -> (&str, &str, &str) {
    let mut line = raw.split_whitespace();

    let method = line.next().unwrap();
    let route = line.next().unwrap();
    let version = line.next().unwrap();

    (method, route, version)
}

fn parse_request_headers(buf_reader: &mut BufReader<&TcpStream>) -> EndpointRequest {
    let mut request_line = String::new();
    buf_reader.read_line(&mut request_line).unwrap();

    let parsed_line = parse_request_title(&request_line);
    
    let mut headers = HashMap::new();

    loop {
        let mut line = String::new();
        buf_reader.read_line(&mut line).unwrap();

        if line == "\r\n" {
            break;
        }

        if let Some((key, value)) = line.split_once(":") {
            headers.insert(
                key.to_string(),
                value.trim().to_string(),
            );
        }
    }

    let content_length = headers
        .get("Content-Length")
        .unwrap()
        .parse::<usize>()
        .unwrap();

    let mut body = vec![0; content_length];

    buf_reader.read_exact(&mut body).unwrap();

    EndpointRequest { 
        method: Method::from_str(parsed_line.0).unwrap_or_else(|()| {Method::UNKNOWN}), 
        path: parsed_line.1.to_string(), 
        version: parsed_line.2.to_string(), 
        headers, 
        body 
    }
}

fn parse_response(version: String, response: EndpointResponse) -> String {
    let (status, status_code, mess_len, body, headers) = (response.status, response.status_code, response.body.len(), response.body, response.headers);

    let mut response = format!("{} {status_code} {status}\r\n", version);

    for (key, value) in &headers{
        response.push_str(&format!("{}: {}\r\n", key, value));
    }

    response.push_str(&format!("Content-Length: {}\r\n\r\n", mess_len));
    response.push_str(&body);

    response
}

fn send_response(request: EndpointRequest, endpoint: &Endpoint, mut stream: TcpStream) {
    let response = (endpoint.event.as_ref().unwrap())(EndpointRequest { method: request.method, path: request.path, version: request.version.clone(), headers: request.headers, body: request.body });

    let response = parse_response(request.version, response);

    stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
        panic!("Server couldn't send a response | {err}");
    })
}

fn send_not_found(request: EndpointRequest, mut stream: TcpStream) {
    let message = "Endpoint not found!";
    let mess_len = message.len();
    let response = format!("{} 404 {}\r\nContent-Type: text/plain\r\nContent-Length: {mess_len}\r\n\r\n{message}", request.version, ResponseStatus::NotFound);
    stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
        panic!("Server couldn't send a 404 response | {err}");
    })
}

fn send_middleware_halt(request: &EndpointRequest, response: EndpointResponse, mut stream: TcpStream) -> TcpStream {
    let response = parse_response(request.version.clone(), response);

    stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
        panic!("Server couldn't send middleware halt response | {err}")
    });

    stream
}

fn handle_middleware(midd: &Middleware, request: &EndpointRequest) -> Option<EndpointResponse> {
    let middleware = (midd.event)(request);

    middleware.response
}

fn handle_request(mut stream: TcpStream, endpoints: Arc<Vec<Endpoint>>, middlewares: Arc<Vec<Middleware>>) {
    let mut buf_reader = BufReader::new(&stream);

    let parsed_request: EndpointRequest = parse_request_headers(&mut buf_reader);
    let method = &parsed_request.method;
    let route = &parsed_request.path;

    for middleware in middlewares.iter(){
        let result = handle_middleware(middleware, &parsed_request);

        match result {
            Some(response) => {
                send_middleware_halt(&parsed_request, response, stream);
                return
            },
            None => {}
        }
    }

    if let Some(endpoint) = endpoints
        .iter()
        .find(|_endpoint| _endpoint.method == *method && _endpoint.path == *route)
    {

        match &endpoint.l_middlewares {
            Some(middlewares) => {
                for middleware in middlewares {
                    let result = handle_middleware(&middleware, &parsed_request);

                    match result {
                        Some(response) => {
                            send_middleware_halt(&parsed_request, response, stream);
                            return
                        },
                        None => {}
                    }
                }
            },
            None => {}
        }

        send_response(parsed_request, endpoint, stream);
    } else {
        send_not_found(parsed_request, stream);
    }
}