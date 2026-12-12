// Linear scene radiance. Nominal units are metres and seconds.
float hash21(float2 p){
    float3 q=frac(p.xyx*float3(.1031,.1030,.0973));
    q+=dot(q,q.yzx+33.33);
    return frac((q.x+q.y)*q.z);
}
float noise(float2 p){
    float2 i=floor(p),f=frac(p);
    f=f*f*(3-2*f);
    return lerp(lerp(hash21(i),hash21(i+float2(1,0)),f.x),
                lerp(hash21(i+float2(0,1)),hash21(i+1),f.x),f.y);
}
float fbm(float2 p){
    float sum=0,amp=.53;
    [unroll] for(int i=0;i<5;i++){
        sum+=amp*noise(p);
        p=mul(float2x2(1.66,1.23,-1.23,1.66),p)+32.17;
        amp*=.495;
    }
    return sum;
}
float3 sky(float3 d,bool detail){
    float h=max(.0,d.y);
    float mu=saturate(dot(d,SUN));
    float a=saturate(1.0-h*1.58);
    float3 zenith=lerp(float3(.045,.137,.245),float3(.19,.36,.47),a*a);
    float3 sunset=lerp(float3(.83,.37,.23),float3(2.28,.88,.21),pow(mu,6));
    float3 col=lerp(zenith,sunset,exp(-h*7));
    float3 glow=float3(1,.56,.24);
    col+=glow*(.16*pow(mu,6)+.68*pow(mu,55)+2.4*pow(mu,480));
    float2 plane=d.xz/(h+.045);
    if (detail && d.y>0){
        float2 p=plane*float2(1.28,3.1)+float2(.028*T,2.5);
        float f=fbm(p+fbm(p*.54)*1.5+.28*fbm(p*3.2));
        float veil=smoothstep(.37,.62,f)*smoothstep(.0,.08,h);
        float edge=pow(saturate(1-abs(f-.52)*5),3);
        float3 cloud=lerp(float3(.65,.30,.19),float3(.083,.115,.158),saturate(h*1.6+f-.52));
        cloud+=glow*(.82*edge+.11)*(.36+1.25*pow(mu,5));
        col=lerp(col,cloud,veil*.8);
    }
    float night=pulse();
    col*=lerp(float3(1,1,1),float3(.046,.126,.24),night);
    if(detail && night>.05){
        float2 uv=plane*370;
        float stars=step(.991,hash21(floor(uv)))*pow(saturate(1-1.85*length(frac(uv)-.5)),2);
        col+=stars*1.5*night*smoothstep(0,.18,d.y);
    }
    col+=glow*(1-night)*35*smoothstep(.99987,.9999,mu);
    return col;
}
float3 haze(float3 dir,float dist,float3 col){
    float mu=saturate(dot(dir,SUN));
    float3 mist=lerp(float3(.36,.44,.46),float3(1.26,.65,.24),pow(mu,4));
    mist=lerp(mist,float3(.042,.104,.15),pulse());
    float density=.0034+.0045*saturate(1-abs(dir.y)*6);
    return lerp(col,mist,1-exp(-max(0,dist-1.5)*density));
}
float3 sunPower(){return SUNLIGHT*(1-.968*pulse());}
float3 power(){return orbitColor()*(2.3+15*pulse()+37*ignite());}
float3 seaLight(){return lerp(float3(.016,.118,.128),float3(.002,.041,.063),pulse());}

bool blocked(float3 p,float3 d,float farT){
    RayDesc r;
    r.Origin=p;r.Direction=d;r.TMin=.008;r.TMax=max(.01,farT);
    RayQuery<RAY_FLAG_FORCE_OPAQUE|RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH|RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(world,RAY_FLAG_NONE,255,r);
    q.Proceed();
    return q.CommittedStatus()==COMMITTED_TRIANGLE_HIT;
}
float3 brdf(float3 n,float3 v,float3 l,float3 base,float metal,float rough){
    float3 h=normalize(v+l);
    float nl=saturate(dot(n,l)),nv=saturate(dot(n,v))+.001;
    float nh=saturate(dot(n,h)),vh=saturate(dot(v,h));
    float3 F0=lerp(.04.xxx,base,metal);
    float3 F=F0+(1-F0)*pow(1-vh,5);
    float a2=sq(sq(rough));
    float D=a2/max(.000001,PI*sq(nh*nh*(a2-1)+1));
    float k=sq(rough+1)*.125;
    float vis=.25/((nl*(1-k)+k)*(nv*(1-k)+k));
    return nl*((1-metal)*base/PI+min(12,D*vis)*F);
}

