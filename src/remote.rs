//! Document-scoped, opt-in downloads. Never share the inbox client or credentials.
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use reqwest::{Url, blocking::Client};
use std::{
    collections::HashMap,
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

pub fn parse(raw: &str) -> Option<Url> {
    if raw.is_empty() || raw.len() > 8192 {
        return None;
    }
    let url = if raw.starts_with("//") {
        Url::parse(&format!("https:{raw}"))
    } else {
        Url::parse(raw)
    }
    .ok()?;
    let host = url.domain()?;
    (url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && host.contains('.')
        && !host.ends_with('.')
        && !host.ends_with(".local")
        && !host.ends_with(".localhost"))
    .then_some(url)
}

fn public(ip: IpAddr) -> bool {
    // Pin public IPv4 addresses so connecting cannot resolve a different address.
    let IpAddr::V4(ip) = ip else { return false };
    !matches!(
        ip.octets(),
        [0 | 10 | 127 | 224..=255, ..]
            | [100, 64..=127, ..]
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0 | 168, ..]
            | [192, 88, 99, _]
            | [198, 18 | 19, ..]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
    )
}

fn client(host: &str) -> Option<Client> {
    let addresses: Vec<_> = (host, 443)
        .to_socket_addrs()
        .ok()?
        .filter(|a| public(a.ip()))
        .take(8)
        .collect();
    if addresses.is_empty() {
        return None;
    }
    Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .resolve_to_addrs(host, &addresses)
        .timeout(Duration::from_secs(12))
        .connect_timeout(Duration::from_secs(5))
        .user_agent(concat!("MailDeck/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()
}

#[derive(Default)]
struct Loader {
    clients: HashMap<String, Option<Client>>,
    bytes: usize,
    pixels: usize,
}
impl Loader {
    fn fetch(&mut self, raw: &str, stop: &AtomicBool) -> Download {
        let mut url = parse(raw).ok_or("Not a public HTTPS URL")?;
        for _ in 0..4 {
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            if self.bytes >= 40 * 1024 * 1024 || self.pixels >= 24_000_000 {
                return Err("Message image budget reached".into());
            }
            let host = url.domain().ok_or("Invalid host")?;
            if self.clients.len() >= 16 && !self.clients.contains_key(host) {
                return Err("Too many image hosts".into());
            }
            let http = self
                .clients
                .entry(host.to_owned())
                .or_insert_with(|| client(host))
                .as_ref()
                .ok_or("No public IPv4 address or connection unavailable")?;
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let response = http
                .get(url.clone())
                .header("Accept", "image/png,image/jpeg,image/webp,image/gif")
                .send()
                .map_err(|e| {
                    if e.is_timeout() {
                        "Timeout"
                    } else {
                        "HTTPS request failed"
                    }
                })?;
            if response.status().is_redirection() {
                let next = url
                    .join(
                        response
                            .headers()
                            .get("location")
                            .and_then(|v| v.to_str().ok())
                            .ok_or("Missing redirect")?,
                    )
                    .map_err(|_| "Invalid redirect")?;
                url = parse(next.as_str()).ok_or("Redirect blocked by image policy")?;
                continue;
            }
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status()));
            }
            let limit = (40 * 1024 * 1024 - self.bytes).min(10 * 1024 * 1024) as u64;
            if response.content_length().is_some_and(|n| n > limit) {
                return Err("Image exceeds download budget".into());
            }
            let mut bytes = Vec::new();
            let result = response.take(limit + 1).read_to_end(&mut bytes);
            self.bytes += bytes.len();
            result.map_err(|_| "Incomplete download")?;
            if bytes.len() as u64 > limit {
                return Err("Image exceeds download budget".into());
            }
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let image = crate::assets::remote(bytes.clone())?;
            if self.pixels + image.pixels.len() > 24_000_000 {
                return Err("Message exceeds 24 MP of image previews".into());
            }
            self.pixels += image.pixels.len();
            return Ok((image, bytes.into()));
        }
        Err("Too many redirects".into())
    }
}

