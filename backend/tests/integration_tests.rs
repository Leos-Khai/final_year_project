use actix_session::{storage::CookieSessionStore, SessionMiddleware};
use actix_web::{cookie::Key, test, web, App};
use backend::handlers::auth::{login, register};
use sqlx::PgPool;

// Needs DATABASE_URL (from .env) pointing at a database with db.sql loaded
async fn pool() -> PgPool {
    dotenv::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    PgPool::connect(&url).await.expect("Failed to connect to the database")
}

fn unique_username() -> String {
    format!("test_{}", uuid::Uuid::new_v4().simple())
}

async fn delete_member(pool: &PgPool, username: &str) {
    sqlx::query("DELETE FROM member WHERE username = $1")
        .bind(username)
        .execute(pool)
        .await
        .expect("Failed to clean up test member");
}

macro_rules! auth_app {
    ($pool:expr) => {
        test::init_service(
            App::new()
                .app_data(web::Data::new($pool.clone()))
                .wrap(SessionMiddleware::new(
                    CookieSessionStore::default(),
                    Key::generate(),
                ))
                .service(
                    web::scope("/auth")
                        .route("/register", web::post().to(register))
                        .route("/login", web::post().to(login)),
                ),
        )
        .await
    };
}

fn register_request(username: &str) -> actix_http::Request {
    test::TestRequest::post()
        .uri("/auth/register")
        .set_json(serde_json::json!({
            "username": username,
            "email": format!("{username}@example.com"),
            "password": "password123"
        }))
        .to_request()
}

#[actix_rt::test]
async fn test_register() {
    let pool = pool().await;
    let app = auth_app!(pool);
    let username = unique_username();

    let resp = test::call_service(&app, register_request(&username)).await;
    let status = resp.status();
    delete_member(&pool, &username).await;

    assert!(status.is_success(), "register returned {status}");
}

#[actix_rt::test]
async fn test_login() {
    let pool = pool().await;
    let app = auth_app!(pool);
    let username = unique_username();

    let registered = test::call_service(&app, register_request(&username)).await.status();

    let login = |password: &str| {
        test::TestRequest::post()
            .uri("/auth/login")
            .set_json(serde_json::json!({ "username": username, "password": password }))
            .to_request()
    };
    let good = test::call_service(&app, login("password123")).await.status();
    let bad = test::call_service(&app, login("wrong-password")).await.status();
    delete_member(&pool, &username).await;

    assert!(registered.is_success(), "register returned {registered}");
    assert!(good.is_success(), "login returned {good}");
    assert_eq!(bad, actix_web::http::StatusCode::UNAUTHORIZED);
}
