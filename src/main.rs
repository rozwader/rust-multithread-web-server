mod api;
mod multithreads;
mod types;

use std::sync::Arc;

use crate::{api::Server, types::{EndpointRequest, EndpointResponse, Middleware, MiddlewareResponse}};

fn main() {
    let mut server = Server::new(4);

    server
        .global_middleware(Box::new(|req| {
            println!("Request with method {} to route {} has arrived in middleware", req.method.to_string(), req.path);
            MiddlewareResponse::success()
        }));

    server
        .global_middleware(Box::new(|req| {
            println!("Request in the second middleware");
            MiddlewareResponse::success()
        }));

    let local_midd: Arc<Middleware> = Arc::new(Middleware { event: Box::new(|req| {
        println!("Local middleware works!");
        MiddlewareResponse::failure(EndpointResponse::not_found(Into::into("ERROR")))
    }) });

    server
        .get("/")
        .middleware(Arc::clone(&local_midd))
        .middleware(Arc::clone(&local_midd))
        .handler(
            |req| {
                EndpointResponse::ok(Into::into("Hello World"))
            }
        );

    server
        .get("/about/:id")
        .handler(
            |req | {
                EndpointResponse::ok(Into::into("Found"))
            }
        );

    server
        .get("/about/:id/:page_id")
        .handler(
            |req | {
                println!("{:?}", req.params);
                println!("{:?}", req.query);
                EndpointResponse::ok(Into::into("Found"))
            }
        );

    server
        .static_file("/public", "./public");

    server
        .get("/json")
        .handler(
            |req| {
                let json = req.json().unwrap();
                println!("{}", json["request"]);
                EndpointResponse::json("{'response': 'response in JSON'}")
            }
        );

    server
        .get("/html")
        .handler( 
            |req| {
                EndpointResponse::html("html/hello.html")
            }
        );

    server
        .post("/user/create")
        .handler(
            |req| {
                // logic for adding user to the database
                EndpointResponse::ok(Into::into("User created"))
            }
        );

    server.listen("7878");
}