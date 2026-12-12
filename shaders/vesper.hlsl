#define ROOT "RootConstants(num32BitConstants=32,b0),SRV(t0),SRV(t1),UAV(u0),UAV(u1),UAV(u2),UAV(u3),UAV(u4),UAV(u5)"
#define PASS [RootSignature(ROOT)] [WaveSize(32,64,32)] [numthreads(8,8,1)]
cbuffer Scene : register(b0) {
    float4 dims,eye,fwd,rightV,prevEye,prevFwd,prevRight,spare;
};
RaytracingAccelerationStructure world : register(t0);
StructuredBuffer<float4> faces : register(t1);
RWByteAddressBuffer raw : register(u0);
RWByteAddressBuffer history : register(u1);
RWByteAddressBuffer current : register(u2);
RWByteAddressBuffer shafts : register(u3);
RWByteAddressBuffer glare : register(u4);
RWByteAddressBuffer outputImage : register(u5);
#define T dims.z
#define SIZE uint2(dims.xy)
#define SMALL ((SIZE+3u)/4u)
#define PI 3.14159265
#define TAU 6.2831853
#define CENTER float3(0,8,3)
#define SUN normalize(float3(-0.41,0.192,1.0))
#define SUNLIGHT float3(9.4,4.15,1.35)
#define AQUA float3(0.072,0.84,1.0)
float sq(float x){ return x*x; }
float pulse(){return smoothstep(22,32,T)*(1-smoothstep(43,54,T));}
float ignite(){return smoothstep(31.94,32.04,T)*exp(-max(0,T-32)*3.2);}
float3 orbitColor(){ return lerp(float3(1,.43,.095),AQUA,smoothstep(31.8,32.04,T)); }
uint addr(uint2 p){return 8*(p.x+p.y*SIZE.x);}
uint low(uint2 p){return 8*(p.x+p.y*SMALL.x);}
uint2 clampPx(int2 p){return uint2(clamp(p,0,int2(SIZE)-1));}
uint2 clampLow(int2 p){return uint2(clamp(p,0,int2(SMALL)-1));}
uint2 pack(float4 v){uint4 h=f32tof16(clamp(v,0,64000));return h.xz|(h.yw<<16);}
float4 unpack(uint2 v){return f16tof32(uint4(v.x,v.x>>16,v.y,v.y>>16)&65535);}
float3 ray(float2 pos){
    float2 q=(2*pos-dims.xy)/dims.y;
    return normalize(fwd.xyz+eye.w*(rightV.xyz*q.x-cross(fwd.xyz,rightV.xyz)*q.y));
}
#include "world.hlsli"
#include "film.hlsli"
