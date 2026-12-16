use super::*;
#[cfg(windows)]
#[path = "desktop.rs"]
mod desktop;
#[cfg(not(windows))]
mod desktop {
    use super::*;
    pub fn outlook(_: &std::path::Path) -> bool {
        false
    }
    pub fn windows_for(_: usize) -> Vec<Target> {
        vec![]
    }
    pub fn snapshot(_: &Target) -> Option<image::RgbaImage> {
        None
    }
}

#[derive(PartialEq)]
struct Target {
    handle: usize,
    pid: u32,
    profile: usize,
    exe: String,
    title: String,
}

fn gmail(raw: &[u8]) -> Option<String> {
    let msg = mail_parser::MessageParser::default().parse(raw)?;
    let id = msg.message_id()?;
    if id.len() > 512
        || !id.contains('@')
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_+@=".contains(&c))
    {
        return None;
    }
    let query: String =
        url::form_urlencoded::byte_serialize(format!("rfc822msgid:{id}").as_bytes()).collect();
    Some(format!("https://mail.google.com/mail/#search/{query}"))
}

impl Doc {
    pub(super) fn handoff(&mut self, ui: &mut Ui, profile: usize, status: &mut String) {
        if profile == 2 && ui.button("Find in Gmail ↗").clicked() {
            let search = self.eml.then(|| gmail(&self.msg.raw)).flatten();
            let warning = if search.is_some() {
                "Open Gmail in your browser and search by Message-ID? Google will receive the ID. The email body stays local. If the delivery used a different ID, search by subject in Gmail."
            } else {
                "Open Gmail in your browser? Locate the delivered message in your account. MailDeck will not upload the file."
            };
            if confirm("Open Gmail?", warning) {
                let url = search.as_deref().unwrap_or("https://mail.google.com/mail/");
                *status = if webbrowser::open(url).is_ok() {
                    "Open the message in Gmail, then choose Capture window."
                } else {
                    "Open Gmail manually in your browser."
                }
                .into();
            }
        }
        if profile == 1
            && ui
                .add_enabled(self.eml, Button::new("Open in New Outlook ↗"))
                .on_disabled_hover_text("Import an EML file or open a received email.")
                .clicked()
            && confirm(
                "Open this EML in New Outlook?",
                "This hands the message to Microsoft Outlook. Outlook may contact Microsoft and load remote images according to its own settings. MailDeck will not send the message.",
            )
        {
            let result = (|| {
                if self.outlook_file.is_none() {
                    let mut tmp = tempfile::Builder::new()
                        .prefix("Newsletter-")
                        .suffix(".eml")
                        .tempfile()
                        .ok()?;
                    std::io::Write::write_all(&mut tmp, &self.msg.raw).ok()?;
                    self.outlook_file = Some(tmp.into_temp_path());
                }
                Some(desktop::outlook(self.outlook_file.as_ref()?))
            })();
            *status=if result==Some(true){"Open the message in New Outlook, then choose Capture window."}else{"Could not launch New Outlook. Open the EML using Open with → Outlook, then capture the window."}.into();
        }
    }
}

