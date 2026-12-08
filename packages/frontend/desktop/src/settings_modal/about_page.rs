//! Version information, contact links, community cards, and legal links for the About page.

use ui::{
    App, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};
use ui_tokens::icons;

use super::{
    MODAL_ID, SettingsModal,
    controls::{FocusStops, focus_stop, section},
    i18n::SettingsStrings,
    pages::setting_row,
};
use crate::{DesktopFlexExt, DesktopPalette, i18n::Locale};

const APP_VERSION: &str = "0.27.5";

const X_ICON_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\"><path d=\"M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z\" fill=\"#000\"/></svg>";
const DISCORD_ICON_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 25 24\" fill=\"none\"><path d=\"M19.2565 5.64663C17.9898 5.05614 16.6183 4.62755 15.1897 4.37993C15.1772 4.37953 15.1647 4.38188 15.1532 4.38681C15.1417 4.39175 15.1314 4.39915 15.1231 4.4085C14.9516 4.72279 14.7516 5.13233 14.6183 5.44662C13.103 5.21804 11.562 5.21804 10.0467 5.44662C9.9134 5.1228 9.71339 4.72279 9.53243 4.4085C9.52291 4.38945 9.49434 4.37993 9.46576 4.37993C8.03715 4.62755 6.67521 5.05614 5.39899 5.64663C5.38946 5.64663 5.37994 5.65615 5.37041 5.66568C2.77987 9.54197 2.06556 13.3135 2.41795 17.0469C2.41795 17.066 2.42748 17.085 2.44652 17.0946C4.16086 18.3517 5.80852 19.1137 7.43714 19.6184C7.46571 19.628 7.49428 19.6184 7.50381 19.5994C7.88477 19.0756 8.22764 18.5232 8.52288 17.9422C8.54193 17.9041 8.52288 17.866 8.48479 17.8565C7.94191 17.647 7.42761 17.3993 6.92284 17.1136C6.88474 17.0946 6.88474 17.0374 6.91331 17.0088C7.01808 16.9327 7.12284 16.8469 7.22761 16.7707C7.24666 16.7517 7.27523 16.7517 7.29428 16.7612C10.5706 18.2565 14.104 18.2565 17.3422 16.7612C17.3612 16.7517 17.3898 16.7517 17.4088 16.7707C17.5136 16.8565 17.6184 16.9327 17.7231 17.0184C17.7612 17.0469 17.7612 17.1041 17.7136 17.1231C17.2184 17.4184 16.6945 17.6565 16.1517 17.866C16.1136 17.8755 16.104 17.9232 16.1136 17.9517C16.4183 18.5327 16.7612 19.0851 17.1326 19.6089C17.1612 19.6184 17.1898 19.628 17.2184 19.6184C18.8565 19.1137 20.5042 18.3517 22.2185 17.0946C22.2375 17.085 22.2471 17.066 22.2471 17.0469C22.6661 12.7325 21.5518 8.98958 19.2946 5.66568C19.2851 5.65615 19.2756 5.64663 19.2565 5.64663ZM9.01813 14.7707C8.03715 14.7707 7.21808 13.8659 7.21808 12.7516C7.21808 11.6373 8.01811 10.7325 9.01813 10.7325C10.0277 10.7325 10.8277 11.6468 10.8182 12.7516C10.8182 13.8659 10.0182 14.7707 9.01813 14.7707ZM15.6564 14.7707C14.6754 14.7707 13.8564 13.8659 13.8564 12.7516C13.8564 11.6373 14.6564 10.7325 15.6564 10.7325C16.666 10.7325 17.466 11.6468 17.4565 12.7516C17.4565 13.8659 16.666 14.7707 15.6564 14.7707Z\" fill=\"#000\"/></svg>";
const YOUTUBE_ICON_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 25 24\" fill=\"none\"><path fill-rule=\"evenodd\" clip-rule=\"evenodd\" d=\"M21.7477 7.19232C21.6387 6.76858 21.4261 6.38227 21.1311 6.07186C20.8361 5.76145 20.4689 5.53776 20.0662 5.42308C18.5917 5 12.6575 5 12.6575 5C12.6575 5 6.72304 5.01281 5.24858 5.43589C4.84583 5.55057 4.47865 5.77427 4.18363 6.0847C3.88861 6.39512 3.67602 6.78145 3.56705 7.2052C3.12106 9.96155 2.94806 14.1616 3.5793 16.8077C3.68828 17.2314 3.90087 17.6177 4.19589 17.9281C4.49092 18.2386 4.85808 18.4622 5.26083 18.5769C6.73528 19 12.6696 19 12.6696 19C12.6696 19 18.6039 19 20.0783 18.5769C20.481 18.4623 20.8482 18.2386 21.1432 17.9282C21.4383 17.6177 21.6509 17.2314 21.7599 16.8077C22.2303 14.0474 22.3752 9.85004 21.7477 7.1924V7.19232ZM10.667 15L15.667 12L10.667 9V15Z\" fill=\"#000\"/></svg>";
const REDDIT_ICON_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 25 24\" fill=\"none\"><path fill-rule=\"evenodd\" clip-rule=\"evenodd\" d=\"M12.334 22C17.8568 22 22.334 17.5228 22.334 12C22.334 6.47715 17.8568 2 12.334 2C6.81114 2 2.33398 6.47715 2.33398 12C2.33398 17.5228 6.81114 22 12.334 22ZM18.9863 12.0954C18.9863 11.2848 18.3308 10.641 17.5319 10.641C17.1545 10.6404 16.7915 10.7857 16.5186 11.0463C15.5172 10.331 14.1461 9.86611 12.6202 9.8065L13.2877 6.68299L15.4574 7.14783C15.4814 7.69627 15.9343 8.13744 16.4948 8.13744C17.067 8.13744 17.5319 7.6726 17.5319 7.1001C17.5319 6.52791 17.067 6.06299 16.4948 6.06299C16.0895 6.06299 15.7316 6.30143 15.5648 6.64721L13.1448 6.13455C13.0732 6.12252 13.0016 6.13455 12.9539 6.17033C12.8943 6.20611 12.8586 6.26564 12.8468 6.33721L12.1074 9.8183C10.5577 9.86611 9.16273 10.331 8.14945 11.0583C7.87653 10.7976 7.51349 10.6524 7.13609 10.653C6.32539 10.653 5.68164 11.3085 5.68164 12.1074C5.68164 12.7035 6.03922 13.2041 6.54008 13.4308C6.51576 13.5766 6.50379 13.7241 6.5043 13.8719C6.5043 16.113 9.11524 17.9372 12.3341 17.9372C15.553 17.9372 18.1639 16.125 18.1639 13.8719C18.1638 13.7241 18.1519 13.5766 18.1281 13.4308C18.6288 13.2041 18.9863 12.6914 18.9863 12.0954ZM8.99586 13.1325C8.99586 12.5603 9.4607 12.0954 10.0332 12.0954C10.6054 12.0954 11.0703 12.5603 11.0703 13.1325C11.0703 13.7048 10.6055 14.1699 10.0332 14.1699C9.46078 14.1816 8.99586 13.7048 8.99586 13.1325ZM14.8019 15.8865C14.0866 16.6019 12.7274 16.6496 12.3341 16.6496C11.9288 16.6496 10.5697 16.5899 9.86609 15.8865C9.75898 15.7792 9.75898 15.6123 9.86609 15.505C9.97344 15.3979 10.1403 15.3979 10.2477 15.505C10.7008 15.9581 11.6545 16.113 12.3341 16.113C13.0137 16.113 13.9792 15.9581 14.4203 15.505C14.5277 15.3979 14.6945 15.3979 14.8019 15.505C14.8972 15.6123 14.8972 15.7792 14.8019 15.8865ZM14.611 14.1817C14.0387 14.1817 13.5739 13.7168 13.5739 13.1446C13.5739 12.5723 14.0387 12.1074 14.611 12.1074C15.1834 12.1074 15.6483 12.5723 15.6483 13.1446C15.6483 13.7047 15.1834 14.1817 14.611 14.1817Z\" fill=\"#000\"/></svg>";

