use dioxus::prelude::*;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    LaunchBuilder::desktop().launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        div {
            class: "app-shell",
            style: "font-family: Segoe UI, sans-serif; height: 100vh; background: #090d18; color: #e8edf8; display: flex;",
            aside {
                style: "width: 230px; border-right: 1px solid #26324b; padding: 22px 16px;",
                h2 { "SubAgent Code" }
                p { style: "color: #8da2c8; font-size: 12px;", "AI development workspace" }
                hr {}
                p { "Projects" }
                p { "Agents" }
                p { "Providers" }
                p { "Plugins" }
                p { "MCP" }
                p { "Settings" }
            }
            main {
                style: "flex: 1; padding: 28px; display: flex; flex-direction: column;",
                h1 { "Welcome to SubAgent Code" }
                p { style: "color: #a9b8d2;", "One Lead AI. Many specialized agents. One working project." }
                div {
                    style: "margin-top: 28px; border: 1px solid #2b4165; border-radius: 14px; padding: 22px; max-width: 760px; background: #101a2d;",
                    h3 { "Start a development project" }
                    p { "Describe what you want to build. Configure a Lead AI provider to begin orchestrating specialist agents." }
                    p { style: "color: #f5c86b; font-size: 13px;", "Provider setup and secure credential storage are the next implementation milestone." }
                }
            }
        }
    }
}