pub struct Picker {
    doc: usize,
    profile: usize,
    choices: Vec<Target>,
    rx: Option<mpsc::Receiver<Option<image::RgbaImage>>>,
    shot: Option<(image::RgbaImage, TextureHandle)>,
    selection: Option<[u32; 4]>,
    error: String,
}
fn pixel_rect(selection: Rect, display: Rect, size: [u32; 2]) -> Option<[u32; 4]> {
    let clipped = selection.intersect(display);
    if !clipped.is_positive() || !display.is_positive() {
        return None;
    }
    let scaled = |p: Pos2| {
        let v = (p - display.min) / display.size();
        [
            (v.x * size[0] as f32).round() as u32,
            (v.y * size[1] as f32).round() as u32,
        ]
    };
    let [x, y] = scaled(clipped.min);
    let [r, b] = scaled(clipped.max);
    (r > x && b > y && r <= size[0] && b <= size[1]).then(|| [x, y, r - x, b - y])
}
impl Picker {
    pub fn new(doc: usize, profile: usize) -> Self {
        Self {
            doc,
            profile,
            choices: desktop::windows_for(profile),
            rx: None,
            shot: None,
            selection: None,
            error: String::new(),
        }
    }
    pub fn show(&mut self, ctx: &Context, docs: &mut [Doc]) -> bool {
        let Some(doc) = docs.get_mut(self.doc) else {
            return false;
        };
        let mut close = false;
        let modal=Modal::new(Id::new("window-picker")).show(ctx,|ui|{
            ui.heading(format!("Capture · {}",PROFILES[self.profile].0));
            ui.label("Check the message and crop out unrelated mail. Only the selected area will be kept in this session.");
            if let Some(rx)=&self.rx{
                match rx.try_recv(){
                    Ok(Some(image))=>{
                        let size=[image.width() as usize,image.height() as usize];
                        if *size.iter().max().unwrap()>ctx.input(|i|i.max_texture_side){
                            self.error="Window too large. Resize it or attach a screenshot.".into();
                        }else{
                            let texture=ctx.load_texture("Window preview", ColorImage::from_rgba_unmultiplied(size,&image), TextureOptions::LINEAR);
                            self.shot=Some((image,texture));
                        }
                        self.rx=None;
                    }
                    Err(mpsc::TryRecvError::Empty)=>{ui.spinner();}
                    _=>{self.rx=None;self.error="Capture unavailable. Restore the window and retry, or import a screenshot.".into();}
                }
            }else if self.shot.is_none(){
                ui.set_max_width(620.);
                ui.label(if self.profile==2 {"Select a browser window with Gmail in its active tab. MailDeck cannot verify the website or message."}else{"Select the Outlook window showing your newsletter."});
                if self.choices.is_empty(){ui.label("No matching window. Open the message and leave its window unminimized.");}
                ScrollArea::vertical().max_height(280.).show(ui,|ui|{
                    for (i,t) in self.choices.iter().enumerate(){
                        if ui.add(Button::new(format!("{}   ·   {}",t.exe,t.title)).truncate()).clicked(){
                            let t=self.choices.remove(i);
                            let (tx,rx)=mpsc::channel();
                            self.rx=Some(rx);
                            self.error.clear();
                            let ctx=ctx.clone();
                            std::thread::spawn(move||{
                                let _=tx.send(desktop::snapshot(&t));ctx.request_repaint();
                            });
                            break;
                        }
                    }
                });
                if ui.button("Refresh windows").clicked(){self.choices=desktop::windows_for(self.profile);}
            }
            if let Some((image,texture))=&self.shot{
                ui.label("Drag around the newsletter to select it. Confirm that the crop contains the intended message.");
                let size=texture.size_vec2();
                let room=ctx.content_rect().size()-vec2(90.,235.);
                let zoom=(room.x/size.x).min(room.y/size.y).clamp(0.01,1.);
                let r=ui.add(Image::new((texture.id(),size*zoom)).sense(Sense::drag()));
                if r.dragged() && let Some(origin)=ctx.input(|i|i.pointer.press_origin()) && let Some(end)=r.interact_pointer_pos(){
                    self.selection=pixel_rect(Rect::from_two_pos(origin,end),r.rect,[image.width(),image.height()]);
                }
                if let Some([x,y,w,h])=self.selection{
                    let sel=Rect::from_min_size(r.rect.min+vec2(x as f32,y as f32)*zoom,vec2(w as f32,h as f32)*zoom);
                    ui.painter().rect_stroke(sel,0,(2.,ACCENT),StrokeKind::Inside);
                    {
                        let replace=doc.evidence.texture_for(self.profile).is_some();
                        if ui.button(format!("{} crop · {w} × {h} px",if replace{"Replace screenshot with"}else{"Use"})).clicked(){
                            let crop=image::imageops::crop_imm(image,x,y,w,h).to_image();
                            match doc.evidence.install_crop(self.profile,crop,ctx){
                                Ok(())=>close=true,
                                Err(e)=>self.error=e
                            }
                        }
                    }
                }else{ui.label("Select a region to continue.");}
            }
            if !self.error.is_empty(){ui.colored_label(ui.visuals().error_fg_color,&self.error);}
            if ui.button("Cancel").clicked(){close=true;}
        });
        !close && !modal.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gmail_only_uses_message_id() {
        let url = gmail(b"Message-ID: <abc+1@example.org>\r\nSubject: confidential\r\n\r\nprivate")
            .unwrap();
        assert_eq!(
            url,
            "https://mail.google.com/mail/#search/rfc822msgid%3Aabc%2B1%40example.org"
        );
        assert!(gmail(b"Subject: test\r\n\r\nbody").is_none());
    }
    #[test]
    fn scale_crop_to_native_pixels() {
        assert_eq!(
            pixel_rect(
                Rect::from_two_pos(pos2(0., 25.), pos2(310., 139.)),
                Rect::from_min_size(pos2(10., 25.), vec2(450., 200.)),
                [900, 400]
            ),
            Some([0, 0, 600, 228])
        );
    }
}