struct AboutStrings {
    contact_title: &'static str,
    contact_website: &'static str,
    contact_community: &'static str,
    community_title: &'static str,
    legal_title: &'static str,
    legal_privacy: &'static str,
    legal_tos: &'static str,
}

const ABOUT_EN: AboutStrings = AboutStrings {
    contact_title: "Contact us",
    contact_website: "Official website",
    contact_community: "AFFiNE community",
    community_title: "Communities",
    legal_title: "Legal Info",
    legal_privacy: "Privacy",
    legal_tos: "Terms of use",
};

const ABOUT_ZH_HANS: AboutStrings = AboutStrings {
    contact_title: "联系我们",
    contact_website: "官网",
    contact_community: "AFFiNE 社区",
    community_title: "社区",
    legal_title: "法律信息",
    legal_privacy: "隐私",
    legal_tos: "使用条款",
};

const ABOUT_ZH_HANT: AboutStrings = AboutStrings {
    contact_title: "聯絡我們",
    contact_website: "官方網站",
    contact_community: "AFFiNE 社群",
    community_title: "社群",
    legal_title: "法律資訊",
    legal_privacy: "隱私",
    legal_tos: "使用條款",
};

const ABOUT_JA: AboutStrings = AboutStrings {
    contact_title: "お問い合わせ",
    contact_website: "公式サイト",
    contact_community: "AFFiNEコミュニティ",
    community_title: "コミュニティ",
    legal_title: "法的情報",
    legal_privacy: "プライバシー",
    legal_tos: "利用規約",
};

