#include "light.hlsli"

float sphere(float3 ro,float3 rd,float3 c,float radius){
    float3 p=ro-c;
    float b=dot(p,rd),d=b*b-dot(p,p)+radius*radius;
    float t=-b-sqrt(max(0,d));
    return d>0 && t>.002?t:10000;
}
float coreRadius(){return 1.82+smoothstep(24,32,T)*.53+.025*sin(T*PI);}
float3 eclipse(float3 p,float3 d,float r){
    float3 n=normalize(p-CENTER);
    float limb=saturate(-dot(n,d));
    float2 uv=(n.xy+float2(-.48,.31)*n.z)*5.3+float2(T*.076,0);
    float basalt=fbm(uv+fbm(uv*2.3));
    float cracks=pow(1-abs(noise(uv*3.7+basalt*3)-.5)*2,14);
    float ring=pow(1-limb,3);
    float3 rock=lerp(float3(.006,.012,.025),float3(.072,.09,.12),basalt*basalt)*(.31+1.6*saturate(dot(n,SUN)));
    return rock+orbitColor()*(cracks*pow(basalt,3)*.47+ring*(2.3+3.7*basalt)+6*pow(1-limb,12))*(1+.5*pulse());
}
float3 corona(float3 ro,float3 d,float farT){
    float3 c=CENTER-ro;
    float h=dot(c,d);
    if(h<=0 || h>farT+.1)return 0;
    float3 v=d*h-c;
    float r=length(v)-coreRadius();
    if(r<0 || r>6)return 0;
    float a=atan2(v.y,v.x);
    float2 polar=float2(a*11,r*2.1-T*.54);
    float plasma=fbm(polar+noise(polar*.64+T*.29));
    float stream=pow(saturate(noise(float2(a*83,T*.19))+.055),3);
    float rays=exp(-r*(1.65-.8*pulse()))*stream;
    float rim=exp(-r*(5.7-2.2*plasma));
    float blast=ignite()*exp(-r*.72);
    return (1-smoothstep(3.,6.,r))*orbitColor()*((.28+1.8*plasma*plasma)*rim*4.8+rays*.39+blast*6);
}
float3 sceneRay(float3 ro,float3 rd,inout float t,bool detail,float2 seed){
    RayDesc r;
    r.Origin=ro;r.Direction=rd;r.TMin=.007;r.TMax=t;
    RayQuery<RAY_FLAG_FORCE_OPAQUE|RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(world,RAY_FLAG_NONE,255,r);
    q.Proceed();
    int id=-1;
    if(q.CommittedStatus()==COMMITTED_TRIANGLE_HIT){
        t=q.CommittedRayT();
        id=int(q.CommittedPrimitiveIndex());
    }
    float rt=sphere(ro,rd,CENTER,coreRadius());
    if(rt<t){id=-2;t=rt;}
    float3 aux=0;
    float random=0;
    [unroll] for(int k=0;k<3;k++){
        float angle=.57+k*1.52+T*(.079+k*.013);
        float3 axis=normalize(float3(cos(angle),.55*sin(angle*1.85+k),sin(angle)));
        float3 x=normalize(cross(axis,float3(0,1,0))),y=cross(axis,x);
        float R=3.23+k*.79;
        float a=T*(.23+.032*k)*(k==1?-1:1)+k*2.8;
        float3 center=CENTER+R*(x*cos(a)+y*sin(a));
        float s=sphere(ro,rd,center,.21+.08*k);
        if(s<t){t=s;id=-3;aux=normalize(ro+rd*s-center);}
        float den=dot(axis,rd);
        float h=dot(CENTER-ro,axis)/(den+.000001);
        if(h>.01 && h<t){
            float3 p=ro+rd*h-CENTER;
            float dr=abs(length(p)-R);
            float theta=atan2(dot(p,x),dot(p,y))+a;
            float mark=step(.84,frac(theta*72/TAU));
            float width=.034+.045*mark;
            if(dr<width || abs(dr-.125)<.010){
                t=h;id=-4;aux=axis;
                random=(1-smoothstep(.005,.013,dr))*(.5+.5*cos(theta*12));
            }
        }
    }
    float3 col=0;
    float3 p=ro+rd*t;
    if(id==-1)col=sky(rd,detail);
    else {
        if(id==-2)col=eclipse(p,rd,coreRadius());
        else if(id==-3 || id==-4){
            col=material(p,rd,aux,1,detail,seed);
            col+=orbitColor()*(random*4.9+.1);
        } else {
            float4 face=faces[id];
            col=material(p,rd,face.xyz,(uint)face.w,detail,seed);
        }
        col=haze(rd,t,col);
    }
    return col+corona(ro,rd,t);
}

