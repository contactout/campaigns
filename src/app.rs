use laravel::config::mail::MailerConfig;
use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::services::Proxy;
use crate::http::middleware::HandleInertiaRequests;
use crate::models::User;
use crate::routes;
use crate::services::system_mail::{self, SmtpTransport, SystemSmtp};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_config(|config, _| {
            config
                .mail
                .add_mailer(system_mail::DRIVER, MailerConfig::custom(system_mail::DRIVER));
        })
        .with_services(|app| {
            app.instance_as(crate::services::gateway::live());
            app.mail().extend(system_mail::DRIVER, async |app, _mailer| {
                let config = app.config();

                SmtpTransport::from_settings(config.section::<SystemSmtp>(), app_host(config))
            });
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let proxy = config.section::<Proxy>();

            middleware.trust_proxies(proxy.trusted_proxies());

            if let Some(hosts) = &proxy.hosts {
                let mut hosts: Vec<String> = hosts.iter().map(|host| host.trim().to_owned()).collect();

                if let Some(host) = app_host(config) {
                    hosts.push(host.clone());
                    hosts.push(format!("*.{host}"));
                }

                hosts.extend(["localhost".to_owned(), "127.0.0.1".to_owned()]);
                middleware.trust_hosts(hosts);
            }

            middleware.replace(EncryptCookies::except(["appearance", "sidebar_state"]));

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}

fn app_host(config: &laravel::config::Config) -> Option<String> {
    let url = config.app.url.as_str();
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', ':']).next()?;

    (!host.is_empty()).then(|| host.to_owned())
}