const ABOUT_KO: AboutStrings = AboutStrings {
    contact_title: "문의하기",
    contact_website: "공식 웹사이트",
    contact_community: "AFFiNE 커뮤니티",
    community_title: "커뮤니티",
    legal_title: "법적 정보",
    legal_privacy: "개인정보 보호",
    legal_tos: "이용 약관",
};

const ABOUT_FR: AboutStrings = AboutStrings {
    contact_title: "Contactez-nous",
    contact_website: "Site officiel",
    contact_community: "Communauté AFFiNE",
    community_title: "Communautés",
    legal_title: "Mentions légales",
    legal_privacy: "Confidentialité",
    legal_tos: "Conditions générales d'utilisation",
};

const ABOUT_DE: AboutStrings = AboutStrings {
    contact_title: "Kontaktiere uns",
    contact_website: "Offizielle Website",
    contact_community: "AFFiNE Community",
    community_title: "Communities",
    legal_title: "Rechtliche Infos",
    legal_privacy: "Datenschutz",
    legal_tos: "Nutzungsbedingungen",
};

const ABOUT_ES: AboutStrings = AboutStrings {
    contact_title: "Contáctanos",
    contact_website: "Página web oficial",
    contact_community: "Comunidad de AFFiNE",
    community_title: "Comunidades",
    legal_title: "Información Legal",
    legal_privacy: "Privacidad",
    legal_tos: "Términos de Uso",
};

const ABOUT_PT_BR: AboutStrings = AboutStrings {
    contact_title: "Entre em contato conosco",
    contact_website: "Site oficial",
    contact_community: "Comunidade AFFiNE",
    community_title: "Comunidades",
    legal_title: "Informações Legais",
    legal_privacy: "Privacidade",
    legal_tos: "Termos de uso",
};

fn about_strings(language_code: &str) -> &'static AboutStrings {
    match Locale::parse(language_code) {
        Locale::ZhHans => &ABOUT_ZH_HANS,
        Locale::ZhHant => &ABOUT_ZH_HANT,
        Locale::Ja => &ABOUT_JA,
        Locale::Ko => &ABOUT_KO,
        Locale::Fr => &ABOUT_FR,
        Locale::De => &ABOUT_DE,
        Locale::Es => &ABOUT_ES,
        Locale::PtBr => &ABOUT_PT_BR,
        _ => &ABOUT_EN,
    }
}

struct CommunityItem {
    id: &'static str,
    name: &'static str,
    url: &'static str,
    icon_svg: &'static str,
}

