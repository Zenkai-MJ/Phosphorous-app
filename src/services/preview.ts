// Visual fixtures only. Vite excludes this module from native release builds.
const device = (name: string, kind: string) => ({
  id:name, name, kind, isDefault:true, isVirtual:false, sampleRate:48000, channels:2,
});
export const preview = {
  devices: { hostName:'UI preview', inputs:[device('Shure MV7','input')], outputs:[device('Studio headphones','output')] },
  voice: { inputDeviceName:'Shure MV7', outputDeviceName:'Studio headphones', micActive:true },
  telemetry: { micActive:true, inputLevel:0.59, inputDb:-14.2, waveform:Array.from({length:96},(_,i) => Math.sin(i*0.7)*Math.cos(i*0.2)*0.57) },
  clips:['Soft chime','Applause','Rimshot','Vinyl stop'].map((name,i)=>({
    name, id:String(i), fileName:name+'.wav', format:'WAV', durationSecs:[2,7,1,3][i],
    category:['Alerts','Audience','Drums','FX'][i], volume:1, sampleRate:48000, channels:2, fileSizeBytes:0,
    createdAt:0, accentColor:['#91e3bf','#a9ccff','#f8b788','#ffaab9'][i],
    waveform:Array.from({length:60},(_,n) => Math.abs(Math.sin(n*124.1)*0.7+0.3)*
      [Math.exp(-n/28),Math.sin(n/20),Math.exp(-(n%20)/6),Math.abs(Math.cos(n/14))][i])
  }))
};
