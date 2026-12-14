//! The settings of the S3 extension: the bucket, where it is, the account's keys,
//! how often it is also synced.

use super::*;

/// A text setting of the extension: its id, label key, placeholder, whether it is
/// hidden as typed, and where it is in the settings.
type Field = (&'static str, &'static str, &'static str, bool, fn(&Prefs) -> String, fn(&mut Prefs, String));

const FIELDS: [Field; 6] = [
    ("s3-endpoint", "s3_endpoint", "https://s3.fr-par.scw.cloud", false, |p| p.s3.endpoint.clone(), |p, v| p.s3.endpoint = v),
    ("s3-region", "s3_region", "us-east-1", false, |p| p.s3.region.clone(), |p, v| p.s3.region = v),
    ("s3-bucket", "s3_bucket", "", false, |p| p.s3.bucket.clone(), |p, v| p.s3.bucket = v),
    ("s3-prefix", "s3_prefix", "", false, |p| p.s3.prefix.clone(), |p, v| p.s3.prefix = v),
    ("s3-access-key", "s3_access_key", "", false, |p| p.s3.access_key.clone(), |p, v| p.s3.access_key = v),
    ("s3-secret-key", "s3_secret_key", "", true, |p| p.s3.secret_key.clone(), |p, v| p.s3.secret_key = v),
];

#[component]
pub(super) fn S3Config(draft: RwSignal<Prefs>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let off = move || !draft.with(|p| p.s3.enabled);
    view! {
        {FIELDS.iter().map(|&(id, label, placeholder, secret, get, set)| view! {
            <div class="setting-row setting-sub">
                <label for=id>{move || t(label, lang())}</label>
                <input id=id type=if secret { "password" } else { "text" } class="setting-input" spellcheck="false" autocomplete="off"
                    prop:disabled=off placeholder=placeholder
                    prop:value=move || draft.with(get)
                    on:input=move |e| draft.update(|p| set(p, event_target_value(&e))) />
            </div>
        }).collect_view()}
        <NumberField draft get=|p| p.s3.minutes set=|p, v| p.s3.minutes = v
            label="s3_sync_minutes" hint="s3_sync_minutes_hint" disabled=|p| !p.s3.enabled />
    }
}