const COMMUNITY: &[CommunityItem] = &[
    CommunityItem {
        id: "desktop.settings.about.github",
        name: "GitHub",
        url: "https://github.com/toeverything/AFFiNE",
        icon_svg: icons::GITHUB.svg,
    },
    CommunityItem {
        id: "desktop.settings.about.x",
        name: "X",
        url: "https://twitter.com/AffineOfficial",
        icon_svg: X_ICON_SVG,
    },
    CommunityItem {
        id: "desktop.settings.about.discord",
        name: "Discord",
        url: "https://affine.pro/redirect/discord",
        icon_svg: DISCORD_ICON_SVG,
    },
    CommunityItem {
        id: "desktop.settings.about.youtube",
        name: "YouTube",
        url: "https://www.youtube.com/@affinepro",
        icon_svg: YOUTUBE_ICON_SVG,
    },
    CommunityItem {
        id: "desktop.settings.about.reddit",
        name: "Reddit",
        url: "https://www.reddit.com/r/Affine/",
        icon_svg: REDDIT_ICON_SVG,
    },
];

fn link_setting_row(
    id: &'static str,
    label: &'static str,
    url: &'static str,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let stop = focus_stop(id, stops, window, app);
    let focused = stop.handle.is_focused(window);
    let keyboard = window.last_input_was_keyboard();
    let click_focus = stop.handle.clone();
    let key_stop = stop.clone();
    let row = div()
        .id(id)
        .snapshot(ui::snap_id!("{id}"), Some(MODAL_ID))
        .snapshot_focused(focused)
        .snapshot_text(label)
        .track_focus(&stop.handle)
        .relative()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .mx(px(-8.0))
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if focused && keyboard {
            palette.accent
        } else {
            ui::transparent_black()
        })
        .hover(move |style| style.bg(palette.hover_overlay))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, app| {
            window.focus(&click_focus, app);
        })
        .on_click(move |_, _, app| app.open_url(url))
        .on_key_down(move |event, window, app| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space")
                && !event.keystroke.modifiers.modified()
            {
                key_stop.reveal(window);
                app.open_url(url);
                window.prevent_default();
                app.stop_propagation();
            }
        })
        .child(stop.probe())
        .child(
            div()
                .min_w_0()
                .text_size(px(14.0))
                .line_height(px(22.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(label),
        )
        .child(
            svg()
                .data(icons::ARROW_RIGHT_SMALL.svg.as_bytes())
                .size(px(16.0))
                .flex_shrink(0.0)
                .text_color(palette.text_secondary),
        );
    div().child(row)
}

fn community_card(
    item: &'static CommunityItem,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let stop = focus_stop(item.id, stops, window, app);
    let focused = stop.handle.is_focused(window);
    let keyboard = window.last_input_was_keyboard();
    let click_focus = stop.handle.clone();
    let key_stop = stop.clone();
    let url = item.url;
    let card = div()
        .id(item.id)
        .snapshot(ui::snap_id!("{}", item.id), Some(MODAL_ID))
        .snapshot_focused(focused)
        .snapshot_text(item.name)
        .track_focus(&stop.handle)
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if focused && keyboard {
            palette.accent
        } else {
            palette.border
        })
        .hover(move |style| style.bg(palette.hover_overlay))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, app| {
            window.focus(&click_focus, app);
        })
        .on_click(move |_, _, app| app.open_url(url))
        .on_key_down(move |event, window, app| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space")
                && !event.keystroke.modifiers.modified()
            {
                key_stop.reveal(window);
                app.open_url(url);
                window.prevent_default();
                app.stop_propagation();
            }
        })
        .child(stop.probe())
        .child(
            svg()
                .data(item.icon_svg.as_bytes())
                .size(px(24.0))
                .flex_shrink(0.0)
                .text_color(palette.text_primary),
        )
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(palette.text_primary)
                .whitespace_nowrap()
                .child(item.name),
        );
    div().flex_1().min_w(px(76.0)).child(card)
}

