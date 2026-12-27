use dioxus::prelude::*;
use std::{path::PathBuf, sync::Arc};
use subagent_core::{AppRuntime, ModelInfo, ProjectRecord, ProviderConfig, ProviderKind, SessionRecord};

fn app_data_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData").join("Roaming")))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("SubAgentCode")
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    LaunchBuilder::desktop().launch(App);
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Projects,
    Agents,
    Providers,
    Plugins,
    Mcp,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Projects => "Projects",
            Self::Agents => "Agents",
            Self::Providers => "Providers",
            Self::Plugins => "Plugins",
            Self::Mcp => "MCP servers",
            Self::Settings => "Settings",
        }
    }
}

#[component]
fn App() -> Element {
    let mut page = use_signal(|| Page::Home);
    let mut prompt = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let runtime = use_hook(|| {
        let directory = app_data_dir();
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())
            .and_then(|_| AppRuntime::open(directory.join("subagent.sqlite3"))
                .map(Arc::new).map_err(|error| error.to_string()))
    });
    let mut provider_kind = use_signal(|| "openai".to_string());
    let mut provider_name = use_signal(|| "OpenAI".to_string());
    let mut endpoint = use_signal(|| "https://api.openai.com/v1".to_string());
    let mut api_key = use_signal(String::new);
    let mut model_name = use_signal(|| "gpt-4.1-mini".to_string());
    let mut active_provider = use_signal(String::new);
    let mut active_model = use_signal(String::new);
    let mut current_session = use_signal(String::new);
    let provider_runtime = runtime.clone();
    let chat_runtime = runtime.clone();

    let current_page = page();
    let current_notice = notice();

    rsx! {
        style { {APP_CSS} }
        div { class: "window",
            header { class: "titlebar",
                div { class: "brand-mark", "S" }
                span { class: "titlebar-name", "SubAgent Code" }
                span { class: "titlebar-separator", "/" }
                span { class: "titlebar-context", "{current_page.title()}" }
                div { class: "titlebar-spacer" }
                span { class: "connection-pill", span { class: "status-dot" } "No model connected" }
            }
            div { class: "app-layout",
                aside { class: "sidebar",
                    div { class: "workspace-switcher",
                        div { class: "workspace-icon", "S" }
                        div { class: "workspace-copy",
                            strong { "SubAgent Workspace" }
                            small { "Local environment" }
                        }
                        span { class: "chevron", "⌄" }
                    }
                    button {
                        class: "new-session",
                        onclick: move |_| {
                            page.set(Page::Home);
                            prompt.set(String::new());
                            notice.set("New session ready. Connect a provider to start an AI session.".to_string());
                        },
                        span { class: "plus", "+" } " New session"
                        span { class: "shortcut", "Ctrl N" }
                    }
                    div { class: "nav-label", "WORKSPACE" }
                    NavItem { label: "Home", glyph: "⌂", selected: current_page == Page::Home, onclick: move |_| page.set(Page::Home) }
                    NavItem { label: "Projects", glyph: "▧", selected: current_page == Page::Projects, onclick: move |_| page.set(Page::Projects) }
                    NavItem { label: "Agents", glyph: "◇", selected: current_page == Page::Agents, onclick: move |_| page.set(Page::Agents) }
                    div { class: "nav-label nav-spaced", "CONFIGURATION" }
                    NavItem { label: "Providers & models", glyph: "◈", selected: current_page == Page::Providers, onclick: move |_| page.set(Page::Providers) }
                    NavItem { label: "Plugins", glyph: "▦", selected: current_page == Page::Plugins, onclick: move |_| page.set(Page::Plugins) }
                    NavItem { label: "MCP servers", glyph: "⌘", selected: current_page == Page::Mcp, onclick: move |_| page.set(Page::Mcp) }
                    NavItem { label: "Settings", glyph: "⚙", selected: current_page == Page::Settings, onclick: move |_| page.set(Page::Settings) }
                    div { class: "sidebar-bottom",
                        div { class: "sidebar-divider" }
                        div { class: "profile-row",
                            div { class: "avatar", "D" }
                            div { class: "profile-copy",
                                strong { "Local user" }
                                small { "Personal workspace" }
                            }
                            span { class: "more", "···" }
                        }
                    }
                }
                main { class: "main-area",
                    match current_page {
                        Page::Home => rsx! {
                            div { class: "session-topbar",
                                div { class: "breadcrumbs", span { "Workspace" } span { class: "crumb-slash", "/" } strong { "New session" } }
                                div { class: "top-actions",
                                    button { class: "icon-button", title: "Keyboard shortcuts", onclick: move |_| notice.set("Keyboard shortcuts: Ctrl+N creates a new session. More shortcuts will be added with the session engine.".to_string()), "⌘" }
                                    button { class: "icon-button", title: "Settings", onclick: move |_| page.set(Page::Settings), "⚙" }
                                }
                            }
                            div { class: "chat-scroll",
                                div { class: "welcome-block",
                                    div { class: "welcome-symbol", "✳" }
                                    h1 { "What are we building?" }
                                    p { "Describe a task, explore your project, or ask your Lead AI to plan the work." }
                                    div { class: "suggestion-grid",
                                        Suggestion { title: "Build a new project", detail: "Start from an idea and create a plan", glyph: "＋", onclick: move |_| prompt.set("Help me plan and build a new software project.".to_string()) }
                                        Suggestion { title: "Understand a codebase", detail: "Explore files, architecture and dependencies", glyph: "⌕", onclick: move |_| prompt.set("Analyze this project's architecture and explain its main components.".to_string()) }
                                        Suggestion { title: "Fix a bug", detail: "Investigate an issue and propose a fix", glyph: "⌁", onclick: move |_| prompt.set("Help me investigate and fix a bug in this project.".to_string()) }
                                        Suggestion { title: "Review changes", detail: "Inspect code quality and potential risks", glyph: "✓", onclick: move |_| prompt.set("Review the current project changes for bugs and risks.".to_string()) }
                                    }
                                }
                            }
                            div { class: "composer-wrap",
                                if !current_notice.is_empty() {
                                    div { class: "notice", "{current_notice}" }
                                }
                                div { class: "composer",
                                    textarea {
                                        class: "composer-input",
                                        placeholder: "Ask SubAgent Code anything... (provider connection required)",
                                        value: "{prompt}",
                                        oninput: move |event| prompt.set(event.value())
                                    }
                                    div { class: "composer-toolbar",
                                        div { class: "composer-tools",
                                            button { class: "composer-tool", onclick: move |_| notice.set("Project attachment will be enabled when workspace file access is connected.".to_string()), "＋ Add context" }
                                            button { class: "composer-tool", onclick: move |_| notice.set("Choose a Lead AI in Providers & models after adding an API key.".to_string()), "◈ Select model" }
                                        }
                                        button {
                                            class: "send-button",
                                            disabled: prompt().trim().is_empty(),
                                            onclick: move |_| {
                                                let runtime = chat_runtime.clone();
                                                let provider_id = active_provider();
                                                let model_id = active_model();
                                                let text = prompt();
                                                let existing_session = current_session();
                                                let mut notice = notice;
                                                let mut prompt = prompt;
                                                let mut current_session = current_session;
                                                spawn(async move {
                                                    if provider_id.is_empty() || model_id.is_empty() {
                                                        notice.set("Choose and save a Lead AI provider in Providers & models first.".to_string());
                                                        return;
                                                    }
                                                    let result = async {
                                                        let runtime = runtime.map_err(|error| error)?;
                                                        let session_id = if existing_session.is_empty() {
                                                            let workspace = app_data_dir().join("Workspace");
                                                            std::fs::create_dir_all(&workspace).map_err(|error| error.to_string())?;
                                                            let project = ProjectRecord::new("Default Workspace", workspace.to_string_lossy());
                                                            runtime.create_project(&project).map_err(|error| error.to_string())?;
                                                            let session = SessionRecord::new(&project.id, "Lead AI session");
                                                            runtime.create_session(&session).map_err(|error| error.to_string())?;
                                                            session.id
                                                        } else {
                                                            existing_session
                                                        };
                                                        let response = runtime.send_message(
                                                            &session_id, &provider_id, &model_id, &text,
                                                            Some("You are the Lead AI for SubAgent Code. Help the user plan and implement software accurately. Do not claim to have changed files or run tools unless the application provides those tools and reports their results.")
                                                        ).await.map_err(|error| error.to_string())?;
                                                        Ok::<_, String>((session_id, response.text))
                                                    }.await;
                                                    match result {
                                                        Ok((session_id, response)) => {
                                                            current_session.set(session_id);
                                                            notice.set(response);
                                                            prompt.set(String::new());
                                                        }
                                                        Err(error) => notice.set(format!("Lead AI request failed: {error}")),
                                                    }
                                                });
                                            },
                                            "↑"
                                        }
                                    }
                                }
                                div { class: "composer-footnote", "AI responses require your own configured provider API key." }
                            }
                        },
                        Page::Projects => rsx! {
                            PageHeader { title: "Projects", subtitle: "Open and organize your local development workspaces." }
                            EmptyState { glyph: "▧", title: "No projects opened", detail: "Your project list will appear here when local workspace access is connected." }
                        },
                        Page::Agents => rsx! {
                            PageHeader { title: "Agents", subtitle: "Monitor specialist agents created by your Lead AI." }
                            EmptyState { glyph: "◇", title: "No agents running", detail: "Agents are created from a project task after a Lead AI provider is configured." }
                        },
                        Page::Providers => rsx! {
                            PageHeader { title: "Providers & models", subtitle: "Save API credentials in the Windows credential vault and select a Lead AI model." }
                            div { class: "content-card",
                                div { class: "card-heading",
                                    div { class: "provider-icon", "◈" }
                                    div { class: "card-heading-copy",
                                        strong { "Connect an AI provider" }
                                        small { "Secrets are stored in Windows Credential Manager; only references are saved in SQLite." }
                                    }
                                    span { class: "tag-muted", "Secure storage" }
                                }
                                div { class: "provider-form",
                                    label { "Provider" }
                                    select {
                                        value: "{provider_kind}",
                                        onchange: move |event| {
                                            let value = event.value();
                                            provider_kind.set(value.clone());
                                            let (name, url, model) = match value.as_str() {
                                                "gemini" => ("Google Gemini", "https://generativelanguage.googleapis.com/v1beta", "gemini-2.5-flash"),
                                                "anthropic" => ("Anthropic Claude", "https://api.anthropic.com/v1", "claude-sonnet-4-20250514"),
                                                "openrouter" => ("OpenRouter", "https://openrouter.ai/api/v1", "openai/gpt-4.1-mini"),
                                                _ => ("OpenAI", "https://api.openai.com/v1", "gpt-4.1-mini"),
                                            };
                                            provider_name.set(name.to_string());
                                            endpoint.set(url.to_string());
                                            model_name.set(model.to_string());
                                        },
                                        option { value: "openai", "OpenAI" }
                                        option { value: "gemini", "Google Gemini" }
                                        option { value: "anthropic", "Anthropic Claude" }
                                        option { value: "openrouter", "OpenRouter" }
                                        option { value: "compatible", "OpenAI-compatible endpoint" }
                                    }
                                    label { "Display name" }
                                    input { value: "{provider_name}", oninput: move |event| provider_name.set(event.value()) }
                                    label { "API base URL" }
                                    input { value: "{endpoint}", oninput: move |event| endpoint.set(event.value()) }
                                    label { "Model ID" }
                                    input { value: "{model_name}", oninput: move |event| model_name.set(event.value()) }
                                    label { "API key" }
                                    input { r#type: "password", value: "{api_key}", placeholder: "Paste your provider API key", oninput: move |event| api_key.set(event.value()) }
                                    button {
                                        class: "save-provider",
                                        disabled: api_key().trim().is_empty() || model_name().trim().is_empty(),
                                        onclick: move |_| {
                                            let kind = match provider_kind().as_str() {
                                                "gemini" => ProviderKind::Gemini,
                                                "anthropic" => ProviderKind::Anthropic,
                                                "openrouter" => ProviderKind::OpenRouter,
                                                "compatible" => ProviderKind::OpenAiCompatible,
                                                _ => ProviderKind::OpenAi,
                                            };
                                            let id = uuid::Uuid::new_v4().to_string();
                                            let provider = ProviderConfig {
                                                id: id.clone(),
                                                name: provider_name(),
                                                kind,
                                                base_url: endpoint(),
                                                credential_ref: format!("provider:{id}"),
                                                enabled: true,
                                            };
                                            let model = ModelInfo {
                                                id: model_name(),
                                                provider_id: id.clone(),
                                                display_name: model_name(),
                                                context_window: None,
                                                supports_tools: false,
                                                supports_streaming: false,
                                                input_modalities: vec!["text".to_string()],
                                                cost_input_per_million: None,
                                                cost_output_per_million: None,
                                                enabled: true,
                                            };
                                            match &provider_runtime {
                                                Ok(runtime) => {
                                                    let result = runtime.add_provider(&provider, &api_key())
                                                        .and_then(|_| runtime.add_model(&model));
                                                    match result {
                                                        Ok(()) => {
                                                            active_provider.set(id);
                                                            active_model.set(model.id.clone());
                                                            api_key.set(String::new());
                                                            notice.set("Provider and model saved securely. You can now start a Lead AI conversation.".to_string());
                                                        }
                                                        Err(error) => notice.set(format!("Could not save provider: {error}")),
                                                    }
                                                }
                                                Err(error) => notice.set(format!("Local database unavailable: {error}")),
                                            }
                                        },
                                        "Save provider and model"
                                    }
                                }
                            }
                            if !active_provider().is_empty() {
                                div { class: "content-card",
                                    div { class: "settings-row",
                                        div { strong { "Selected Lead AI" } small { "This model will receive new chat messages." } }
                                        span { class: "tag-muted", "{active_model}" }
                                    }
                                }
                            }
                            if !current_notice.is_empty() { div { class: "notice content-notice", "{current_notice}" } }
                        },
                        Page::Plugins => rsx! {
                            PageHeader { title: "Plugin center", subtitle: "Extend your workspace with controlled integrations." }
                            EmptyState { glyph: "▦", title: "No plugins installed", detail: "Plugin discovery, installation and permission management are not available yet." }
                        },
                        Page::Mcp => rsx! {
                            PageHeader { title: "MCP servers", subtitle: "Connect tools and resources through the Model Context Protocol." }
                            EmptyState { glyph: "⌘", title: "No MCP servers configured", detail: "MCP server configuration and tool permissions are not available yet." }
                        },
                        Page::Settings => rsx! {
                            PageHeader { title: "Settings", subtitle: "Configure your SubAgent Code environment." }
                            div { class: "content-card",
                                div { class: "settings-row", div { strong { "Appearance" } small { "Dark developer theme" } } span { class: "tag-muted", "Dark" } }
                                div { class: "settings-row", div { strong { "Agent concurrency" } small { "Maximum parallel specialist agents" } } span { class: "tag-muted", "Not configured" } }
                                div { class: "settings-row", div { strong { "Workspace permissions" } small { "Control file and command access" } } span { class: "tag-muted", "Not configured" } }
                            }
                        },
                    }
                    if current_page == Page::Home {
                        div { class: "bottom-status",
                            div { class: "status-left" }
                            span { class: "status-item", "● Local" }
                            span { class: "status-item", "No project" }
                            span { class: "status-item", "Lead AI unavailable" }
                        }
                    }
                }
                if current_page == Page::Home {
                    aside { class: "right-rail",
                        div { class: "rail-header", "SESSION" }
                        div { class: "rail-section",
                            div { class: "rail-title", "Session details" }
                            div { class: "rail-empty", "Start a session to see context, activity and changes." }
                        }
                        div { class: "rail-divider" }
                        div { class: "rail-section",
                            div { class: "rail-title", "Agents" }
                            div { class: "rail-empty", "No active agents" }
                        }
                        div { class: "rail-divider" }
                        div { class: "rail-section",
                            div { class: "rail-title", "Project changes" }
                            div { class: "rail-empty", "No files changed" }
                        }
                        div { class: "rail-footer",
                            span { class: "status-dot" }
                            " Workspace idle"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn NavItem(label: &'static str, glyph: &'static str, selected: bool, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button { class: if selected { "nav-item selected" } else { "nav-item" }, onclick,
            span { class: "nav-glyph", "{glyph}" }
            span { "{label}" }
        }
    }
}

#[component]
fn Suggestion(title: &'static str, detail: &'static str, glyph: &'static str, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button { class: "suggestion", onclick,
            span { class: "suggestion-glyph", "{glyph}" }
            span { class: "suggestion-copy",
                strong { "{title}" }
                small { "{detail}" }
            }
            span { class: "suggestion-arrow", "↗" }
        }
    }
}

#[component]
fn PageHeader(title: &'static str, subtitle: &'static str) -> Element {
    rsx! {
        div { class: "page-header",
            div { class: "breadcrumbs", "Workspace", span { class: "crumb-slash", "/" } strong { "{title}" } }
            h1 { "{title}" }
            p { "{subtitle}" }
        }
    }
}

#[component]
fn EmptyState(glyph: &'static str, title: &'static str, detail: &'static str) -> Element {
    rsx! {
        div { class: "empty-state",
            div { class: "empty-glyph", "{glyph}" }
            h2 { "{title}" }
            p { "{detail}" }
        }
    }
}

const APP_CSS: &str = r#"
:root { font-family: Inter, "Segoe UI", sans-serif; color: #e7e9ee; background: #111214; }
* { box-sizing: border-box; }
body { margin: 0; background: #111214; }
button, textarea { font: inherit; }
button { cursor: pointer; }
.window { height: 100vh; min-height: 620px; display: flex; flex-direction: column; background: #111214; color: #e7e9ee; overflow: hidden; }
.titlebar { height: 43px; flex: 0 0 43px; display: flex; align-items: center; gap: 10px; padding: 0 16px; background: #17181b; border-bottom: 1px solid #292a2e; }
.brand-mark { width: 22px; height: 22px; display: grid; place-items: center; border-radius: 6px; color: #fff; font-size: 13px; font-weight: 800; background: #d97757; }
.titlebar-name { font-size: 12px; font-weight: 650; letter-spacing: .1px; }
.titlebar-separator, .titlebar-context { color: #777a82; font-size: 12px; }
.titlebar-spacer { flex: 1; }
.connection-pill { display: flex; align-items: center; gap: 7px; padding: 5px 9px; border: 1px solid #35363b; border-radius: 20px; color: #a4a6ad; font-size: 10px; }
.status-dot { width: 7px; height: 7px; border-radius: 50%; background: #d69a54; display: inline-block; }
.app-layout { display: flex; flex: 1; min-height: 0; }
.sidebar { width: 244px; flex: 0 0 244px; background: #17181b; border-right: 1px solid #292a2e; padding: 13px 11px 10px; display: flex; flex-direction: column; }
.workspace-switcher { height: 48px; display: flex; align-items: center; gap: 9px; padding: 0 8px; border: 1px solid #303136; border-radius: 7px; margin-bottom: 12px; }
.workspace-icon { width: 27px; height: 27px; border-radius: 6px; display: grid; place-items: center; background: #38302d; color: #e5a084; font-weight: 800; }
.workspace-copy, .profile-copy { display: flex; flex-direction: column; gap: 3px; min-width: 0; flex: 1; }
.workspace-copy strong, .profile-copy strong { font-size: 11px; font-weight: 600; }
.workspace-copy small, .profile-copy small { font-size: 10px; color: #85878e; }
.chevron { color: #85878e; font-size: 16px; }
.new-session { width: 100%; height: 34px; text-align: left; border: 1px solid #393a40; border-radius: 6px; background: #242529; color: #e7e9ee; font-size: 11px; padding: 0 9px; margin-bottom: 22px; }
.new-session:hover, .secondary-button:hover { background: #303136; }
.plus { font-size: 16px; vertical-align: -1px; margin-right: 5px; color: #c4c6cb; }
.shortcut { float: right; color: #777980; font-size: 9px; margin-top: 3px; }
.nav-label { color: #777980; font-size: 9px; letter-spacing: 1px; font-weight: 700; padding: 0 9px; margin: 0 0 7px; }
.nav-spaced { margin-top: 22px; }
.nav-item { width: 100%; display: flex; align-items: center; gap: 10px; height: 33px; padding: 0 9px; border: 0; border-radius: 5px; color: #a8aab1; background: transparent; text-align: left; font-size: 11px; }
.nav-item:hover { background: #222327; color: #eee; }
.nav-item.selected { background: #2b2c30; color: #f1f1f2; }
.nav-glyph { width: 16px; color: #999ba2; font-size: 15px; text-align: center; }
.nav-item.selected .nav-glyph { color: #e39a7e; }
.sidebar-bottom { margin-top: auto; }
.sidebar-divider { border-top: 1px solid #2b2c30; margin: 8px 0 12px; }
.profile-row { display: flex; align-items: center; gap: 9px; padding: 5px 6px; }
.avatar { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; background: #3b414b; color: #e4e6eb; font-size: 11px; }
.more { color: #85878e; letter-spacing: 2px; }
.main-area { flex: 1; min-width: 360px; display: flex; flex-direction: column; position: relative; background: #111214; }
.session-topbar { height: 47px; flex: 0 0 47px; border-bottom: 1px solid #28292d; display: flex; align-items: center; padding: 0 20px; }
.breadcrumbs { display: flex; align-items: center; gap: 9px; font-size: 11px; color: #777a82; }
.breadcrumbs strong { color: #d6d7db; font-weight: 550; }
.crumb-slash { color: #55575d; }
.top-actions { margin-left: auto; display: flex; gap: 6px; }
.icon-button { width: 28px; height: 28px; border: 1px solid transparent; border-radius: 5px; background: transparent; color: #8e9097; }
.icon-button:hover { border-color: #37383e; background: #222327; color: #eee; }
.chat-scroll { flex: 1; overflow: auto; display: flex; justify-content: center; align-items: center; padding: 30px 24px 12px; }
.welcome-block { width: min(100%, 680px); margin: auto; padding-bottom: 34px; }
.welcome-symbol { width: 38px; height: 38px; display: grid; place-items: center; color: #e39a7e; border: 1px solid #4a3731; border-radius: 11px; background: #28201e; font-size: 22px; margin-bottom: 22px; }
.welcome-block h1 { font-size: 25px; letter-spacing: -.8px; font-weight: 620; margin: 0 0 8px; color: #ececef; }
.welcome-block > p { color: #92949c; font-size: 12px; margin: 0 0 28px; }
.suggestion-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 9px; }
.suggestion { min-height: 67px; display: flex; align-items: center; gap: 11px; padding: 11px 12px; text-align: left; border: 1px solid #303136; border-radius: 7px; background: #191a1e; color: #ddd; }
.suggestion:hover { border-color: #55565d; background: #202125; }
.suggestion-glyph { width: 26px; height: 26px; border-radius: 6px; background: #292a2f; color: #c9a18f; display: grid; place-items: center; font-size: 15px; }
.suggestion-copy { display: flex; flex-direction: column; gap: 5px; min-width: 0; flex: 1; }
.suggestion-copy strong { font-size: 11px; font-weight: 600; }
.suggestion-copy small { color: #85878e; font-size: 9px; }
.suggestion-arrow { color: #70727a; font-size: 12px; }
.composer-wrap { width: min(calc(100% - 48px), 740px); margin: 0 auto 9px; }
.composer { border: 1px solid #45464d; border-radius: 9px; background: #1b1c20; box-shadow: 0 7px 24px #0003; padding: 12px 12px 9px; }
.composer:focus-within { border-color: #777078; }
.composer-input { width: 100%; min-height: 55px; max-height: 180px; resize: vertical; border: 0; outline: 0; background: transparent; color: #e8e8eb; font-size: 12px; line-height: 1.5; }
.composer-input::placeholder { color: #777980; }
.composer-toolbar { display: flex; align-items: center; justify-content: space-between; margin-top: 6px; }
.composer-tools { display: flex; gap: 7px; }
.composer-tool { border: 0; background: transparent; color: #999ba2; font-size: 10px; padding: 5px 3px; }
.composer-tool:hover { color: #eee; }
.send-button { width: 28px; height: 28px; border: 0; border-radius: 6px; background: #d78262; color: #181514; font-size: 17px; font-weight: 700; }
.send-button:disabled { background: #38393e; color: #777980; cursor: not-allowed; }
.composer-footnote { text-align: center; color: #6f7178; font-size: 9px; padding: 8px 0 0; }
.notice { border: 1px solid #6b5230; background: #282219; color: #e4c18b; padding: 9px 11px; border-radius: 6px; font-size: 10px; margin-bottom: 8px; }
.content-notice { max-width: 760px; margin: 12px 24px; }
.bottom-status { height: 25px; flex: 0 0 25px; border-top: 1px solid #292a2e; display: flex; align-items: center; justify-content: flex-end; gap: 17px; padding: 0 13px; color: #777980; font-size: 9px; }
.status-left { flex: 1; }
.status-item { white-space: nowrap; }
.right-rail { width: 245px; flex: 0 0 245px; border-left: 1px solid #292a2e; background: #17181b; display: flex; flex-direction: column; }
.rail-header { height: 47px; flex: 0 0 47px; border-bottom: 1px solid #292a2e; display: flex; align-items: center; padding: 0 15px; color: #8d8f96; font-size: 9px; letter-spacing: 1px; font-weight: 700; }
.rail-section { padding: 15px 14px; }
.rail-title { color: #c9cbd0; font-size: 10px; font-weight: 600; margin-bottom: 10px; }
.rail-empty { color: #777980; font-size: 10px; line-height: 1.6; }
.rail-divider { border-top: 1px solid #292a2e; }
.rail-footer { margin-top: auto; padding: 12px 14px; border-top: 1px solid #292a2e; color: #85878e; font-size: 9px; display: flex; gap: 7px; align-items: center; }
.page-header { padding: 24px 27px 18px; border-bottom: 1px solid #292a2e; }
.page-header h1 { font-size: 21px; margin: 20px 0 6px; font-weight: 620; }
.page-header p { margin: 0; font-size: 11px; color: #8d8f96; }
.empty-state { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; padding: 35px; }
.empty-glyph { width: 44px; height: 44px; display: grid; place-items: center; border: 1px solid #3a3b40; border-radius: 11px; color: #c98f78; font-size: 22px; background: #202125; }
.empty-state h2 { font-size: 14px; font-weight: 600; margin: 15px 0 6px; }
.empty-state p { max-width: 340px; color: #85878e; font-size: 11px; line-height: 1.6; margin: 0; }
.provider-form { display: flex; flex-direction: column; gap: 8px; padding: 16px; } .provider-form label { color: #a8aab1; font-size: 10px; margin-top: 4px; } .provider-form input, .provider-form select { width: 100%; min-height: 34px; border: 1px solid #393a40; border-radius: 5px; background: #141519; color: #e7e9ee; padding: 7px 9px; font-size: 11px; outline: none; } .provider-form input:focus, .provider-form select:focus { border-color: #b77c68; } .save-provider { align-self: flex-start; margin-top: 8px; padding: 9px 13px; border: 0; border-radius: 6px; background: #d78262; color: #181514; font-size: 10px; font-weight: 650; } .save-provider:disabled { opacity: .45; cursor: not-allowed; }
.content-card { margin: 24px 27px; max-width: 760px; border: 1px solid #303136; border-radius: 8px; background: #191a1e; overflow: hidden; }
.card-heading { padding: 16px; display: flex; align-items: center; gap: 11px; border-bottom: 1px solid #303136; }
.provider-icon { width: 30px; height: 30px; display: grid; place-items: center; border-radius: 7px; background: #292a2f; color: #d69a7e; }
.card-heading-copy { display: flex; flex-direction: column; gap: 4px; flex: 1; }
.card-heading-copy strong { font-size: 11px; }
.card-heading-copy small { font-size: 10px; color: #85878e; }
.tag-muted { border: 1px solid #393a40; border-radius: 20px; padding: 4px 8px; color: #999ba2; font-size: 9px; }
.provider-row { display: flex; align-items: center; gap: 14px; padding: 13px 16px; border-bottom: 1px solid #292a2e; }
.provider-row:last-child { border-bottom: 0; }
.provider-row strong { width: 125px; font-size: 10px; font-weight: 600; }
.provider-row span { flex: 1; color: #85878e; font-size: 10px; }
.secondary-button { border: 1px solid #3b3c42; border-radius: 5px; background: #25262a; color: #c9cbd0; font-size: 9px; padding: 6px 9px; }
.settings-row { display: flex; align-items: center; justify-content: space-between; padding: 15px 16px; border-bottom: 1px solid #292a2e; }
.settings-row:last-child { border-bottom: 0; }
.settings-row div { display: flex; flex-direction: column; gap: 4px; }
.settings-row strong { font-size: 10px; font-weight: 600; }
.settings-row small { font-size: 9px; color: #85878e; }
@media (max-width: 900px) { .right-rail { display: none; } .sidebar { width: 205px; flex-basis: 205px; } }
@media (max-width: 620px) { .sidebar { width: 58px; flex-basis: 58px; padding: 10px 6px; } .workspace-copy, .chevron, .new-session, .nav-label, .nav-item span:not(.nav-glyph), .profile-copy, .more { display: none; } .workspace-switcher { justify-content: center; padding: 0; } .nav-item { justify-content: center; padding: 0; } .suggestion-grid { grid-template-columns: 1fr; } .titlebar-context, .titlebar-separator { display: none; } }
"#;
