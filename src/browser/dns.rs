// Point WebKit at the Secure DNS proxy
use super::Browser;
use crate::dns::{proxy, server};
use gtk::glib::{prelude::ObjectExt, translate::ToGlibPtr};
use webkit2gtk::{
    AuthenticationRequest, AuthenticationRequestExt, Credential, CredentialPersistence,
    NetworkProxyMode, NetworkProxySettings, WebContextExt, WebViewExt, WebsiteDataManagerExt,
};
use webkit2gtk_sys as ffi;

// `authenticate` is not wrapped by the Rust bindings
fn answer(request: &AuthenticationRequest, credential: &Credential) {
    let credential: *const ffi::WebKitCredential = credential.to_glib_none().0;
    // SAFETY: both objects are alive, and WebKit copies the credential
    unsafe {
        ffi::webkit_authentication_request_authenticate(
            request.to_glib_none().0,
            credential.cast_mut(),
        );
    }
}

impl Browser {
    // Answer the password request of our own proxy, and of nothing else
    pub(super) fn connect_proxy_password(&self, engine: &webkit2gtk::WebView) {
        engine.connect_authenticate(|_, request| {
            let Some((port, password)) = proxy() else {
                return false;
            };
            if !request.is_for_proxy()
                || request.is_retry()
                || request.host().as_deref() != Some("127.0.0.1")
                || request.port() != u32::from(port)
            {
                return false;
            }
            let session = CredentialPersistence::ForSession;
            answer(request, &Credential::new("luxline", password, session));
            true
        });
    }

    pub(super) fn apply_dns(&self, engine: &webkit2gtk::WebView) {
        let Some(data) = engine.context().and_then(|c| c.website_data_manager()) else {
            return;
        };
        let proxy = server().and_then(|_| proxy());
        let port = proxy.map(|(port, _)| port);
        // Setting the proxy again cuts every open connection, downloads included,
        // and this runs after each page load: only touch it when it changes
        const APPLIED: &str = "luxline-proxy-port";
        // SAFETY: this key is only ever stored with the type Option<u16>
        let applied = unsafe { data.data::<Option<u16>>(APPLIED).map(|p| *p.as_ref()) };
        if applied.unwrap_or(None) == port {
            return;
        }
        unsafe { data.set_data(APPLIED, port) };
        match proxy {
            Some((port, _)) => {
                // The password is given in `connect_proxy_password`, not in this
                // address: WebKit then mixes up plain HTTP requests
                let url = format!("http://127.0.0.1:{port}");
                let mut proxy = NetworkProxySettings::new(Some(&url), &[]);
                data.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
            }
            None => data.set_network_proxy_settings(NetworkProxyMode::Default, None),
        }
    }
}