impl SettingsModal {
    pub(super) fn about_sections(
        &self,
        t: &SettingsStrings,
        stops: &mut FocusStops,
        window: &mut Window,
        app: &mut App,
    ) -> Vec<Div> {
        let palette = self.palette;
        let state = self.shell.read(app).state();
        let web = cfg!(target_family = "wasm") || state.web_chrome;
        let about = about_strings(&state.display_language);
        let versions = [("app", "AFFiNE"), ("editor", t.editor_version)]
            .into_iter()
            .map(|(id, name)| {
                setting_row(name, APP_VERSION, palette)
                    .snapshot(
                        ui::snap_id!("desktop.settings.about.version.{id}"),
                        Some(MODAL_ID),
                    )
                    .snapshot_text(ui::snap_id!("{name}\n{APP_VERSION}"))
            })
            .chain(std::iter::once(
                setting_row(
                    "Updates",
                    if web {
                        "Updates are managed by this site."
                    } else {
                        "Automatic updates are unavailable in this build."
                    },
                    palette,
                )
                .snapshot(
                    ui::snap_id!("desktop.settings.about.updates"),
                    Some(MODAL_ID),
                ),
            ));
        let contact: Vec<_> = [
            (
                "desktop.settings.about.website",
                about.contact_website,
                "https://affine.pro",
            ),
            (
                "desktop.settings.about.community",
                about.contact_community,
                "https://affine.pro/redirect/discord",
            ),
        ]
        .into_iter()
        .map(|(id, label, url)| link_setting_row(id, label, url, palette, stops, window, app))
        .collect();
        let community_cards: Vec<_> = COMMUNITY
            .iter()
            .map(|item| community_card(item, palette, stops, window, app))
            .collect();
        let community_grid = div()
            .flex()
            .flex_wrap()
            .gap(px(10.0))
            .children(community_cards);
        let legal: Vec<_> = [
            (
                "desktop.settings.about.privacy",
                about.legal_privacy,
                "https://affine.pro/privacy",
            ),
            (
                "desktop.settings.about.terms",
                about.legal_tos,
                "https://affine.pro/terms",
            ),
        ]
        .into_iter()
        .map(|(id, label, url)| link_setting_row(id, label, url, palette, stops, window, app))
        .collect();
        vec![
            section(Some(t.version_section), versions, palette),
            section(Some(about.contact_title), contact, palette),
            section(Some(about.community_title), [community_grid], palette),
            section(Some(about.legal_title), legal, palette),
        ]
    }
}

#[cfg(test)]
mod tests {
    use ui_tokens::ThemeMode;

    use super::*;
    use crate::settings_modal::{pages::Page, tests::Session};

    #[test]
    fn about_renders_contact_community_cards_and_legal_rows() {
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            let app = Session::new(1280, 800, theme);
            app.click(Page::About.id());
            app.shell(|_, _, cx| cx.notify());
            app.window.request_frame();
            app.shell(|_, window, _| {
                let snap = window.frame_snapshot();
                let violations: Vec<_> = ui::audit_frame_snapshot(snap)
                    .into_iter()
                    .filter(|v| v.element_id.starts_with("desktop.settings."))
                    .collect();
                assert_eq!(violations, Vec::new(), "{theme:?}");
                for id in [
                    "desktop.settings.about.website",
                    "desktop.settings.about.community",
                    "desktop.settings.about.github",
                    "desktop.settings.about.x",
                    "desktop.settings.about.discord",
                    "desktop.settings.about.youtube",
                    "desktop.settings.about.reddit",
                    "desktop.settings.about.privacy",
                    "desktop.settings.about.terms",
                ] {
                    assert!(snap.elements.contains_key(id), "missing {id} in {theme:?}");
                }
            });
        }
    }

    #[test]
    fn about_strings_cover_all_supported_languages() {
        for lang in crate::settings_modal::language::supported_languages() {
            if !crate::settings_modal::i18n::has_translation(lang.code)
                || lang.code.eq_ignore_ascii_case("en")
            {
                continue;
            }
            let s = about_strings(lang.code);
            assert_ne!(s.contact_title, ABOUT_EN.contact_title, "{}", lang.code);
            assert_ne!(s.legal_title, ABOUT_EN.legal_title, "{}", lang.code);
            assert_ne!(s.legal_privacy, ABOUT_EN.legal_privacy, "{}", lang.code);
        }
    }
}
