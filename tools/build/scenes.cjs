/* Original launcher panorama. Rebuild with Node and @resvg/resvg-js 2.6.2. */
const { Resvg } = require("@resvg/resvg-js");
const fs = require("fs");
for (const edition of ["x","y"]) {
  let seed = 542;
  const random = () => ((seed = seed * 16807 % 2147483647) / 2147483647);
  const [night, sky, bright, light, mid, far, near, ink] = edition === "x"
    ? ["#141426","#25357d","#327eda","#77efff","#293f89","#395faa","#202759","#171833"]
    : ["#191321","#682042","#ce3c5f","#ffbd91","#782b50","#ad405f","#45203f","#281932"];
  let s = `<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="608" viewBox="0 0 1280 608">
  <defs>
    <radialGradient id="sky" cx=".777" cy=".53" r=".56" gradientTransform="translate(0 -.32) scale(1 1.55)">
      <stop stop-color="${light}"/><stop offset=".29" stop-color="${bright}"/><stop offset=".64" stop-color="${sky}"/><stop offset="1" stop-color="${night}"/>
    </radialGradient>
    <linearGradient id="fade"><stop offset="0" stop-color="${night}"/><stop offset=".39" stop-color="${night}"/><stop offset=".7" stop-color="${night}" stop-opacity="0"/></linearGradient>
    <linearGradient id="water" x2="0" y2="1"><stop stop-color="${bright}"/><stop offset=".95" stop-color="${ink}"/></linearGradient>
  </defs><rect width="1280" height="608" fill="url(#sky)"/>`;
  const path = (d,fill,extra="") => s += `<path d="${d}" fill="${fill}" ${extra}/>`;
  const line = (d,c,w=1,alpha=1) => path(d,"none",`stroke="${c}" stroke-width="${w}" opacity="${alpha}"`);
  const rect = (x,y,w,h,c,a=1) => s+=`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${c}" opacity="${a}"/>`;
  for(let i=0;i<165;i++){
    const x=530+random()*750,y=random()*318,r=random()*1.45;
    if(i%14===0)path(`M${x} ${y-6}l1.3 4.7 4.7 1.3-4.7 1.3-1.3 4.7-1.3-4.7-4.7-1.3 4.7-1.3Z`,"#f8fcff");
    else rect(x,y,r,r,"#fff",.25+random()*.7);
  }
  for(const r of [120,155,188,223]){
    s+=`<g transform="translate(991 252) rotate(45)"><rect x="-${r}" y="-${r}" width="${2*r}" height="${2*r}" fill="${light}" fill-opacity=".043" stroke="${light}" stroke-opacity=".24" rx="6"/></g>`;
  }
  for(const [x,y] of [[760,178],[1190,114],[895,89],[1230,210],[842,266]]){
    path(`M${x} ${y}l10 17-10 15-10-15z`,light,'opacity=".72"');
    path(`M${x} ${y}v32l-10-15z`,"#fff",'opacity=".47"');
  }
  for(let x=512;x<1300;x+=14){
    let h=30+random()*85;
    rect(x,411-h,15,h,far,.74);
    if(random()>.6)rect(x+6,392-h,2,21,far);
  }
  // A faceted beacon, latticework and the observation decks above the city.
  s+='<g transform="translate(991 0)">';
  path("M0 30L14 74 0 103-14 74Z",light);
  path("M0 30V103L-14 74Z","#eeffff");
  path("M0 30L14 74 0 71Z","#fff");
  path("M-14 74L0 71 0 103Z",bright);
  for (const flip of [-1,1]){
    s+=`<g transform="scale(${flip} 1)">`;
    path("M0 96L9 130 20 215Q35 319 119 415H80Q36 321 0 368V331L23 319 4 213 0 199Z",near);
    path("M9 133L24 216Q41 318 121 415H111Q37 310 17 214Z",mid);
    line("M9 135L22 214Q43 323 119 414",light,2);
    for(let i=0;i<6;i++){
      const y=214+i*18,w=15+i*i*.75;
      line(`M0 ${y}L${w} ${y+18}M${w} ${y}L0 ${y+18}`,near,3);
    }
    path("M0 141L24 135 15 161 0 166Z",near);
    path("M0 176L47 160 38 196 0 209Z",near);
    path("M0 177L44 163 40 178 0 191Z",light);
    path("M0 189L40 177 37 188 0 200Z",bright);
    path("M0 311L58 303 64 327 0 339Z",near);
    line("M0 318L60 310",light,4);
    path("M0 359Q57 329 87 415H73Q45 352 0 366Z",near);
    for(const y of [130,167,203,324])line(`M0 ${y}L${y/6} ${y-7}`,light,1.5);
    s+="</g>";
  }
  s+="</g>";
  function street(x,end,baseline,scale,color){
    for(;x<end;){
      const w=(23+random()*29)*scale, h=(30+random()*76)*scale, y=baseline-h;
      rect(x,y,w+1,h,color);
      path(`M${x-3} ${y}l6 -13h${w-6}l6 13Z`,color);
      rect(x+5,y-19,4,14,color);
      if(random()<.22)path(`M${x} ${y}l${w/2} -53 ${w/2} 53Z`,color);
      for(let u=x+5;u<x+w-3;u+=9)for(let v=y+5;v<baseline-4;v+=13)if(random()<.43)rect(u,v,3,5,light,.2+random()*.65);
      x+=w;
    }
  }
  street(430,900,420,.9,mid);street(1080,1280,420,.9,mid);
  rect(440,412,840,196,"url(#water)");
  for(let i=0;i<115;i++){
    const y=418+random()*175,x=991+(random()-.5)*(90+(y-410)*1.5);
    rect(x,y,random()*76+7,1.6,light,random()*.67);
  }
  path("M720 416H1260V456H1100Q990 387 880 456H720Z",near);
  line("M720 416H1260",light,2);
  for(let x=830;x<1160;x+=32){
    rect(x,397,3,19,near);rect(x-2,389,7,9,light);
  }
  street(485,809,461,1.3,near);street(1170,1300,460,1.38,near);
  path("M0 350H652L834 458 992 599 1167 470 1280 407V608H0Z",ink);
  path("M0 400L680 430 872 560 957 608H0Z",night);
  path("M1280 479L1120 608H1280Z",night);
  s+='<rect width="1280" height="608" fill="url(#fade)"/></svg>';
  const png = new Resvg(s,{fitTo:{mode:"width",value:1920}}).render().asPng();
  fs.writeFileSync("assets/scenes/"+edition+".png",png);
}
