// Abstract Waves for the Veka website: WebGL 1 / GLSL ES fragment shader.
// Taken from the Flow Studio V6.0 prototype. The prototype's special panels (panel, track, lens) are replaced
// by one generic loop: every rectangle is a glass surface with the same optics, which is what the
// `abstract_waves` material does in Veka.
precision highp float;
 uniform sampler2D scene;
 uniform vec2 res,physical,pointer,pulseOrigin;
 uniform vec4 rects[8],props[8],orb;
 uniform vec3 ca,cb,cc;
 uniform float clock,amplitude,pressure,pulseAge,strain,lightMode;
 float sq(float x){return x*x;}
 vec3 sceneAt(vec2 p){
   vec2 uv=clamp(p/res,0.001,0.999);
   return texture2D(scene,vec2(uv.x,1.0-uv.y)).rgb;
 }
 float sd(vec2 p,vec4 r,float radius){
   radius=min(radius,min(r.z,r.w)*0.5);
   vec2 q=abs(p-r.xy-r.zw*0.5)-r.zw*0.5+radius;
   return length(max(q,0.0))+min(max(q.x,q.y),0.0)-radius;
 }
 float uni(float a,float b,float k){
   float h=clamp(0.5+0.5*(b-a)/k,0.0,1.0);
   return mix(b,a,h)-k*h*(1.0-h);
 }
 float field(vec2 p,vec4 r,float radius,float merge){
   float d=sd(p,r,radius);
   if(merge>0.5)d=uni(d,sd(p,orb,22.0),18.0);
   return d;
 }
 float phase(vec2 p){
   vec2 q=p/81.0;
   float t=clock*0.115;
   float d=distance(p,pulseOrigin);
   float pulse=sin(d*0.18-pulseAge*16.0)*exp(-sq((d-pulseAge*175.0)/36.0))*exp(-pulseAge*1.95);
   float local=exp(-dot(p-pointer,p-pointer)/1800.0);
   float bend=0.28*sin(q.x*1.8+t)+0.13*sin(q.x*3.1-q.y*2.15-t*0.65);
   return (q.y+bend)*16.0+1.5*sin(q.x*1.9+q.y*2.6+t)+pulse*1.1-pressure*local*1.5+strain*0.24*sin(q.x*2.0+q.y*2.5);
 }
 float relief(vec2 p,vec4 r,vec4 prop,float merge){
   float d=max(0.0,-field(p,r,prop.x,merge));
   float edge=4.8*(1.0-exp(-d/5.8));
   float ph=phase(p);
   float fold=pow(sin(ph)*0.5+0.5,2.4);
   float fine=sin(ph*3.5+0.8*sin(p.x*0.055-p.y*0.035));
   return edge+(1.45*fold+0.12*fine)*amplitude*prop.z-pressure*1.4*exp(-dot(p-pointer,p-pointer)/1400.0);
 }
 struct O{float mask;float edge;float rim;float spec;float ridge;float fiber;float shadow;vec2 shift;vec2 split;vec3 tint;vec3 reflection;};
 O optics(vec2 p,vec4 r,vec4 prop,float merge,float lens){
   O o;
   float d=-field(p,r,prop.x,merge);
   o.mask=smoothstep(-0.65,0.8,d)*prop.w;
   o.edge=exp(-max(d,0.0)/6.0);
   o.rim=exp(-sq((d-1.6)/1.05));
   float ph=phase(p);
   o.ridge=pow(sin(ph)*0.5+0.5,5.0)*amplitude*prop.z;
   o.fiber=pow(sin(ph*3.5+0.8*sin(p.x*0.055-p.y*0.035))*0.5+0.5,13.0)*amplitude*prop.z;
   vec2 g=vec2(
     relief(p+vec2(0.55,0.0),r,prop,merge)-relief(p-vec2(0.55,0.0),r,prop,merge),
     relief(p+vec2(0.0,0.55),r,prop,merge)-relief(p-vec2(0.0,0.55),r,prop,merge));
   vec3 n=normalize(vec3(-g,1.0)),l=normalize(vec3(-0.48,-0.72,1.0));
   o.spec=pow(max(0.0,dot(n,normalize(l+vec3(0.0,0.0,1.0)))),29.0);
   o.shadow=1.0-max(0.0,dot(n,l));
   o.shift=g*26.0*prop.z*(1.0+lens*0.32)-(p-r.xy-r.zw*0.5)*lens*0.24;
   o.split=g*1.9*prop.y;
   float u=clamp(p.x/res.x+0.12*sin(ph*0.6),0.0,1.0);
   o.tint=mix(mix(ca,cb,smoothstep(0.0,0.55,u)),cc,smoothstep(0.43,1.0,u));
   o.reflection=sceneAt(p-g*29.0+vec2(-18.0,-22.0));
   return o;
 }
 vec3 transmitted(vec2 p,O o){
   vec2 q=p+o.shift;
   vec3 c=sceneAt(q);
   c.r=sceneAt(q+o.split).r;c.b=sceneAt(q-o.split).b;
   return c;
 }
 vec3 paint(O o,vec3 c,vec4 prop){
   vec3 neutral=mix(vec3(0.17,0.17,0.20),vec3(0.91,0.90,0.93),lightMode);
   c=mix(c,neutral,0.10+0.08*o.edge);
   c=mix(c,o.tint,prop.y*(0.03+0.13*o.edge+0.10*o.ridge+0.035*o.fiber));
   c*=1.0-o.shadow*0.13;
   c+=mix(vec3(0.93,0.92,0.97),o.reflection,0.5)*o.spec*(0.065+0.16*o.edge);
   c+=o.rim*(vec3(0.11)+o.tint*prop.y*0.15);
   c+=mix(vec3(0.6),o.tint,prop.y)*o.fiber*0.03;
   return clamp(c,0.0,1.0);
 }
 void main(){
   vec2 p=vec2(gl_FragCoord.x/physical.x,1.0-gl_FragCoord.y/physical.y)*res;
   vec3 c=sceneAt(p);
   for(int i=0;i<8;i++){
     vec4 r=rects[i],prop=props[i];
     if(prop.w>0.01&&r.z>0.0&&r.w>0.0){
       if(field(p,r,prop.x,0.0)<1.0){
         O o=optics(p,r,prop,0.0,0.0);
         c=mix(c,paint(o,transmitted(p,o),prop),o.mask);
       }
     }
   }
   gl_FragColor=vec4(c,1.0);
 }
