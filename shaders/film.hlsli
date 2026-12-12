// Reproject the previous linear HDR sample, rejecting disocclusions before blending.
float3 volumeAt(uint2 p,float z){
    float2 uv=(float2(p)-1.5)*.25;
    int2 base=int2(floor(uv));
    float2 f=frac(uv);
    float3 acc=0;
    float w=0;
    [unroll]for(int y=0;y<2;y++)[unroll]for(int x=0;x<2;x++){
        float4 tap=unpack(shafts.Load2(low(clampLow(base+int2(x,y)))));
        float k=(x?f.x:1-f.x)*(y?f.y:1-f.y)/(.06+abs(z-tap.w)/max(z,1));
        acc+=tap.rgb*k;w+=k;
    }
    return acc/max(w,.0001);
}
PASS void resolve(uint3 id:SV_DispatchThreadID){
    uint2 p=id.xy;
    if(any(p>=SIZE))return;
    float4 src=unpack(raw.Load2(addr(p)));
    float3 color=src.rgb+volumeAt(p,src.w);
    float3 d=ray(p+.5+float2(fwd.w,rightV.w));
    float3 pos=eye.xyz+src.w*d;
    float3 to=pos-prevEye.xyz;
    float z=dot(to,prevFwd.xyz);
    float2 ndc=float2(dot(to,prevRight.xyz),-dot(to,cross(prevFwd.xyz,prevRight.xyz)))/(max(.01,z)*prevEye.w);
    float2 uv=.5*(ndc*dims.y+dims.xy)-.5;
    if(prevFwd.w<.5 && z>0 && all(uv>=0) && all(uv<dims.xy-1)){
        int2 b=int2(uv);
        float2 f=frac(uv);
        float3 lo=src.rgb,hi=src.rgb;
        [unroll]for(int i=0;i<4;i++){
            int2 off=int2((i==1)-(i==0),(i==3)-(i==2));
            float3 sampleC=unpack(raw.Load2(addr(clampPx(int2(p)+off)))).rgb;
            lo=min(lo,sampleC);hi=max(hi,sampleC);
        }
        float3 old=0;
        float valid=0;
        float expected=length(to);
        [unroll]for(int y=0;y<2;y++)[unroll]for(int x=0;x<2;x++){
            float4 h=unpack(history.Load2(addr(b+int2(x,y))));
            float test=1-smoothstep(.016,.054,abs(h.w-expected)/max(1,expected));
            float w=(x?f.x:1-f.x)*(y?f.y:1-f.y)*test;
            old+=h.rgb*w;valid+=w;
        }
        float3 pad=(hi-lo)*.12+.037;
        old=clamp(old/max(.001,valid),lo-pad,hi+pad+max(0,color-src.rgb));
        float blend=abs(pos.y)<.18?.46:.84;
        color=lerp(color,old,valid*blend);
    }
    current.Store2(addr(p),pack(float4(color,src.w)));
}

