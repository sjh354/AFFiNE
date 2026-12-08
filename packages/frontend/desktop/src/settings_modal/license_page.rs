//! The read-only `License` page of a self-hosted workspace that the account owns. It shows the
//! installed license or that none is active, and has no buttons that change the license.

use affine_client::remote::WorkspaceLicense;
use ui::{App, Div, FontWeight, InteractiveElement, ParentElement, Styled, Window, div, px};

use super::{
    MODAL_ID, SettingsModal,
    billing_format::{Tone, format_day, interval_name, license_variant, plan_name},
    billing_page::{BillingView, card, loading, secondary_line, tag},
    controls::{FocusStops, section},
    i18n::BillingStrings,
};
use crate::{
    DesktopFlexExt as _, DesktopPalette,
    cloud::{BillingEntry, BillingTarget},
};

const PREFIX: &str = "desktop.settings.license";

/// One `name: value` line of the license card.
fn fact(label: &'static str, value: String, palette: DesktopPalette) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(px(12.0))
        .text_size(px(13.0))
        .line_height(px(22.0))
        .child(div().text_color(palette.text_secondary).child(label))
        .child(div().min_w_0().truncate().child(value))
}

fn license_card(license: &WorkspaceLicense, b: &BillingStrings, palette: DesktopPalette) -> Div {
    let expires = license
        .expired_at_ms
        .map_or_else(|| b.never_expires.to_owned(), format_day);
    let seats = b.seats_value.replace("{n}", &license.quantity.to_string());
    card(format!("{PREFIX}.card").into(), palette)
        .snapshot_text(format!("{seats} · {expires}"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .pb(px(4.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .line_height(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(plan_name(
                            affine_client::remote::CloudPlan::SelfHostedTeam,
                            b,
                        )),
                )
                .child(tag(
                    license_variant(license.variant.as_ref(), b),
                    Tone::Neutral,
                    palette,
                )),
        )
        .child(fact(b.seats, seats, palette))
        .child(fact(
            b.billing_period,
            interval_name(&license.interval, b).to_owned(),
            palette,
        ))
        .child(fact(
            b.installed,
            format_day(license.installed_at_ms),
            palette,
        ))
        .child(fact(
            b.validated,
            format_day(license.validated_at_ms),
            palette,
        ))
        .child(fact(b.expires, expires, palette))
}

impl SettingsModal {
    pub(super) fn license_sections(
        &self,
        view_token: u64,
        b: &'static BillingStrings,
        stops: &mut FocusStops,
        window: &mut Window,
        app: &mut App,
    ) -> Vec<Div> {
        let palette = self.palette;
        let shell = self.shell.read(app);
        let Some(key) = shell.license_key() else {
            return Vec::new();
        };
        let entry = &shell.cloud.billing.license;
        let stale = BillingEntry::needs_read(entry, &key, view_token, shell.cloud_now_ms());
        let view = BillingView::of(BillingEntry::of(entry, &key));
        if stale {
            self.shell.update(app, |shell, cx| {
                shell.fetch_billing(BillingTarget::License, 0, view_token, cx)
            });
        }
        let Some(view) = view else {
            return vec![section(
                Some(b.license_section),
                [loading(PREFIX, b, palette)],
                palette,
            )];
        };
        let mut rows = Vec::new();
        if let Some(error) = &view.error {
            rows.push(self.error_row(
                PREFIX,
                (BillingTarget::License, view_token),
                &view,
                error,
                b,
                stops,
                window,
                app,
            ));
        }
        match &view.data {
            Some((_, Some(license))) => rows.push(license_card(license, b, palette)),
            Some((_, None)) => rows.push(
                div()
                    .snapshot(ui::snap_id!("{PREFIX}.none"), Some(MODAL_ID))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(b.no_license))
                    .child(secondary_line(b.no_license_desc, palette)),
            ),
            None if view.error.is_none() => rows.push(loading(PREFIX, b, palette)),
            None => {}
        }
        vec![section(Some(b.license_section), rows, palette)]
    }
}
