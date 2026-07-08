mod api;
mod multithreads;
mod types;

use std::sync::Arc;

use crate::{api::Server, types::{EndpointRequest, EndpointResponse, Middleware, MiddlewareResponse}};

fn main() {
    let mut server = Server::new(4);

    server.global_middleware(Box::new(|req| {
        println!("Request with method {} to route {} has arrived in middleware", req.method.to_string(), req.path);
        MiddlewareResponse::success()
    }));

    server.global_middleware(Box::new(|req| {
        println!("Request in the second middleware");
        MiddlewareResponse::success()
    }));

    let local_midd: Arc<Middleware> = Arc::new(Middleware { event: Box::new(|req| {
        println!("Local middleware works!");
        MiddlewareResponse::failure(EndpointResponse::not_found("ERROR - NO TOKEN"))
    }) });

    server
        .get("/")
        .middleware(Arc::clone(&local_midd))
        .middleware(Arc::clone(&local_midd))
        .handler(
            Some(Box::new(|req: EndpointRequest| {
                EndpointResponse::ok("Hello World")
            }))
        );

    server
        .get("/json")
        .handler(
            Some(Box::new(|req| {
                EndpointResponse::json("{response: 'response in JSON'}")
            }))
        );

    server
        .get("/html")
        .handler( 
            Some(Box::new(|req| {
                EndpointResponse::html("html/hello.html")
            }))
        );

    server
        .post("/user/create")
        .handler(
            Some(Box::new(|req| {
                // logic for adding user to the database
                EndpointResponse::ok("User created")
            }))
        );

    server.listen("7878");
}