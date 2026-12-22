"""Rewrites the published u2netp.onnx with only what crates/argentwin-shell/src/subject/net.rs runs:
fixed sizes, one output, bilinear enlarging as transposed convolutions (ONNX opset 8).

Usage: simplify-model.py original.onnx assets/models/u2netp.onnx [picture.png ...]
(compares both on the pictures). Needs numpy, onnx, onnxruntime and pillow."""
import sys, numpy as np, onnx
from onnx import helper as H, numpy_helper as N, TensorProto as T, shape_inference
import onnxruntime as ort
src,dst=sys.argv[1:3]
m=onnx.load(src); g=m.graph
# Every tensor's real shape, from running it once.
keep=[n.output[0] for n in g.node if n.op_type in('Conv','Relu','MaxPool','Add','Sigmoid','Resize') or (n.op_type=='Concat' and H.get_attribute_value(n.attribute[0])==1)]
probe=onnx.ModelProto(); probe.CopyFrom(m)
have={o.name for o in probe.graph.output}
probe.graph.output.extend(H.make_tensor_value_info(k,T.FLOAT,None) for k in keep if k not in have)
x=np.random.default_rng(1).normal(size=(1,3,320,320)).astype('f4')
ps=ort.InferenceSession(probe.SerializeToString(),providers=['CPUExecutionProvider'])
shapes={o.name:v.shape for o,v in zip(ps.get_outputs(),ps.run(None,{g.input[0].name:x}))}
shapes[g.input[0].name]=x.shape
out=g.output[0].name
need={out}; nodes=[]; inits={i.name:i for i in g.initializer}; used={}
for n in reversed(g.node):
    if not set(n.output)&need: continue
    data=[n.input[0]] if n.op_type=='Resize' else list(n.input)
    need|=set(data)
    if n.op_type=='MaxPool':
        assert all(d%2==0 for d in shapes[n.input[0]][2:])
        del n.attribute[:]; n.attribute.extend([H.make_attribute('kernel_shape',[2,2]),H.make_attribute('strides',[2,2])])
    if n.op_type=='Resize':
        a,b=shapes[n.input[0]],shapes[n.output[0]]; s=b[2]//a[2]; c=a[1]
        assert b[2]==a[2]*s and b[3]==a[3]*s and s%2==0 or s==1,(a,b)
        if s==1:
            nodes.append(H.make_node('Identity',[n.input[0]],[n.output[0]])); continue
        # Bilinear from pixel centres: edges repeated once, then spread.
        w=f'up{s}x{c}'
        if w not in used:
            k=1-np.abs((np.arange(2*s)+.5)/s-1); k=np.outer(k,k).astype('f4')
            used[w]=N.from_array(np.broadcast_to(k,(c,1,2*s,2*s)).copy(),w)
        e=n.output[0]+'_edges'
        nodes.append(H.make_node('ConvTranspose',[e,w],[n.output[0]],kernel_shape=[2*s,2*s],strides=[s,s],group=c,pads=[s+s//2]*4))
        nodes.append(H.make_node('Pad',[n.input[0]],[e],mode='edge',pads=[0,0,1,1,0,0,1,1]))
        continue
    for i in data:
        if i in inits: used[i]=inits[i]
    nodes.append(n)
nodes.reverse()
w=list(used.values())
g2=H.make_graph(nodes,'u2netp',[H.make_tensor_value_info(g.input[0].name,T.FLOAT,[1,3,320,320])]+[H.make_tensor_value_info(i.name,i.data_type,list(i.dims)) for i in w],[H.make_tensor_value_info(out,T.FLOAT,[1,1,320,320])],w)
m2=H.make_model(g2,producer_name='argentwin',opset_imports=[H.make_opsetid('',8)]); m2.ir_version=3
onnx.checker.check_model(m2,full_check=True); onnx.save(m2,dst)
a=ort.InferenceSession(src,providers=['CPUExecutionProvider']); b=ort.InferenceSession(dst,providers=['CPUExecutionProvider'])
from PIL import Image; import time
for f in sys.argv[3:]:
    i=np.asarray(Image.open(f).convert('RGB').resize((320,320),Image.BOX)).astype('f4'); i/=i.max()
    i=((i-[.485,.456,.406])/[.229,.224,.225]).transpose(2,0,1)[None].astype('f4')
    r=a.run([out],{g.input[0].name:i})[0]; t=time.time(); q=b.run([out],{g.input[0].name:i})[0]
    print(f[-30:],'max diff',float(abs(r-q).max()),'range',float(r.min()),float(r.max()),'secs',round(time.time()-t,2))