float3 material(float3 p,float3 rd,float3 n,uint mat,bool detail,float2 seed){
    float3 v=-rd;
    if(dot(n,v)<0)n=-n;
    float3 geomN=n;
    float2 uv=p.xz+p.y*float2(.47,1.67);
    float stain=detail?fbm(uv*1.3):.5;
    float fine=detail?noise(uv*46):.5;
    float3 base=float3(.052,.074,.083);
    float metal=.74,rough=.41;
    if(mat==1){base=float3(.93,.49,.132);metal=.94;rough=.245;}
    if(mat==2){base=float3(.59,.475,.338);metal=.03;rough=.73;}
    if(mat==3){base=float3(.068,.071,.079);metal=.09;rough=.67;}
    if(mat==4){return lerp(float3(9,3.3,.62),float3(5.2,1.9,.48),pulse())*(.67+.33*abs(dot(n,v)));}
    if(mat==7){
        float2 q=p.xz-float2(0,3);
        float a=atan2(q.y,q.x);
        float r=length(q);
        float dial=max(step(.86,cos(12*a))*step(1.72,r),step(.93,cos(120*a))*step(2.05,r));
        float leaf=abs(r-(1.12+.62*cos(6*a+T*.32)));
        float ticks=step(leaf,.028)+step(abs(r-1.88),.024)+step(abs(r-.36),.04);
        float lume=saturate(ticks+dial);
        return float3(.015,.022,.027)+orbitColor()*(.05+lume*3.2)+.18*sky(reflect(rd,n),false);
    }
    if(mat==5){base=float3(.29,.12,.062);metal=.85;rough=.38;}
    if(mat==6){base=float3(.044,.215,.19);metal=.51;rough=.5;}
    if(mat==1 || mat==5 || mat==6){
        float patina=smoothstep(.58,.77,stain+.12*(fine-.5));
        base=lerp(base,float3(.047,.195,.158),patina*.73);
        rough+=patina*.14;
    }
    base*=.315+1.06*stain+.23*fine;
    if(detail){
        float2 b=float2(noise(uv*24.7),noise(uv*19.4+2.17))-.5;
        n=normalize(n+(mat==3?.39:mat==2?.13:.045)*float3(b.x,b.y,b.x*b.y));
    }
    float damp=1-smoothstep(0,1.06,p.y+.39*stain);
    base*=1-.56*damp;
    rough=lerp(rough,.18,damp);
    float3 biased=p+.006*geomN;
    float nv=saturate(dot(n,v));
    float3 ambient=lerp(float3(.24,.33,.41),float3(.039,.112,.153),pulse());
    float ao=1;
    if(detail){
        float2 r=float2(hash21(seed+12.4),hash21(seed+75.2));
        float3 dir=float3(cos(TAU*r.x),sin(TAU*r.x),0);
        dir.xy*=sqrt(1-sq(2*r.y-1));
        dir.z=2*r.y-1;
        dir=normalize(geomN+dir);
        ao=blocked(biased,dir,2.2)?.29:1;
    }
    float3 col=base*ambient*(.37+.56*saturate(n.y*.5+.5))*(1-.79*metal)*ao;
    float3 refl=reflect(rd,n);
    float3 environment=lerp(seaLight(),sky(refl,false),smoothstep(-.2,.18,refl.y));
    float3 fresnel=lerp(.04.xxx,base,metal);
    fresnel+=(1-fresnel)*pow(1-nv,5);
    col+=fresnel*environment*(.74-.36*rough)*ao;
    if(dot(n,SUN)>0){
        float3 sun=SUN;
        if(detail) sun=normalize(sun+float3(hash21(seed+1.23)-.5,hash21(seed+23.6)-.5,0)*.025);
        if(!blocked(biased,sun,165))col+=sunPower()*brdf(n,v,sun,base,metal,rough);
    }
    float3 toEye=CENTER-p;
    float d=length(toEye);
    float3 l=toEye/d;
    if(dot(n,l)>0 && d<34 && (!detail || !blocked(biased,l,d-1.85))){
        col+=power()*brdf(n,v,l,base,metal,max(.32,rough))*39/(d*d+2);
    }
    // Warm pools from promenade lamps. The water throws moving caustics back up the steps.
    float3 lamp=float3(sign(p.x)*9.82,2.55,round((p.z+30)/5)*5-30)-p;
    float r2=dot(lamp,lamp);
    col+=float3(1.7,.62,.16)*base*saturate(dot(n,normalize(lamp)))/(1+r2);
    if(detail && p.y<2.4){
        float bands=pow(1-abs(2*noise(uv*2+noise(uv*4-T*.43)+T*.26)-1),9);
        col+=float3(.084,.38,.35)*bands*base*saturate(1-p.y*.45);
    }
    return col;
}