// Quarter-resolution bloom prefilter with native 16-bit arithmetic.
PASS void blur(uint3 id:SV_DispatchThreadID){
    uint2 p=id.xy;
    if(any(p>=SMALL))return;
    float16_t3 total=(float16_t3)0;
    [unroll]for(int y=-1;y<5;y++) [unroll]for(int x=-1;x<5;x++){
        float3 c=unpack(current.Load2(addr(clampPx(int2(p)*4+int2(x,y))))).rgb;
        float l=max(c.x,max(c.y,c.z));
        total+=(float16_t3)(c*smoothstep(.45,2.2,l));
    }
    glare.Store2(low(p),pack(float4(float3(total)*(1./36),1)));
}
float3 tap(int2 p){return unpack(glare.Load2(low(clampLow(p)))).rgb;}
float3 bloom(float2 uv){
    float2 pos=(uv-1.5)*.25;
    int2 b=int2(floor(pos));
    float2 f=frac(pos);
    float3 core=lerp(lerp(tap(b),tap(b+int2(1,0)),f.x),
                     lerp(tap(b+int2(0,1)),tap(b+1),f.x),f.y);
    float3 halo=0;
    [unroll]for(int i=0;i<24;i++){
        float a=i*2.399963;
        float r=(1+i*i*.021)*dims.y/810.;
        int2 off=int2(round(float2(cos(a),sin(a))*r));
        halo+=tap(b+off);
    }
    float3 streak=0;
    [unroll]for(int j=1;j<=10;j++){
        int2 d=int2(1+j*j*.74*dims.x/1920.,0);
        streak+=(tap(b+d)+tap(b-d))*(1-j*.082);
    }
    return core*.044+halo*(.18/24.)+float3(.83,.87,1)*streak*.0038;
}
float3 film(float3 c){
    // Shoulder with gentle highlight desaturation, then the SDR transfer curve.
    c=max(0,c);
    float3 v=c*(2.51*c+.03)/(c*(2.43*c+.59)+.14);
    return pow(saturate(v),1/2.2);
}
float lineD(float2 p,float2 a,float2 b){
    float2 ab=b-a;
    return length(p-a-ab*saturate(dot(p-a,ab)/dot(ab,ab)));
}
float title(float2 p){
    // Thin engraved V E S P E R lettering drawn at the final output resolution.
    float2 q=p*14;
    int i=int(floor(q.x+3));
    q.x=frac(q.x)-.5;
    float2 A=float2(-.265,.46),B=float2(.265,.46),C=float2(-.265,-.46),D=float2(.265,-.46);
    float2 L=float2(-.265,0),R=float2(.21,0);
    float v=2;
    if(i==0)v=min(lineD(q,A,float2(0,-.46)),lineD(q,float2(0,-.46),B));
    if(i==1 || i==4)v=min(min(lineD(q,A,C),lineD(q,L,R)),min(lineD(q,A,B),lineD(q,C,D)));
    if(i==2){
        float2 u=float2(.234,.355);
        [unroll] for (int j=1;j<=14;j++){
            float t=j/14.,r=1-t;
            float2 a=r*r*r*float2(.234,.355)+3*r*r*t*float2(-.09,.70)
                +3*r*t*t*float2(-.57,.206);
            v=min(v,min(lineD(q,u,a),lineD(-q,u,a)));
            u=a;
        }
    }
    if(i==3 || i==5){
        v=min(lineD(q,A,C),min(lineD(q,A,float2(.024,.46)),lineD(q,L,float2(.024,0))));
        if(q.x>=.024)v=min(v,abs(length(q-float2(.024,.23))-.23));
        if(i==5)v=min(v,lineD(q,float2(-.025,0),D));
    }
    return 1-smoothstep(.011,.011+16/dims.y,v);
}
PASS void finish(uint3 id:SV_DispatchThreadID){
    uint2 p=id.xy;
    if(any(p>=SIZE))return;
    float2 uv=(p+.5)/dims.xy;
    float2 screen=(uv-.5)*float2(dims.x/dims.y,1);
    float3 hdr=unpack(current.Load2(addr(p))).rgb;
    hdr+=bloom(p);
    float vig=1-.34*smoothstep(.08,1,dot(screen,screen));
    float exposure=.94+.15*pulse()+.4*ignite();
    float3 col=film(hdr*exposure*vig);
    float luma=dot(col,float3(.2126,.7152,.0722));
    col=lerp(luma.xxx,col,1.057);
    col+=float3(-.004,.009,.018)*(1-luma)+float3(.019,.006,-.008)*luma;
    col+=(hash21(p+frac(dims.w*.317)*141)-.5)*.012;
    col*=smoothstep(0,1.38,T)*(1-smoothstep(51.5,55.3,T));
    if(T>51.35){
        float alpha=smoothstep(51.35,52.8,T)*(1-smoothstep(54.6,55.94,T));
        col=lerp(col,float3(1,.851,.57),alpha*title(screen*float2(1,-1)));
    }
    if(abs(screen.y)>.453)col=0;
    uint3 rgb=uint3(saturate(col)*255+.5);
    outputImage.Store(addr(p)/2,rgb.r|(rgb.g<<8)|(rgb.b<<16)|0xff000000);
}
