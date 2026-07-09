use std::{collections::HashMap, fmt, fs, str::{FromStr, Utf8Error}, sync::Arc};
use serde_json::Value;

#[derive(PartialEq)]
pub enum Method {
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

impl ToString for Method {
    fn to_string(&self) -> String {
        match self {
            Method::GET => String::from("GET"),
            Method::POST => String::from("POST"),
            Method::PUT => String::from("PUT"),
            Method::DELETE => String::from("DELETE"),
            Method::UNKNOWN => String::from("UNKNOWN"),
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
    pub body: Vec<u8>,
    pub headers: HashMap<String, String>
}

impl EndpointResponse {
    pub fn ok(body: Vec<u8>) -> Self{
        EndpointResponse { status: ResponseStatus::Ok, status_code: 200, body: body, headers: HashMap::new()}
    }

    pub fn bad(body: Vec<u8>) -> Self{
        EndpointResponse { status: ResponseStatus::BadRequest, status_code: 400, body: body, headers: HashMap::new() }
    }

    pub fn not_found(body: Vec<u8>) -> Self{
        EndpointResponse { status: ResponseStatus::NotFound, status_code: 404, body: body, headers: HashMap::new() }
    }

    pub fn internal(body: Vec<u8>) -> Self{
        EndpointResponse { status: ResponseStatus::InternalServerError, status_code: 500, body: body, headers: HashMap::new() }
    }

    pub fn text(body: Vec<u8>) -> Self{
        let mut headers = HashMap::new();

        headers.insert(String::from("Content-Type"), String::from("text/plain"));

        EndpointResponse { status: ResponseStatus::Ok, status_code: 200, body: body, headers}
    }

    pub fn html(file_path: &str) -> Self{
        let contents = fs::read_to_string(file_path).unwrap_or_else(|err| {
            panic!("File {file_path} couldn't be found | {err}");
        });

        let mut headers = HashMap::new();

        headers.insert(String::from("Content-Type"), String::from("text/html"));

        EndpointResponse { status: ResponseStatus::Ok, status_code: 200, body: contents.as_bytes().to_vec(), headers }
    }

    pub fn json(body: &str) -> Self{
        let mut headers = HashMap::new();

        headers.insert(String::from("Content-Type"), String::from("application/json"));

        EndpointResponse { status: ResponseStatus::Ok, status_code: 200, body: body.as_bytes().to_vec(), headers }
    }
}

pub struct EndpointRequest {
    pub method: Method,
    pub path: String,
    pub version: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,

    pub params: HashMap<String, String>,
    pub query: HashMap<String, String>
}

impl EndpointRequest {
    pub fn json(&self) -> Result<Value, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }
}

pub type EndpointEvent = Option<Box<dyn Fn(EndpointRequest) -> EndpointResponse + Send + Sync + 'static>>;

pub type MiddlewareEvent = Box<dyn Fn(&EndpointRequest) -> MiddlewareResponse + Send + Sync>;

pub struct Endpoint {
    pub method: Method,
    pub path: String,
    pub event: EndpointEvent,
    pub l_middlewares: Option<Vec<Arc<Middleware>>>
}
 
pub struct Middleware {
    pub event: MiddlewareEvent
}

pub struct MiddlewareResponse {
    pub is_success: bool,
    pub response: Option<EndpointResponse>,
}

impl MiddlewareResponse {
    pub fn success() -> Self{
        MiddlewareResponse { is_success: true, response: None }
    }

    pub fn failure(response: EndpointResponse) -> Self{
        MiddlewareResponse { is_success: false, response: Some(response) }
    }
}