struct Out {
 @builtin(position) position: vec4f,
 @location(0) uv: vec2f,
 @location(1) local: vec2f,
 @location(2) tint: vec4f,
 @location(3) style: vec4f,
 @location(4) border_color: vec4f,
 @location(5) size: vec2f,
};
@vertex fn vs_main(@builtin(vertex_index) v:u32,@location(0) rect:vec4f,@location(1) crop:vec4f,@location(2) rot:vec4f,@location(3) tint:vec4f,@location(4) style:vec4f,@location(5) border_color:vec4f,@location(6) size:vec4f)->Out {
 let corners=array<vec2f,6>(vec2f(0,0),vec2f(1,0),vec2f(0,1),vec2f(0,1),vec2f(1,0),vec2f(1,1));
 let uv=corners[v];
 let delta=(uv-vec2f(0.5))*rect.zw*vec2f(rot.z,1.0);
 let rotated=vec2f(delta.x*rot.x-delta.y*rot.y,delta.x*rot.y+delta.y*rot.x)/vec2f(rot.z,1.0);
 let pos=rect.xy+rect.zw*0.5+rotated;
 var o:Out; o.position=vec4f(pos.x*2.0-1.0,1.0-pos.y*2.0,0,1);o.uv=crop.xy+uv*crop.zw;o.local=uv;o.tint=vec4f(tint.rgb,tint.a*rot.w);o.style=style;o.border_color=border_color;o.size=size.xy;return o;
}
@group(0) @binding(0) var tex:texture_2d<f32>;
@group(0) @binding(1) var samp:sampler;
@fragment fn fs_main(i:Out)->@location(0) vec4f {
 let pixel=textureSample(tex,samp,i.uv)*i.tint;
 let scale=max(min(i.size.x,i.size.y),0.001);
 let half_size=i.size/scale*0.5;
 let p=(i.local-vec2f(0.5))*i.size/scale;
 let radius=i.style.x;
 let q=abs(p)-half_size+vec2f(radius);
 var dist=length(max(q,vec2f(0)))+min(max(q.x,q.y),0.0)-radius;
 if i.style.z>0.5 {dist=length(p)-0.5;}
 if dist>0.0 {discard;}
 if i.style.y>0.0 && dist>=-i.style.y {return vec4f(i.border_color.rgb,i.border_color.a*i.tint.a);}
 return pixel;
}
