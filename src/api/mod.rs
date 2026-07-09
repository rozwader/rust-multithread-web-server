use core::fmt;
use std::{collections::HashMap, fs, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::Path, str::FromStr, sync::Arc};

use crate::{multithreads::ThreadPool, types::{Endpoint, EndpointEvent, EndpointRequest, EndpointResponse, Method, Middleware, MiddlewareEvent, ResponseStatus}};


pub struct Server {
    endpoints: Vec<Endpoint>,
    static_folders: Vec<StaticFolder>,
    middlewares: Vec<Middleware>,
    amount_of_threads: usize
}

pub struct StaticFolder{
    pub route: String,
    pub directory: String,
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
        Server { endpoints: Vec::new(), middlewares: Vec::new(), amount_of_threads, static_folders: Vec::new() }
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

    pub fn static_file(&mut self, route: &str, directory: &str) {
        self.static_folders.push(StaticFolder { route: route.to_string(), directory: directory.to_string() })
    }

    pub fn listen(self, port: &str) {
        let endpoints = Arc::new(self.endpoints);
        let middlewares = Arc::new(self.middlewares);
        let static_folders = Arc::new(self.static_folders);

        let port: String = "127.0.0.1:".to_owned() + port;
        
        let listener = TcpListener::bind(port)
            .expect("Port couldn't be bounded");
        let pool = ThreadPool::new(self.amount_of_threads);

        for stream in listener.incoming() {
            let endpoints = Arc::clone(&endpoints);
            let middlewares = Arc::clone(&middlewares);
            let static_folders = Arc::clone(&static_folders);
            let stream = stream.expect("Stream couldn't be read");

            pool.execute(move || {
                handle_request(stream, endpoints, middlewares, static_folders);
            });
        }
    }
}

fn match_route(endpoint_path: &str, request_path: &str) -> Option<HashMap<String,String>> {
    let split_req_path: Vec<&str> = request_path.split("/").filter(|s| !s.is_empty()).collect();
    let split_end_path: Vec<&str> = endpoint_path.split("/").filter(|s| !s.is_empty()).collect();

    if split_end_path.len() != split_req_path.len() {
        return None;
    }

    let mut params = HashMap::new();

    for (endpoint_part, request_part) in split_end_path.iter().zip(split_req_path.iter()) {
        if endpoint_part.starts_with(':') {
            let key = endpoint_part.trim_start_matches(':');
            params.insert(key.to_string(), request_part.to_string());
        } else if endpoint_part != request_part {
            return None;
        }
    }

    return Some(params);
}

fn find_static_folder (folders: &Vec<StaticFolder>, path: &str) -> Option<EndpointResponse> {
    for folder in folders {
        if path.starts_with(&folder.route) {
            let file_path = path.trim_start_matches(&folder.route);

            let full_path = format!("{}/{}", folder.directory, file_path);

            if let Ok(content) = fs::read(full_path) {
                return Some(
                    EndpointResponse::ok(content)
                )
            } else {
                return None
            }
        }
    }

    None
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();

    if query.is_empty() {
        return map;
    }

    for pair in query.split("&") {
        let mut split = pair.splitn(2, "=");

        let key = split.next().unwrap_or("");
        let value = split.next().unwrap_or("");

        map.insert(key.to_string(), value.to_string());
    }

    map
}

fn parse_request_title(raw: &str) -> (&str, &str, &str, &str) {
    let mut line = raw.split_whitespace();

    let method = line.next().unwrap();

    let route = line.next().unwrap();
    let mut split = route.splitn(2, '?');

    let path = split.next().unwrap_or("");
    let query = split.next().unwrap_or("");

    let version = line.next().unwrap();

    (method, path, version, query)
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
        body,
        params: HashMap::new(),
        query: parse_query(parsed_line.3)
    }
}

fn parse_response(version: String, response: EndpointResponse) -> String {
    let (status, status_code, mess_len, body, headers) = (response.status, response.status_code, response.body.len(), response.body, response.headers);

    let mut response = format!("{} {status_code} {status}\r\n", version);

    for (key, value) in &headers{
        response.push_str(&format!("{}: {}\r\n", key, value));
    }

    response.push_str(&format!("Content-Length: {}\r\n\r\n", mess_len));
    response.push_str(&String::from_utf8(body).unwrap());

    response
}

fn parse_file_response(version: String, response: EndpointResponse, route: &str) -> (String, Vec<u8>) {
    let (status, status_code, mess_len, body, headers) = (response.status, response.status_code, response.body.len(), response.body, response.headers);

    let mut response = format!("{} {status_code} {status}\r\n", version);

    for (key, value) in &headers{
        response.push_str(&format!("{}: {}\r\n", key, value));
    }

    if is_image(route) {
        response.push_str(&format!("{}: {}\r\n", "Content-Type", "image/jpeg"))
    }

    response.push_str(&format!("Content-Length: {}\r\n\r\n", mess_len));

    (response, body)
}

fn is_image(path: &str) -> bool {
    match Path::new(path).extension() {
        Some(ext) => {
            matches!(
                ext.to_str().unwrap_or("").to_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "gif" | "webp"
            )
        }
        None => false,
    }
}

fn send_response(request: EndpointRequest, endpoint: &Endpoint, mut stream: TcpStream) {
    let version = request.version.clone();
    let response = (endpoint.event.as_ref().unwrap())(request);

    let response = parse_response(version, response);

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

fn handle_request(mut stream: TcpStream, endpoints: Arc<Vec<Endpoint>>, middlewares: Arc<Vec<Middleware>>, static_folders: Arc<Vec<StaticFolder>>) {
    let mut buf_reader = BufReader::new(&stream);

    let mut parsed_request: EndpointRequest = parse_request_headers(&mut buf_reader);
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

    if let Some(endpoint) = endpoints.iter().find(|_endpoint| _endpoint.method == *method && match_route(&_endpoint.path, route).is_some()){
        let params = match_route(&endpoint.path, route).unwrap(); // won't panic, because it is a second fn fire after it already worked
        parsed_request.params = params;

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
        return;
    }
    
    if let Some(response) = find_static_folder(&static_folders, route) {

        let (response, body) = parse_file_response(parsed_request.version, response, route);

        stream.write_all(response.as_bytes()).unwrap_or_else(|err| {
            panic!("Server couldn't send static file headers response | {err}")
        });

        stream.write_all(&body).unwrap_or_else(|err| {
            panic!("Server couldn't send static file response | {err}")
        });

        return;
    }

    send_not_found(parsed_request, stream);
}