// Analytic deep water dispersion. Accumulate the height gradient with the waves.
float3 waves(float2 p,int octaves){
    float2 radial=p-float2(0,3);
    float radius=max(.1,length(radial));
    float wavefront=radius-(T-32.0)*5.6;
    float ripple=exp(-.22*wavefront*wavefront)*smoothstep(32.,32.4,T);
    float h=0;
    float2 slope=0;
    float2 dir=float2(.83205,.5547);
    float wave=1.35;
    float amp=.054;
    [loop] for(int i=0;i<octaves;i++){
        float a=dot(p,dir)*wave+sqrt(9.81*wave)*T+i*2.436;
        float s,c;sincos(a,s,c);
        h+=amp*(s+.115*s*s);
        slope+=amp*wave*c*(1+.23*s)*dir;
        p+=dir*(amp*c*.68);
        dir=mul(float2x2(-.734,.679,-.679,-.734),dir);
        wave*=1.66;
        amp*=.545;
    }
    h+=.125*ripple*sin(4*wavefront);
    slope+=.5*ripple*cos(4*wavefront)*radial/radius;
    return float3(h,slope);
}
float waterT(float3 ro,float3 d){
    if(d.y>=-.0001)return 220;
    float t=-ro.y/d.y;
    if(t>180)return 220;
    [unroll]for(int i=0;i<3;i++){
        float h=waves(ro.xz+d.xz*t,5).x;
        t=lerp(t,(h-ro.y)/d.y,.78);
    }
    return t;
}
float3 ocean(float3 p,float3 d,float dist,float2 seed){
    float3 wave=waves(p.xz,10);
    float2 micro=float2(noise(p.xz*14+T*.97),noise(p.zx*16-T*.85))-.5;
    float2 slope=wave.yz*(.84-.35*smoothstep(10,60,dist))+.037*micro;
    float3 n=normalize(float3(-slope.x,1,-slope.y));
    float3 bounce=reflect(d,n);
    bounce.y=abs(bounce.y);
    float t=220;
    float3 refl=sceneRay(p+float3(0,.026,0),bounce,t,false,seed);
    float fresnel=.036+.94*pow(1-saturate(-dot(n,d)),4.4);
    float facing=saturate(dot(n,SUN));
    float sun=pow(saturate(dot(bounce,SUN)),1250);
    float3 toOrb=CENTER-p;
    float3 L=normalize(toOrb);
    float orb=pow(saturate(dot(bounce,L)),49);
    bool lit=!blocked(p+.024*n,SUN,140);
    float3 volume=seaLight()*(.78+.8*facing+.65*(wave.x+.15));
    volume+=float3(.001,.07,.062)*saturate(.6+wave.x*3)*float(lit);
    float3 col=lerp(volume,refl,fresnel)+sun*sunPower()*float(lit)*2.26;
    float wavefront=length(p.xz-float2(0,3))-(T-32.)*5.6;
    col+=AQUA*.71*exp(-.41*wavefront*wavefront)*smoothstep(32.,32.4,T);
    col+=power()*(.0022+.084*orb)*88/(dot(toOrb,toOrb)+3);
    float coast=min(abs(abs(p.x)-8.28),abs(length(p.xz-float2(0,3))-4.0));
    if(coast<1. && p.z<10 && p.z>-31){
        float f=fbm(p.xz*4.65+T*.45);
        float foam=smoothstep(.48,.71,f+wave.x*.7)*exp(-coast*2.8);
        col+=foam*float3(.36,.62,.66);
    }
    return haze(d,dist*.65,col);
}
// World-space drifting particles. Intersect sparse wind-advected layers so the
// pinpoints retain parallax between shots and disappear behind solid geometry.
float3 motes(float3 ro,float3 d,float depth){
    if(d.z<.085)return 0;
    float amount=0;
    float stratum=floor(ro.z/1.8);
    [loop]for(int i=1;i<=16;i++){
        float z=stratum+i;
        float t=(z*1.8-ro.z)/d.z;
        if(t>depth || t>27)break;
        float2 pos=ro.xy+d.xy*t;
        float2 advect=float2(.14*T+.36*sin(.43*T+z),.085*T+.22*sin(z*13.2+.74*T));
        float2 uv=(pos-advect)*.53+z*31.6;
        float2 cell=floor(uv);
        float s=hash21(cell+8.53);
        if(s<.52)continue;
        float2 center=.15+.7*float2(hash21(cell),hash21(cell+17));
        float2 delta=(frac(uv)-center)/.53;
        float r=.004+.00105*t+.017*exp(-.35*t);
        float q=dot(delta,delta)/(r*r);
        float flicker=saturate(.54+.47*sin(s*210+2.5*T));
        amount+=(.95*exp(-q*2)+.05*exp(-q*.15))*flicker*smoothstep(.4,2,t)*(1-smoothstep(17,27,t));
    }
    return amount*orbitColor()*(1.6+2.8*pulse());
}
PASS void trace(uint3 id:SV_DispatchThreadID){
    uint2 p=id.xy;
    if(any(p>=SIZE))return;
    float2 seed=p+float2(.67,.31)*dims.w;
    float3 d=ray(p+.5+float2(fwd.w,rightV.w));
    float water=waterT(eye.xyz,d);
    float t=water;
    float3 c=sceneRay(eye.xyz,d,t,true,seed);
    if(water<200 && t>=water){
        float3 wet=ocean(eye.xyz+d*water,d,water,seed)+corona(eye.xyz,d,t);
        c=lerp(wet,c,smoothstep(94,180,water));
    }
    c+=motes(eye.xyz,d,t);
    raw.Store2(addr(p),pack(float4(min(c,46),t)));
}

// Interleaved low-resolution single scattering, with real shadow rays along the path.
PASS void fog(uint3 id:SV_DispatchThreadID){
    uint2 p=id.xy;
    if(any(p>=SMALL))return;
    uint2 pix=min(4*p+2,SIZE-1);
    float depth=unpack(raw.Load2(addr(pix))).w;
    float3 d=ray(pix+.5);
    float len=min(depth,42);
    float stepT=len/7;
    float offset=hash21(p+frac(dims.w*.618));
    float sun=0,scatter=0;
    float mu=saturate(dot(d,SUN));
    [loop]for(int i=0;i<7;i++){
        float t=(i+offset)*stepT;
        float3 a=eye.xyz+t*d;
        float3 delta=CENTER-a;
        float r2=dot(delta,delta);
        float density=exp(-.081*max(0,a.y)-.029*t);
        if(!blocked(a,SUN,138))sun+=density;
        if(r2<220 && !blocked(a,normalize(delta),sqrt(r2)))scatter+=density/(r2+3);
    }
    float3 inscatter=(sunPower()*(.00019+.0022*pow(mu,16))*sun+power()*.015*scatter)*stepT;
    shafts.Store2(low(p),pack(float4(inscatter,depth)));
}
