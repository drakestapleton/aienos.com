// Offline verification oracle for the shipping archives. Never run a GPU build,
// contact a model host, inspect host telemetry, or use a real model directory.
// Run on Linux ARM64 with Node and qemu-x86_64. The timing programs are real.
// The transport, GPU, kernel log and HTTP server below are test doubles.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {execFileSync, spawnSync} from 'node:child_process'
import {mkdirSync, readFileSync, writeFileSync, mkdtempSync, rmSync, cpSync, existsSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {fileURLToPath} from 'node:url'
const src=fileURLToPath(new URL('../public/benchmark/',import.meta.url))
const temp=mkdtempSync(join(tmpdir(),'omega-check-'))
const sha=f=>createHash('sha256').update(readFileSync(f)).digest('hex')
const text=f=>readFileSync(f,'utf8')
const host=join(temp,'host')
const fixture=(p,s)=>writeFileSync(p,'#!/bin/sh\nset -eu\n'+s+'\n',{mode:0o755})
const output=(cmd,args,cwd)=>execFileSync(cmd,args,{cwd,encoding:'utf8',timeout:12000})
function launch(cmd,args,dir,name,env,status) {
  const r=spawnSync(cmd,args,{cwd:dir,encoding:'utf8',timeout:14000,
    env:{LC_ALL:'C',HOME:temp,PATH:host+':/usr/bin:/bin',CASE:name,TMP:temp,...env}})
  const detail=name+'\n'+(r.error||'')+'\n'+r.stderr.slice(-480)+'\n'+r.stdout.slice(-450)
  assert.equal(r.status,status,detail)
  return r.stdout
}
const raw={nv:'run-m11-nv.sh',amd:'run-m11-amd.sh',gb:'scripts/stock-spark-verify.sh'}
function unpack(){
  output('sha256sum',['-c','--quiet','SHA256SUMS'],src)
  for(const name of ['m11','gb10','source']){
    const dir=join(temp,name)
    mkdirSync(dir)
    output('tar',['-xzf',join(src,name+'.tgz')],dir)
    if(name!=='source')output('sha256sum',['-c','--quiet','SHA256SUMS'],dir)
  }
  for(const [kind,file] of Object.entries(raw)){
    const ref=text(join(src,file.split('/').pop()+'.txt'))
    assert.equal(text(join(temp,kind==='gb'?'gb10':'m11',file)),ref)
    if(kind!=='gb')assert.equal(text(join(temp,'source/gpu/m11',file)),ref)
  }
  for(const file of ['m11/decode.om','source/gpu/m11/decode.om','gb10/scripts/decode.om'])
    assert.equal(text(join(temp,file)),text(join(src,'decode.om')))
  console.log('PASS archive digests, runner source, timing source')
}
function dependencies(){
  mkdirSync(host)
  for(const name of ['hostname','nvidia-smi','lsmod','amd-smi','rocm-smi'])fixture(join(host,name),'echo fixture')
  fixture(join(host,'ldd'),'echo "not a dynamic executable" >&2; exit 1')
  fixture(join(host,'sleep'),'true')
  fixture(join(host,'dmesg'),[
    'case "$CASE" in unavailable) exit 1;; emptylog) exit 0;; esac',
    'echo "fixture boot"',
    'if test -f "$FLAG"; then',
    ' case "$CASE" in lost) exit 1;; fault) echo "NVRM: Xid 43"; echo "amdgpu GPU reset";; esac',
    'else touch "$FLAG"; fi'
  ].join('\n'))
  fixture(join(host,'curl'),[
    'out=; body=; url=; ready=no',
    'while test "$#" -gt 0; do case "$1" in',
    '  -sf) ready=yes;; -o) shift; out=$1;; -d) shift; body=$1;; http*) url=$1;;',
    'esac; shift; done',
    'case "$url" in',
    '  */model.safetensors.index.json) echo \'{"weight_map":{"lm_head.weight":"shard.safetensors"}}\' >"$out";exit;;',
    '  https:*) echo "{}" >"$out";exit;;',
    'esac',
    'if [ -z "$out" ]; then [ "$ready" = yes ]; exit; fi',
    'case "$url" in',
    '  */health) printf \'{"precision":"%s","status":"ok","model":"qwen3.6-35b-a3b-fp8"}\' "$MODE_TEST" >"$out";;',
    '  */models) echo \'{"data":[{"id":"qwen3.6-35b-a3b-fp8"}]}\' >"$out";;',
    '  */completions)',
    '   case "$CASE" in empty) echo \'{}\' >"$out";; bad) echo "{" >"$out";; *)',
    '    msg=output; if [ "$CASE" = blank ];then msg=" ";fi',
    '    printf \'{"model":"qwen3.6-35b-a3b-fp8","choices":[{"message":{"role":"assistant","content":"%s"}}],"usage":{"prompt_tokens":3,"completion_tokens":32},"timings":{"decode_ms":1234}}\' "$msg" >"$out";; esac;;',
    '  *) exit 1;;',
    'esac',
    'if [ "$CASE" = httperror ];then echo 500;else echo 200;fi'
  ].join('\n'))
}
function stock(){
  const d=join(temp,'gb10'), runner=join(d,raw.gb), testBin=join(temp,'stub')
  const real=join(d,'build/q36/q36-serve'), fake=join(testBin,'q36-serve')
  mkdirSync(testBin)
  fixture(fake,'exec /bin/sleep 20')
  const args=[runner,'--model-dir',temp,'--bin-dir',testBin]
  const test=(name,status,mode='fp8',response=mode)=>{
    const outdir=join(temp,'gb-'+name)
    const log=launch('sh',[...args,'--out-dir',outdir,'--mode',mode],d,name,
      {FLAG:outdir+'/read',MODE_TEST:response},status)
    if(status!==0) assert.doesNotMatch(log,/Verdict:.*PASS/)
    if(!status){
      const result=JSON.parse(text(join(outdir,'receipt.json')))
      assert.equal(result.verdict,'PASS');assert.equal(result.mode,mode)
      assert.equal(result.inference_summary.prose.tok_s,25.93)
      assert.equal(result.xid_delta,'0')
    }
    console.log('PASS stock',name,'rc='+status)
  }
  // A substitute binary must be rejected by the actual pin, even outside the archive.
  test('drift',61)
  const manifest=join(d,'SHA256SUMS'),prior=sha(runner)
  const revised=text(runner).replace(sha(real),sha(fake))
  assert.notEqual(revised,text(runner))
  writeFileSync(runner,revised)
  writeFileSync(manifest,text(manifest).replace(prior,sha(runner)))
  test('normal',0);test('w4',0,'w4');test('wrongmode',61,'fp8','w4')
  for(const name of ['empty','bad','blank','fault','httperror'])test(name,61)
  for(const name of ['unavailable','emptylog','lost'])test(name,74)
}
function sparse(){
  const d=join(temp,'m11'),b=join(d,'bin')
  const timing=join(b,'decode')
  cpSync(timing,join(d,'timing.elf'))
  fixture(timing,'exec qemu-x86_64 "$(dirname "$0")/../timing.elf"')
  fixture(join(b,'emit_plan_moe'),'echo plan >"$2"')
  for(const kind of ['nv','amd']){
    const target=join(b,'launch_'+kind+'_moe')
    fixture(target,[
      'case "$1" in --kernel-test) echo KTEST_SUMMARY=PASS passed=20/20;exit;; discover) echo node=1;exit;; esac',
      'case "$2" in *bad.plan) exit 64;; *lh.plan) unit=long;; *) unit=short;; esac',
      'cat "$(dirname "$0")/'+kind+'-$unit"'
    ].join('\n'))
    for(const [tag,n,prompt] of [['short',64,24],['long',256,30]]){
      const rows=[],ids=Array(n).fill(43)
      if(kind==='amd')for(let j=1;j<prompt;j++)rows.push('OMEGA_STEP '+(j-1)+' tok=8 us=39000')
      for(const [j,id] of ids.entries()){
        const i=kind==='amd'?rows.length:'step='+j
        const us=kind==='nv'&&j===n-1?0:10000
        rows.push('OMEGA_STEP '+i+' tok='+id+' us='+us)
      }
      rows.push('OMEGA_PLAN ids=['+ids.join(',')+']')
      writeFileSync(join(b,kind+'-'+tag),rows.join('\n')+'\n')
    }
  }
  for(const kind of ['amd','nv']){
    const f=join(d,raw[kind])
    writeFileSync(f,text(f).replaceAll('/tmp/omega-',temp+'/omega-'))
  }
  const manifest=join(d,'SHA256SUMS')
  writeFileSync(manifest,text(manifest).replace(/^[a-f0-9]+  (.+)$/gm,(_,f)=>sha(join(d,f))+'  '+f))
  for(const kind of ['nv','amd']){
    for(const [name,status] of [['normal',0],['unavailable',74],['emptylog',74],['lost',74],['fault',61],['invalid',61]]){
      if(name==='invalid')writeFileSync(join(b,kind+'-short'),'OMEGA_PLAN ids=[]\n')
      const log=launch('sh',[raw[kind]],d,name,{FLAG:join(temp,kind+'-'+name)},status)
      const verdict=/M11_(NV_H200_35B|AMD_MI325X_35B_122B)=PASS/
      if(status===0){
        assert.equal(log.split('DECODE_').length,kind==='amd'?7:4)
        assert.match(log,verdict)
        assert.match(log,/tokens=64 intervals=63 decode_us=630000 tok_s=100\.00/)
        assert.match(log,/tokens=256 intervals=255 decode_us=2550000 tok_s=100\.00/)
      }else assert.doesNotMatch(log,verdict)
      console.log('PASS',kind,name,'rc='+status)
    }
  }
}
try{
  assert.equal(process.platform,'linux')
  assert.equal(process.arch,'arm64')
  unpack();dependencies();stock();sparse()
}finally{rmSync(temp,{recursive:true,force:true})}
