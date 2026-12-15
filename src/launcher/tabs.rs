impl Menus {
    pub fn library(&mut self, ui:&mut egui::Ui, library:&Library, settings:&mut Settings, jobs:&[Job], waiting:&[Wanted], root:Option<&Path>)->Vec<Action>{
        let mut actions=Vec::new();
        let games:Vec<_>=library.games.iter().filter(|g|edition(g.program_id).is_some() && g.problem.is_none()).collect();
        let game=games.iter().copied().find(|g|g.program_id==self.selected).or_else(||games.first().copied());
        let id=game.map_or(0,|g|g.program_id);
        let red=id==Y_ID;
        let accent=if red {RED}else{BLUE};
        if self.scene.as_ref().is_none_or(|(y,_)|*y!=red) {
            let bytes:&[u8]=if red {include_bytes!("../y.png")} else {include_bytes!("../x.png")};
            let img=image::load_from_memory(bytes).expect("bundled panorama").into_rgba8();
            let pixels=egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
            self.scene=Some((red,ui.ctx().load_texture("Kalos",pixels,egui::TextureOptions::LINEAR)));
        }
        if self.summary.as_ref().is_none_or(|(last,when,_)|*last!=id || when.elapsed().as_secs()>=5) {
            self.summary=Some((id,std::time::Instant::now(),save_status(root,id)));
        }
        let save=self.summary.as_ref().unwrap().2.clone();
        let job=jobs.iter().find(|j|j.program_id==id);
        let queued=waiting.iter().any(|w|w.program_id==id);
        let ready=game.is_some_and(|g|verified(g)&&g.recompiled&&!g.outdated);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(INK)).show(ui,|ui|{
            let size=ui.available_size();
            let scale=(size.x/1280.).min(size.y/720.).max(0.68);
            egui::ScrollArea::both().auto_shrink([false,false]).show(ui,|ui|{
                let (area,_)=ui.allocate_exact_size(vec2(1280.,720.)*scale,egui::Sense::hover());
                let start=area.min+(size-area.size()).max(Vec2::ZERO)*0.5;
                let c=Canvas{ui,origin:start,scale,accent};
                let painter=ui.painter();
                let image_rect=c.rect(0.,65.,1280.,608.);
                painter.image(self.scene.as_ref().unwrap().1.id(),image_rect,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
                if let Ok(Some(texture))=self.background.get(ui.ctx(),settings.background.as_deref()){
                    painter.image(texture.id(),image_rect,cover(image_rect.size(),texture.size()),Color32::from_white_alpha((settings.background_opacity*255.) as u8));
                }
                c.brand();
                if games.iter().any(|g|g.program_id!=id) && c.button(242.,13.,130.,38.,if red {"Switch to X"}else{"Switch to Y"},Glyph::None,false) {
                    self.selected=if red {X_ID}else{Y_ID};
                }
                for (i,(label,x,w)) in [("Home",798.,69.),("Mods",872.,65.),("Saves",942.,66.),("Settings",1013.,87.),("About",1105.,69.)].into_iter().enumerate(){
                    let r=c.rect(x,12.,w,40.);
                    let response=ui.interact(r,ui.id().with(("tab",i)),egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if response.clicked(){self.tab=i;self.rebinding=None;self.rebinding_pad=None;}
                    if self.tab==i || response.hovered() {painter.rect_filled(r,8.,accent.gamma_multiply(0.15));}
                    if self.tab==i {painter.rect_filled(c.rect(x+w/2.-12.,50.,24.,3.),1.,accent);}
                    painter.text(r.center(),Align2::CENTER_CENTER,label,FontId::proportional(14.5*scale),if self.tab==i{accent}else{TEXT});
                }
                for y in [64.,672.] {painter.rect_filled(c.rect(0.,y,1280.,1.),0.,BORDER);}
                let busy=queued || job.is_some_and(|j|!j.stage().finished());
                let status=if library.is_scanning(){"Checking game files…"}else if busy {"Compiling native game code…"}else if job.is_some_and(|j|matches!(j.stage(), Stage::Failed(_))) {"Compilation failed · see Logs in About"}else if ready {"All set · game files checked · game code built"}else if game.is_some_and(verified) {"Game files checked · ready to compile"}else{"Setup required · select a decrypted game and its v1.5 update"};
                painter.circle_filled(c.point(30.,696.),4.*scale,if ready&&!busy{Color32::from_rgb(80,212,147)}else{accent});
                c.text(44.,696.,13.5,TEXT,status);
                let title=edition(id).map_or("Pokémon X & Y",|v|v.0);
                match self.tab {
                    0=>c.home(game,&save,library.is_scanning(),library.games.iter().find_map(|g|g.problem.as_deref()).or_else(||(settings.games.is_some() && game.is_none()).then_some("No supported X or Y base image in this folder.")),job,queued,&mut actions),
                    1|2=>{
                        let mods=self.tab==1;
                        c.text(54.,114.,14.,LILAC,title);
                        c.text(54.,167.,44.,TEXT,if mods{"Mods"}else{"Saves"});
                        if let Some(g)=game {
                            use crate::storage::Operation::*;
                            if mods {
                                let folder=root.map(|dir|zakuro_core::mods::dir(dir,id));
                                let disabled=folder.as_ref().is_some_and(|p|crate::storage::disabled(p).is_dir());
                                let active=folder.as_ref().is_some_and(|p|p.is_dir());
                                c.text(54.,224.,18.,TEXT,if disabled {"Mods disabled"}else if g.modded {"Mods active"}else{"Mod files and textures"});
                                c.text(54.,262.,16.,SOFT,"Installing a set backs up and replaces the current folder.");
                                c.text(54.,289.,16.,SOFT,"Recompile after changing code. Texture changes apply on launch.");
                                if c.button(54.,326.,196.,48.,"Open mods folder",Glyph::Folder,false){actions.push(Action::Mods(id));}
                                if (active||disabled) && !busy && c.button(263.,326.,140.,48.,if disabled {"Enable all"} else {"Disable all"},Glyph::None,false){actions.push(Action::Manage(id,ToggleMods));}
                                if c.button(416.,326.,160.,48.,"Game settings",Glyph::Layers,false){self.game_settings=Some((id,g.name.clone()));}
                                if !busy && !disabled && c.button(54.,405.,243.,60.,"Install a folder…",Glyph::Up,true){actions.push(Action::Manage(id,InstallMods));}
                            }else{
                                c.text(54.,224.,18.,TEXT,&save);
                                c.text(54.,262.,16.,SOFT,"Choose the folder containing main. Imports keep the previous save.");
                                if c.button(54.,305.,196.,60.,"Import save…",Glyph::Up,true){actions.push(Action::Manage(id,Import));}
                                if c.button(264.,311.,144.,48.,"Export folder",Glyph::Disk,false){actions.push(Action::Manage(id,Export));}
                                if c.button(422.,311.,140.,48.,"Open folder",Glyph::Folder,false){actions.push(Action::Saves(id));}
                                c.text(54.,421.,22.,TEXT,"Backups");
                                for (i,(label,op)) in [("Back up now",Backup),("Restore…",Restore),("Open backups",Backups)].into_iter().enumerate(){
                                    if c.button(54.+i as f32*164.,451.,152.,46.,label,Glyph::None,false){actions.push(Action::Manage(id,op));}
                                }
                            }
                        }else if c.button(54.,230.,236.,62.,"Choose folder",Glyph::Folder,true){actions.push(Action::ChooseFolder);}
                    }
                    3=>{
                        painter.rect_filled(image_rect,0.,INK.gamma_multiply(0.91));
                        c.text(54.,115.,32.,TEXT,"Settings");
                        for (i,name) in ["Game files","Graphics","System","Audio","Interface","Keyboard","Controller"].iter().enumerate(){
                            if c.button(54.,157.+i as f32*57.,190.,46.,name,Glyph::None,i==self.section){self.section=i;self.rebinding=None;self.rebinding_pad=None;}
                        }
                        let panel=c.rect(276.,99.,948.,533.);
                        painter.rect_filled(panel,14.,CARD);
                        let mut child=ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(22.*scale)));
                        child.visuals_mut().selection.bg_fill=accent.gamma_multiply(0.45);
                        child.visuals_mut().override_text_color=Some(TEXT);
                        child.spacing_mut().item_spacing=vec2(12.,10.);
                        let before=settings.clone();
                        let section=self.section;
                        egui::ScrollArea::vertical().id_salt(("settings",section)).show(&mut child,|ui|{
                            let own=settings.has_own(id);
                            self.settings_body(ui,settings,own,Some(section),&mut actions);
                        });
                        if before!=*settings {actions.push(Action::Settings);}
                    }
                    _=>{
                        c.text(54.,114.,14.,LILAC,"KALOS   /   DEVELOPMENT BUILD");
                        c.text(54.,167.,44.,TEXT,"PokeXY-Victor");
                        for (i,line) in ["Native AOT only   ·   Zig 0.17.0","Launcher adapted from PokeLA-Victor by RetroPCP","Powered by 3dsrecomp and Zakuro by fearkov","FSR 1 by AMD   ·   Baloo 2 by Ek Type","F10   Touch screen      F11   Fullscreen      Esc   Pause"].iter().enumerate(){c.text(54.,224.+i as f32*38.,17.,SOFT,line);}
                        if c.button(54.,438.,178.,54.,"Logs folder",Glyph::Folder,true){actions.push(Action::Logs);}
                    }
                }
            });
        });
        actions
    }
}
