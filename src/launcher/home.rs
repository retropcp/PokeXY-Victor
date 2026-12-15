use crate::library::Game;

fn savedata(root:&Path, id:u64)->PathBuf {
    root.join("user/savedata").join(format!("{id:016X}"))
}

fn save_status(root:Option<&Path>,id:u64)->String {
    let latest=root.and_then(|base| std::fs::read_dir(savedata(base,id)).ok())
        .into_iter().flatten().flatten().filter_map(|entry|entry.metadata().ok()?.modified().ok()).max();
    match latest.and_then(|t|t.elapsed().ok()).map(|d|d.as_secs()/60) {
        None=>"No save yet".into(),
        Some(0)=>"Saved just now".into(),
        Some(n @ 1..=59)=>format!("Saved {n} min ago"),
        Some(n @ 60..=1439)=>format!("Saved {} h ago",n/60),
        Some(n)=>format!("Saved {} days ago",n/1440),
    }
}

fn verified(game:&Game)->bool {
    game.update.as_ref().is_some_and(|u|is_v15(game.program_id,u.version))
}

impl Canvas<'_> {
    fn home(&self,game:Option<&Game>,save:&str,scanning:bool,problem:Option<&str>,job:Option<&Job>,waiting:bool,actions:&mut Vec<Action>) {
        let title=game.and_then(|g|edition(g.program_id)).map(|v|v.0).unwrap_or("Pokémon X & Y");
        self.text(54.,114.,14.,LILAC,"KALOS   /   ADVENTURE");
        self.text(54.,167.,46.,TEXT,title);
        let valid=game.is_some_and(verified);
        let ready=valid && game.is_some_and(|g|g.recompiled && !g.outdated);
        let x=self.badge(54.,218.,if valid {Glyph::Check}else{Glyph::Layers},if valid {"Version 1.5"}else{"Version 1.5 required"});
        self.badge(x,218.,Glyph::Layers,if game.is_some_and(|g|g.modded) {"Mods active"}else{"0 mods on"});
        let x=self.badge(54.,260.,Glyph::Pad,"Keyboard & Mouse");
        self.badge(x,260.,Glyph::Disk,save);
        if scanning {self.text(54.,351.,18.,TEXT,"Checking game files…");return;}
        if let Some(g)=game {
            if waiting || job.is_some_and(|j|!j.stage().finished()) {
                self.text(54.,350.,22.,TEXT,"Building native code");
                if let Some(j)=job {
                    let mut child=self.ui.new_child(egui::UiBuilder::new().max_rect(self.rect(54.,379.,380.,46.)));
                    progress(&mut child,j);
                }
                if self.button(54.,423.,126.,46.,"Cancel",Glyph::None,false) { actions.push(Action::CancelRecompile(g.program_id)); }
                return;
            }
            if valid {
                if self.button(54.,328.,if ready {190.}else{234.},68.,if ready {"Play game"}else{"Compile game"},Glyph::Play,true) {
                    actions.push(if ready {Action::Play(g.path.clone())} else {Action::Recompile(vec![g.wanted()])});
                }
                if self.button(if ready {258.}else{302.},336.,149.,52.,"Game folder",Glyph::Folder,false){actions.push(Action::ChooseFolder);}
                if ready && self.button(421.,336.,148.,52.,"Recompile game",Glyph::None,false) {actions.push(Action::Recompile(vec![g.wanted()]));}
                if !ready {self.text(54.,438.,16.,SOFT,"Zig builds the native library locally. Keep this window open.");}
                if let Some(Stage::Failed(error))=job.map(Job::stage){
                    self.ui.put(self.rect(54.,465.,507.,100.),egui::Label::new(RichText::new(error).color(RED)).wrap());
                }
                return;
            }
        }
        self.text(54.,342.,19.,TEXT,"Choose one folder with both decrypted files");
        for (y,ok,desc) in [
            (387.,game.is_some(),"Pokémon X or Y   ·   .3ds, .cci, .cxi or .cia"),
            (426.,valid,"Matching v1.5 update   ·   .cia")
        ] {
            self.icon(if ok {Glyph::Check}else{Glyph::Folder},65.,y,21.,if ok {self.accent}else{LILAC});
            self.text(89.,y,16.,SOFT,desc);
        }
        if self.button(54.,472.,234.,64.,"Choose folder",Glyph::Folder,true){actions.push(Action::ChooseFolder);}
        if self.button(304.,478.,120.,52.,"Refresh",Glyph::None,false){actions.push(Action::Rescan);}
        let note=if game.is_some_and(|g|g.update.is_some()){Some("Update mismatch. Select the v1.5 update for this edition.")}else{problem};
        if let Some(note)=note {self.ui.put(self.rect(54.,550.,500.,60.),egui::Label::new(RichText::new(note).color(RED)).wrap());}
    }
}
