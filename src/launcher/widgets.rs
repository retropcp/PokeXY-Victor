// Victor design coordinates match the 1280 x 720 launcher. Use a scrollable
// viewport on compact displays so the text and hit targets stay usable.
use egui::{Align2, FontId, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

const TEXT: Color32 = Color32::from_rgb(255, 247, 241);
const LILAC: Color32 = Color32::from_rgb(189,174,255);
const BORDER: Color32 = Color32::from_rgb(67,63,85);

#[derive(Clone, Copy)]
enum Glyph { Play, Folder, Up, Layers, Disk, Check, Pad, None }

struct Canvas<'a> {
    ui: &'a egui::Ui,
    origin: Pos2,
    scale: f32,
    accent: Color32,
}

impl Canvas<'_> {
    fn point(&self, x: f32, y: f32) -> Pos2 { self.origin + vec2(x,y)*self.scale }
    fn rect(&self, x:f32,y:f32,w:f32,h:f32) -> Rect {
        Rect::from_min_size(self.point(x,y),vec2(w,h)*self.scale)
    }
    fn text(&self,x:f32,y:f32,size:f32,color:Color32,label:&str) {
        self.ui.painter().text(self.point(x,y),Align2::LEFT_CENTER,label,FontId::proportional(size*self.scale),color);
    }
    fn icon(&self,kind:Glyph,x:f32,y:f32,size:f32,color:Color32) {
        let q=|a:f32,b:f32|self.point(x+(a-12.)*size/24.,y+(b-12.)*size/24.);
        let painter=self.ui.painter();
        let stroke=Stroke::new(1.9*size/24.*self.scale,color);
        let line=|pts:&[(f32,f32)]| {
            for pair in pts.windows(2) {
                painter.line_segment([q(pair[0].0,pair[0].1),q(pair[1].0,pair[1].1)],stroke);
            }
        };
        match kind {
            Glyph::Play=>{painter.add(egui::Shape::convex_polygon(vec![q(7.,4.),q(20.,12.),q(7.,20.)],color,Stroke::NONE));}
            Glyph::Folder=>line(&[(3.,6.),(9.,6.),(11.,8.),(21.,8.),(21.,19.),(3.,19.),(3.,6.)]),
            Glyph::Up=>{line(&[(7.,9.),(12.,4.),(17.,9.)]);line(&[(12.,4.),(12.,16.)]);line(&[(4.,20.),(20.,20.)]);}
            Glyph::Layers=>{line(&[(12.,3.),(21.,8.),(12.,13.),(3.,8.),(12.,3.)]);line(&[(3.,13.),(12.,18.),(21.,13.)]);}
            Glyph::Disk=>{line(&[(5.,3.),(16.,3.),(19.,6.),(19.,21.),(5.,21.),(5.,3.)]);line(&[(8.,3.),(8.,9.),(16.,9.),(16.,3.)]);}
            Glyph::Check=>line(&[(5.,12.),(10.,17.),(19.,7.)]),
            Glyph::Pad=>{line(&[(4.,6.),(20.,6.),(22.,15.),(20.,19.),(15.,14.),(9.,14.),(4.,19.),(2.,15.),(4.,6.)]);line(&[(5.,10.),(10.,10.)]);line(&[(7.5,8.),(7.5,12.)]);line(&[(15.,11.),(18.,9.)]);}
            Glyph::None=>{}
        }
    }
    fn button(&self,x:f32,y:f32,w:f32,h:f32,label:&str,glyph:Glyph,primary:bool)->bool {
        let rect=self.rect(x,y,w,h);
        let response=self.ui.interact(rect,self.ui.id().with((label,x as i32,y as i32)),egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let hot=response.hovered() || response.has_focus();
        let fill=if primary {self.accent} else {CARD};
        let fg=if primary {INK} else {TEXT};
        let painter=self.ui.painter();
        if primary {painter.rect_filled(rect.translate(vec2(0.,3.*self.scale)),10.,fill.gamma_multiply(0.65));}
        painter.rect_filled(rect,10.,if hot {fill.gamma_multiply(1.24)} else {fill});
        if !primary {painter.rect_stroke(rect,10.,Stroke::new(1.,if hot {self.accent}else{BORDER}),StrokeKind::Inside);}
        let size=if primary {21.} else {14.5};
        let gap=if matches!(glyph,Glyph::None){0.}else if primary {36.}else{26.};
        let width=painter.layout_no_wrap(label.into(),FontId::proportional(size*self.scale),fg).size().x/self.scale;
        let start=x+(w-width-gap)/2.;
        self.icon(glyph,start+gap*0.33,y+h/2.,if primary {26.}else{17.},fg);
        self.text(start+gap,y+h/2.,size,fg,label);
        response.clicked()
    }
    fn badge(&self,x:f32,y:f32,kind:Glyph,label:&str)->f32 {
        let p=self.ui.painter();
        let w=p.layout_no_wrap(label.into(),FontId::proportional(13.5*self.scale),TEXT).size().x/self.scale+51.;
        let rect=self.rect(x,y,w,34.);
        p.rect_filled(rect,18.,CARD);
        p.rect_stroke(rect,18.,Stroke::new(1.,BORDER),StrokeKind::Inside);
        self.icon(kind,x+21.,y+17.,16.,LILAC);
        self.text(x+36.,y+17.,13.5,TEXT,label);
        x+w+8.
    }
    fn brand(&self) {
        let p=self.ui.painter();
        let q=|x,y|self.point(x,y);
        for (points,col) in [
            (vec![q(23.,21.),q(39.,31.),q(44.,38.),q(39.,47.)],self.accent),
            (vec![q(39.,31.),q(55.,21.),q(39.,47.),q(34.,39.)],TEXT)] {
            p.add(egui::Shape::convex_polygon(points,col,Stroke::NONE));
        }
        p.circle_filled(q(39.,24.),4.*self.scale,self.accent);
        self.text(62.,32.,18.,TEXT,"PokeXY-Victor");
        self.text(194.,33.,12.,SOFT,"dev");
    }
}
