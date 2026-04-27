mod internal;

#[tokio::main]
async fn main() {
    internal::startup::run().await;
}
