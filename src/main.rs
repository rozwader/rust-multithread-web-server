mod api;
mod multithreads;

use crate::api::{EndpointRequest, EndpointResponse, ResponseStatus, Server};

fn main() {
    let mut server = Server::new(4);

    server.get("/", Box::new(|req: EndpointRequest| {
        EndpointResponse::ok("Hello World")
    }));

    server.get("/about", Box::new(|req: EndpointRequest| {
        EndpointResponse::ok("Multi million dollar company")
    }));

    server.listen("7878");
}