type Download = Result<(ColorImage, Arc<[u8]>), String>;
type ResultImage = (String, Download);
#[derive(Default)]
pub struct Images {
    pub failures: Vec<(String, String)>,
    pub enabled: bool,
    pub consented: bool,
    pub sources: crate::browser::Sources,
    textures: HashMap<String, TextureHandle>,
    rx: Option<mpsc::Receiver<ResultImage>>,
    stop: Arc<AtomicBool>,
    total: usize,
    done: usize,
}
impl Drop for Images {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Images {
    #[cfg(test)]
    pub fn seed_test_image(&mut self, ctx: &Context, url: &str) {
        self.consented = true;
        self.textures.insert(
            url.into(),
            ctx.load_texture(
                "test",
                ColorImage::filled([2, 2], eframe::egui::Color32::WHITE),
                TextureOptions::LINEAR,
            ),
        );
    }
    pub fn visible(&self) -> Option<&HashMap<String, TextureHandle>> {
        self.enabled.then_some(&self.textures)
    }
    pub fn pending(&self) -> bool {
        self.enabled && self.done < self.total
    }
    pub fn status(&self) -> String {
        if !self.enabled {
            return "Remote images blocked".into();
        }
        if self.done < self.total {
            return format!("Loading images {}/{}", self.done, self.total);
        }
        format!("{}/{} images loaded", self.textures.len(), self.total)
    }
    pub fn hide(&mut self) {
        self.enabled = false;
        self.stop.store(true, Ordering::Relaxed);
        self.rx = None;
    }
    pub fn show(&mut self, mut urls: Vec<String>, ctx: &Context) {
        self.failures.clear();
        self.enabled = true;
        self.consented = true;
        self.total = urls.len();
        self.done = self.textures.len();
        urls.retain(|u| !self.textures.contains_key(u));
        if urls.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(2);
        self.rx = Some(rx);
        self.stop = Arc::default();
        let stop = self.stop.clone();
        let pixels = self
            .textures
            .values()
            .map(|t| t.size()[0] * t.size()[1])
            .sum();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut loader = Loader {
                pixels,
                ..Default::default()
            };
            for url in urls {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let image = loader.fetch(&url, &stop);
                if tx.send((url, image)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }
    pub fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.rx {
            while let Ok((url, image)) = rx.try_recv() {
                self.done += 1;
                match image {
                    Err(reason) => self.failures.push((url, reason)),
                    Ok((image, bytes)) => {
                        self.sources.insert(url.clone(), bytes);
                        self.textures.insert(
                            url,
                            ctx.load_texture("Newsletter image", image, TextureOptions::LINEAR),
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_targets() {
        for url in [
            "http://example.org/a",
            "https://example.org:3000/a",
            "https://user@example.org/x",
            "https://127.0.0.1/",
            "https://[::1]/",
            "file:///test",
            "https://router.local/",
        ] {
            assert!(parse(url).is_none());
        }
        for ip in [
            "127.0.0.1",
            "100.64.0.1",
            "192.168.1.1",
            "172.16.30.1",
            "169.254.169.254",
            "10.0.0.1",
            "::1",
        ] {
            assert!(!public(ip.parse().unwrap()));
        }
        assert!(public("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn only_visible_images_and_backgrounds() {
        let tree = crate::layout::Layout::parse(
            r#"<div style="background-image:url('https://example.org/Foo.png?X=AbC')"><img src="//example.org/a.jpg"><img src="//example.org/a.jpg"><a href="https://example.org/link">Visit</a><img hidden src="https://example.org/no"><img src="cid:x"></div>"#,
            "",
        );
        assert_eq!(
            tree.image_urls(),
            ["https://example.org/Foo.png?X=AbC", "//example.org/a.jpg"]
        );
    }
    #[test]
    fn high_resolution_cover_is_scaled_down() {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2200, 2400)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let image = crate::assets::remote(bytes.into_inner()).unwrap();
        assert_eq!(image.size[1], 2048);
        assert!(image.size[0] < 2048);
    }

    #[test]
    fn hide_cancels_and_retains_session_cache() {
        let ctx = Context::default();
        let mut images = Images::default();
        assert!(images.visible().is_none());
        let url = "https://example.org/a.jpg".to_owned();
        let photo = crate::assets::remote(include_bytes!("chair.jpg").to_vec()).unwrap();
        images.textures.insert(
            url.clone(),
            ctx.load_texture("photo", photo, TextureOptions::LINEAR),
        );
        images.show(vec![url], &ctx);
        assert!(images.rx.is_none());
        assert_eq!(images.visible().unwrap().len(), 1);
        images.hide();
        assert!(images.stop.load(Ordering::Relaxed));
        assert!(images.visible().is_none());
        assert!(!Images::default().consented);
    }
}
