struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) p: vec2f,
    @location(1) radii: vec2f,
    @location(2) params: vec4f,
    @location(3) flow: vec4f,
}
// Vertex 0..5 is the ring. The remaining quads are motes, computed from
// stable seeds and absolute time so no particle buffers need synchronizing.
fn hash(x:f32)->f32 {
    var v=u32(x)*747796405u+2891336453u;
    v=((v>>((v>>28u)+4u))^v)*277803737u;
    return f32((v>>22u)^v)/4294967296.;
}
fn clip(p:vec2f,screen:vec2f)->vec4f {
    return vec4f(p/screen*vec2f(2,-2)+vec2f(-1,1),0,1);
}
@vertex fn vs(@builtin(vertex_index) n:u32, @location(0) gate:vec4f,
              @location(1) screen:vec4f, @location(2) extra:vec4f, @location(3) burst:vec4f)->Vertex {
    let corners=array(vec2f(-1,-1),vec2f(1,-1),vec2f(-1,1),vec2f(-1,1),vec2f(1,-1),vec2f(1,1));
    let corner=corners[n%6u];
    let params=vec4f(screen.zw,extra.xy);
    if n<6u {
        let p=corner*(gate.zw+vec2f(100));
        return Vertex(clip(gate.xy+p,screen.xy),p,gate.zw,params,vec4f(extra.zw,burst.x,0.));
    }
    let id=n/6u-1u;
    let flash=id>=44u;
    let seed=f32(id)+screen.w*193.;
    let a=hash(seed+1.);
    let b=hash(seed+403.);
    let c=hash(seed+807.);
    let spin=select(1.,-1.,screen.w>0.5);
    let time=screen.z;
    let life=select(fract(time*(0.4+0.52*b)+a),(burst.x-0.085*c)/(0.28+0.27*a),flash);
    if life<=0. || life>=1. {
        return Vertex(vec4f(2.,2.,0.,1.),corner,vec2f(1.),params,vec4f(0.));
    }
    let charge=clamp(extra.x,0.,1.);
    let angle=f32(id)*2.399963+0.15*a+spin*time*(0.17+0.36*c);
    let radial=vec2f(cos(angle),sin(angle));
    let normal=normalize(radial/gate.zw);
    let tangent=vec2f(-normal.y,normal.x)*spin;
    let inward=select(burst.y,select(0.,1.,extra.w<0.),flash);
    let along=mix(life,1.-life,inward);
    let reach=select((6.+b*b*29.)*(1.+charge*1.35),39.+b*72.,flash);
    let orbit=select(along*along,along*(2.-along),flash);
    let drift=sin(3.14159*life)*select(6.,29.,flash)*(a-0.5);
    let center=gate.xy+radial*gate.zw+normal*(reach*orbit+1.)+tangent*drift;
    let motion=normalize(normal*(1.-2.*inward)*select(0.38+orbit,2.4,flash)+tangent*(0.45+c));
    let brightness=sin(life*3.14159)*select(0.42+0.25*a+0.28*charge,1.,flash);
    let streak=select(1.+b*b*(1.9+charge*4.),(1.-0.74*life)*(5.+a*10.),flash);
    let width=0.48+0.62*c+0.21*charge;
    let local=corner*vec2f(streak+3.,width*3.4);
    let p=center+motion*local.x+vec2f(-motion.y,motion.x)*local.y;
    return Vertex(clip(p,screen.xy),local,vec2f(streak,width),params,vec4f(0.,0.,brightness,1.));
}
// Project onto the ellipse along its normal. A radial approximation alone
// makes the glow fork above and below the ends of tall, narrow portals.
fn rimDistance(q:vec2f, axes:vec2f)->f32 {
    let r=length(q);
    if r<=1. {
        return (r-1.)/max(length(q/axes)/max(r,0.001),0.002);
    }
    let sq=axes*axes;
    let low=(abs(q)-1.)*sq;
    var lambda=max(0.,max(low.x,low.y));
    for(var i=0;i<5;i++){
        let inv=1./(sq+lambda);
        let point=q*sq*inv;
        lambda+=(dot(point,point)-1.)/(2.*dot(point*point,inv));
    }
    return length(axes*q*lambda/(sq+lambda));
}
@fragment fn fs(v:Vertex)->@location(0) vec4f {
    let t=v.params.x;
    let amber=v.params.y>0.5;
    let power=v.params.z;
    // Placement guide, with a dark keyline for bright desktops.
    if power<0. {
        let q=v.p/v.radii;
        let edge=abs(rimDistance(q,v.radii));
        let tint=select(vec3f(0.06,0.74,1.),vec3f(1.,0.55,0.13),select(amber,v.p.x>0.,power< -1.5));
        let rim=1.-smoothstep(0.35,1.3,edge);
        let line=1.-smoothstep(1.0,2.1,edge);
        let glow=exp(-edge/5.)*0.22;
        let alpha=max(glow,line*0.48+rim*0.36);
        var rgb=mix(vec3f(0.025,0.035,0.065),tint,max(rim,1.-line))*alpha;
        if v.params.w>0.5 {rgb=pow(rgb,vec3f(2.2));}
        return vec4f(rgb,alpha);
    }
    let contact=v.flow.x;
    let direction=v.flow.y;
    let pulse=v.flow.z;
    let spin=select(1.,-1.,amber);
    let color=select(vec3f(0.015,0.68,1.),vec3f(1.,0.43,0.035),amber);
    let aura=select(vec3f(0.045,0.28,1.),vec3f(1.,0.125,0.012),amber);
    let hot=select(vec3f(0.75,0.985,1.),vec3f(1.,0.965,0.735),amber);
    if v.flow.w>0.5 {
        // A hot, rounded head and a tapered tail along the velocity vector.
        let head=length(v.p)/v.radii.y;
        let along=clamp(1.+v.p.x/v.radii.x,0.,1.);
        let tail=vec2f(max(v.p.x,0.),v.p.y)/v.radii.y;
        let spark=exp(-dot(tail,tail)*1.3)*along;
        let bloom=exp(-0.9*head);
        let opacity=min(1.,(spark+0.68*bloom)*v.flow.z);
        var light=mix(color,hot,smoothstep(0.15,0.95,spark))*opacity;
        if v.params.w>0.5 {light=pow(light,vec3f(2.2));}
        return vec4f(light,opacity);
    }
    let y=v.p.y/v.radii.y;
    let bend=contact*2.7*sin(y*3.14+t*3.);
    let q=(v.p+vec2f(bend,0.))/v.radii;
    let radius=length(q);
    let angle=atan2(q.y,q.x);
    // Keep the rim a constant thickness in points as the portal stretches.
    let phase=angle*spin;
    let wave=sin(phase*5.+t*2.5)+0.48*sin(phase*11.-t*3.6)+0.17*sin(phase*31.+t*4.);
    let d=rimDistance(q,v.radii)
        -wave*(0.43+0.58*power)*smoothstep(0.1,0.8,radius);
    let edge=abs(d);
    let inner=1.-smoothstep(-1.6,0.6,d);
    let surge=pow(max(0.,1.-pulse*2.2),2.);
    let focus=pow(max(0.,cos(phase*2.-t*2.35)),16.);
    let charge=0.76+focus*0.52+contact*0.32+surge*0.66;
    let core=1.-smoothstep(0.38,1.52+0.23*power,edge);
    let corona=exp(-edge/3.2);
    let halo=exp(-edge/12.);
    let spread=exp(-edge/33.);
    // The thin secondary filaments run at different speeds around the core.
    let gap=4.2+1.9*sin(phase*4.+t*2.6)+wave*0.68;
    let lace=exp(-abs(d-gap)*1.6)*smoothstep(-0.4,0.9,sin(phase*3.-t*2.9));
    let braid=exp(-abs(d+gap*1.5)*1.4)*smoothstep(-0.1,0.8,cos(phase*4.+t*1.8));

    // Eccentric rings contract toward a slowly drifting point in the throat.
    // The two portals rotate in opposite directions.
    var inside=vec3f(0.009,0.012,0.045);
    if radius<1.2 {
        let center=(1.-min(radius,1.))*vec2f(sin(t*0.84+spin),cos(t*0.57))*0.19;
        let z=q-center;
        let r=max(0.025,length(z));
        let turn=atan2(z.y,z.x)*spin;
        let depth=-log(r);
        let helix=turn*3.+depth*6.4+t*1.75;
        let cloud=0.5+0.5*sin(helix+0.65*sin(turn*5.-t*1.2+depth*4.));
        let ring=fract(depth*1.85+0.045*sin(helix)-t*0.31);
        let echo=exp(-abs(ring-0.5)*27.)*smoothstep(0.14,0.68,r);
        inside+=aura*(0.06+0.15*cloud)*r+color*(0.12+0.25*cloud)*echo;
        inside+=color*pow(cloud,6.)*r*(0.10+contact*0.12);
    }
    let spill=spread*(contact*0.34+0.06+surge*0.18);
    var alpha=max(inner*0.98,min(1.,(0.73*halo+corona)*charge+spill));
    var rgb=inside*inner+(aura*(halo*0.49+spill)+color*(corona*0.97+halo*0.21))*charge;
    rgb+=hot*(core+corona*(0.2+focus*0.45))+color*(lace*0.88+braid*0.66);
    alpha=max(alpha,max(core,max(lace,braid)*0.82));
    // A pressure wave moves inward at the entrance and out from the exit.
    if pulse<0.52 {
        let u=pulse/0.52;
        let travel=select(1.-(1.-u)*(1.-u),1.-u,direction<0.);
        let front=abs(d-62.*travel+wave*1.3);
        let echo=(exp(-front/1.35)*0.68+exp(-front/6.)*0.32)*sin(u*3.14159)*(1.-u);
        rgb+=color*echo;
        alpha=max(alpha,echo);
    }
    let fade=1.-smoothstep(65.,99.,max(abs(v.p.x)-v.radii.x,abs(v.p.y)-v.radii.y));
    alpha=clamp(alpha*fade,0.,1.);
    rgb=clamp(rgb*fade,vec3f(0.),vec3f(alpha));
    if v.params.w>0.5 {rgb=pow(rgb,vec3f(2.2));}
    return vec4f(rgb,alpha);
}
